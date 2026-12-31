#!/usr/bin/env python3
"""Lexical Rust review gates: size, complexity, UI stalls and exact cloned blocks."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

from rust_scan import tokens

ROOT = Path(__file__).resolve().parents[1]
# First warning and first mandatory review (inclusive).
LIMITS = {'file_lines': (501, 801), 'test_lines': (701, 1001), 'function_lines': (101, 151),
          'parameters': (6, 8), 'nesting': (4, 5), 'complexity': (15, 20)}
GROUP = {'(': ')', '[': ']', '{': '}'}


def delimiters(words):
    stack, pairs = [], {}
    for i, word in enumerate(words):
        if word in GROUP:
            stack.append(i)
        elif word in GROUP.values():
            if not stack or GROUP[words[stack[-1]]] != word:
                raise ValueError('unbalanced Rust delimiters')
            pairs[stack.pop()] = i
    if stack:
        raise ValueError('unclosed Rust delimiter')
    return pairs


def top_level(words, pairs, start, end):
    """Skip parenthesized Fn bounds, tuple types, arrays and nested generic commas."""
    i, angles = start, 0
    while i < end:
        word = words[i]
        if word == '<':
            angles += 1
        elif word == '>' and angles:
            angles -= 1
        elif not angles:
            yield i
        i = pairs.get(i, i) + 1


def functions(words, pairs):
    for i, word in enumerate(words):
        if word != 'fn' or i + 1 == len(words) or not words[i + 1].isidentifier():
            continue
        args = next((j for j in top_level(words, pairs, i + 2, len(words))
                     if words[j] in ('(', ';', '{')), None)
        if args is None or words[args] != '(':
            continue
        body = next((j for j in top_level(words, pairs, pairs[args] + 1, len(words))
                     if words[j] in (';', '{')), None)
        if body is None or words[body] != '{':
            continue  # trait declaration
        params = [words[j] for j in top_level(words, pairs, args + 1, pairs[args])]
        count = params.count(',') + int(bool(params) and params[-1] != ',')
        yield i, body, pairs[body], count


def branches(body):
    score, nesting = 1, 0
    levels, pending = [0], False
    for i, word in enumerate(body):
        if word in ('if', 'for', 'while', 'loop', 'match'):
            pending = True
            score += word != 'match'
        elif (word == '&&' or (word == '||' and body[i - 1] not in ('move', '(', '=', ',', '{'))
              or (word == '=>' and body[i - 1] != '_')):
            score += 1
        elif word == '{':
            levels.append(levels[-1] + pending)
            nesting = max(nesting, levels[-1])
            pending = False
        elif word == '}':
            levels.pop()
        elif word == ';':
            pending = False
    return score, nesting


def excluded(words, pairs):
    """Only explicit test items and known background dispatches, not arbitrary closures."""
    skip = set()
    for i, word in enumerate(words):
        if word == '#' and words[i + 1:i + 2] == ['[']:
            end = pairs[i + 1]
            if words[i + 2:end] in (['test'], ['cfg', '(', 'test', ')']):
                start = next((j for j in range(end + 1, len(words)) if words[j] in (';', '{')), end)
                skip.update(range(i, pairs.get(start, start) + 1))
        if word == 'spawn' and words[i + 1:i + 2] == ['('] and (
                words[i - 2:i] == ['thread', '::'] or words[i - 4:i] == ['background_executor', '(', ')', '.']):
            # Only defer a literal closure/future. Calls that build it run on the caller.
            pos, end = i + 2, pairs[i + 1]
            future = words[pos] == 'async'
            pos += future
            pos += words[pos] == 'move'
            if future and words[pos] == '{':
                skip.update(range(pos, pairs[pos] + 1))
            elif words[pos] == '||':
                skip.update(range(pos + 1, end))
    return skip


RISKY = {
    'fs': {'read', 'read_dir', 'read_to_string', 'write', 'copy', 'metadata', 'rename', 'remove_file',
           'remove_dir_all', 'create_dir', 'create_dir_all', 'canonicalize', 'symlink_metadata'},
    'File': {'open', 'create', 'create_new'}, 'OpenOptions': {'new'}, 'Command': {'new'},
    'thread': {'sleep', 'park'}, 'process': {'exit'}, 'backend': {'file', 'dir'},
    'serde_json': {'from_str', 'from_slice', 'from_reader', 'to_vec', 'to_string', 'to_string_pretty'},
    'image': {'open', 'load_from_memory', 'save_buffer'}, 'Player': {'open'},
}
METHODS = {'exists', 'try_exists', 'is_file', 'is_dir', 'metadata', 'read_dir', 'canonicalize',
           'wait', 'wait_with_output', 'recv', 'recv_timeout', 'lock', 'sync_all', 'sync_data'}


def ui_calls(words, start, stop, skip):
    for j in range(start, stop):
        if j in skip or words[j + 1] not in ('(', '::'):
            continue
        name = words[j]
        if words[j - 1] == '::' and name in RISKY.get(words[j - 2], ()):
            yield j, words[j - 2] + '::' + name
        elif words[j - 1] == '.' and name in METHODS:
            yield j, '.' + name
        elif name == 'join' and words[j - 1] == '.' and words[j + 1:j + 3] == ['(', ')']:
            yield j, '.join()'
        elif name in ('save_png', 'encode_png', 'decode_png', 'block_on', 'read_to_string', 'read_dir'):
            yield j, name


class Clones:
    """Index tokenized lines once. Extend matching windows without reporting every suffix."""
    def __init__(self):
        self.blocks = {}
        self.seen = Counter()

    def add(self, path, items):
        lines = {}
        for word, line in items:
            lines.setdefault(line, []).append(word)
        rows = [(n, tuple(row)) for n, row in lines.items() if any(w.isidentifier() or w.isnumeric() for w in row)]
        code = [row for _, row in rows]
        covered = 0
        for i in range(len(rows) - 9):
            key = tuple(code[i:i + 10])
            if key not in self.blocks:
                self.blocks[key] = (path, rows[i][0], code, i)
                continue
            if i < covered:
                continue
            other, origin, previous, j = self.blocks[key]
            limit = min(len(previous) - j, len(rows) - i)
            if path == other:
                limit = min(limit, i - j)
            end = 0
            while end < limit and previous[j + end] == code[i + end]:
                end += 1
            count = sum(map(len, code[i:i + end]))
            if end < 10 or count < 80:
                continue
            covered = i + end
            digest = hashlib.sha256(repr(key).encode()).hexdigest()[:16]
            identity = f'{other}+{path}:{digest}'
            self.seen[identity] += 1
            yield rows[i][0], f'{other}:{origin}', f'{identity}#{self.seen[identity]}', count


def scan(root, baseline, only=None):
    findings, files, methods = [], [], []
    clones = Clones()

    def record(category, key, line, metric, value, **detail):
        if only and only != category:
            return
        warning, review = LIMITS.get(metric, (1, 1))
        if value < warning:
            return
        cap = baseline.get('limits', {}).get(key, {}).get(metric)
        status = 'error' if value >= review else 'warning'
        if cap is not None:
            status = 'accepted' if value <= cap else 'error'
        findings.append(dict(category=category, key=key, line=line, metric=metric, value=value,
                             limit=cap if cap is not None else review - 1, status=status, **detail))

    paths = [root / 'build.rs'] + [p for folder in ('src', 'tests', 'engine')
                                   for p in sorted((root / folder).rglob('*.rs'))]
    for path in paths:
        if not path.is_file():
            continue
        name = path.relative_to(root).as_posix()
        source = path.read_text(encoding='utf-8')
        n = len(source.splitlines())
        files.append(dict(path=name, lines=n))
        test = 'tests' in name.split('/') or path.stem == 'tests' or path.stem.endswith('_tests')
        record('complexity', name, 1, 'test_lines' if test else 'file_lines', n)
        items = list(tokens(source, literals=True))
        if only in (None, 'duplicates'):
            for line, origin, identity, length in clones.add(name, items):
                record('duplicates', identity, line, 'tokens', length, origin=origin, path=name)
        words = [word for word, _ in items]
        pairs = delimiters(words)
        ui = name.startswith('src/ui/') or name == 'src/ui.rs'
        view = name.startswith('src/ui/view/') or name == 'src/ui/view.rs'
        skip = excluded(words, pairs) if ui else set()
        names = Counter()
        for start, body, stop, params in functions(words, pairs):
            fn = words[start + 1]
            names[fn] += 1
            key = name + '::' + fn + (f'#{names[fn]}' if names[fn] > 1 else '')
            line = items[start][1]
            complexity, depth = branches(words[body + 1:stop])
            metrics = dict(function_lines=items[stop][1] - line + 1, parameters=params,
                           complexity=complexity, nesting=depth)
            methods.append(dict(key=key, line=line, **metrics))
            for metric, value in metrics.items():
                record('complexity', key, line, metric, value)
            if not test and ui and (view or fn == 'render' or fn.startswith('render_')):
                calls = {}
                for j, call in ui_calls(words, body + 1, stop, skip):
                    calls.setdefault(call, []).append(items[j][1])
                for call, lines in calls.items():
                    record('ui', key, lines[0], call, len(lines), lines=lines)
    if not files:
        raise ValueError('no Rust files found')
    return dict(files=len(files), lines=sum(f['lines'] for f in files), functions=len(methods),
                longest_files=sorted(files, key=lambda f: -f['lines'])[:10],
                longest_functions=sorted(methods, key=lambda f: -f['function_lines'])[:10],
                findings=findings, errors=sum(f['status'] == 'error' for f in findings))


def load_baseline(root):
    baseline = json.loads((root / 'scripts/quality-baseline.json').read_text(encoding='utf-8'))
    for key, caps in baseline['limits'].items():
        if not caps or not all(type(n) is int and n > 0 for n in caps.values()):
            raise ValueError(f'invalid quality limit: {key}')
        if not set(caps) <= LIMITS.keys() and not baseline['reasons'].get(key, '').strip():
            raise ValueError(f'missing risk review reason: {key}')
    return baseline


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['complexity', 'ui', 'duplicates'])
    parser.add_argument('--json', action='store_true')
    args = parser.parse_args()
    baseline = load_baseline(ROOT)
    report = scan(ROOT, baseline, args.only)
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        for f in report['findings']:
            print(f"{f['status']}: {f['key']}:{f['line']} {f['metric']}={f['value']} "
                  f"(limit {f['limit']}) {f.get('origin', '')}")
        print(f"{report['files']} files / {report['functions']} functions; {report['errors']} blockers")
    return int(bool(report['errors']))


if __name__ == '__main__':
    sys.exit(main())
