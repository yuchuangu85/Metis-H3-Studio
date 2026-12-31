#!/usr/bin/env python3
"""Run repository checks and publish a health report even if a check fails."""
import argparse
from collections import Counter
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

import quality
from gpui_workspace import frame_metrics

ROOT = quality.ROOT
OUTPUT = ROOT / '.build/governance'
PYTHON = [sys.executable, '-B']
REQUIRED_SUITES = {
    'architecture', 'benchmark-regression', 'build', 'governance', 'gpui-runner', 'hooks',
    'local-render', 'production-h3', 'quality', 'stress',
}
RUST_MIN = {'debug': 1, 'release': 1, 'media': 1, 'benchmarks': 3, 'gpui': 3}


def instructions(root):
    for name, expected in [('CLAUDE.md', '@AGENTS.md'), ('GEMINI.md', '@./AGENTS.md')]:
        if (root / name).read_text().strip() != expected:
            raise ValueError(f'{name} must import {expected}')
    if '../AGENTS.md' not in (root / '.github/copilot-instructions.md').read_text():
        raise ValueError('Copilot instructions must reference AGENTS.md')
    rules = (root / 'AGENTS.md').read_text()
    for term in ('DEVELOPMENT.md', 'scripts/check.sh', 'GPUI', 'revision', 'storage.rs', '复杂度'):
        if term not in rules:
            raise ValueError(f'AGENTS.md missing {term}')
    if 'scripts/check-all.sh' not in (root / 'DEVELOPMENT.md').read_text():
        raise ValueError('DEVELOPMENT.md must describe the full validation command')


def commands(mode, fetch=False, baseline=None):
    yield 'architecture', PYTHON + ['scripts/check-architecture.py']
    if mode == 'report':
        return
    yield 'fmt', ['cargo', 'fmt', '--check']
    if mode == 'staged':
        return
    yield 'shellcheck', ['shellcheck', '.githooks/pre-commit', *sorted(Path('scripts').glob('*.sh'))]
    yield 'clippy', ['cargo', 'clippy', '--all-targets', '--locked', '--', '-D', 'warnings']
    yield 'debug', ['cargo', 'test', '--locked', '--all-targets']
    # Real integration tests above also build the CLI used by the missing-weights fixture.
    mandatory = {Path(f'scripts/test-{name}.py') for name in REQUIRED_SUITES}
    for test in sorted(mandatory.union(Path('scripts').glob('test-*.py'))):
        if test.name not in ('test-latent-metal.py', 'test-ui-performance.py'):
            yield test.stem, PYTHON + [str(test)]
    if mode == 'all':
        release = ['cargo', 'test', '--release', '--locked']
        yield 'build-release', ['cargo', 'build', '--release', '--locked']
        yield 'release', release + ['--all-targets']
        yield 'media', release + ['--test', 'workflows', '--', '--ignored', '--nocapture']
        yield 'benchmarks', release + ['--bin', 'metis-h3-studio', '--', '--ignored', '--nocapture', '--test-threads=1']
    if mode in ('ci', 'all'):
        args = ['--release'] if mode == 'all' else []
        yield 'gpui', PYTHON + ['scripts/test-ui-performance.py', *args] + (['--fetch'] if fetch else [])
    if mode == 'all':
        yield 'stress', PYTHON + ['scripts/stress-test.py', '--cycles', '1', '--output', OUTPUT / 'stress-smoke.json']
        if baseline:
            yield 'comparison', PYTHON + ['scripts/benchmark-regression.py', '--compare', baseline,
                                          '--output', OUTPUT / 'comparison.json']


def execute(name, command, result):
    if name == 'instructions':
        instructions(ROOT)
        return 0
    if name == 'quality':
        scan = quality.scan(ROOT, quality.load_baseline(ROOT))
        result['quality'] = scan
        print(f"{scan['files']} Rust files / {scan['lines']} lines / {scan['functions']} functions")
        print('Quality:', dict(Counter(f['status'] for f in scan['findings'])))
        for f in scan['findings']:
            if f['status'] != 'accepted':
                print(f"{f['status']}: {f['key']}:{f['line']} {f['metric']}={f['value']} "
                      f"(limit {f['limit']}) {f.get('origin', '')}")
        return int(bool(scan['errors']))
    stats = result['checks'][name]
    passed = ignored = 0
    frames = []
    with subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          encoding='utf-8', errors='replace') as proc:
        for line in proc.stdout:
            print(line, end='', flush=True)
            if match := re.match(r'^test result: ok\. (\d+) passed; 0 failed; (\d+) ignored;', line):
                passed += int(match[1])
                ignored += int(match[2])
            if match := re.match(r'^Ran (\d+) tests? in ', line):
                stats['ran'] = int(match[1])
            if name == 'gpui' and 'ui-frame ' in line:
                frames.append(line)
    if proc.returncode:
        return proc.returncode
    if name in RUST_MIN:
        stats.update(passed=passed, ignored=ignored)
        if passed < RUST_MIN[name]:
            raise ValueError(f'{name}: only {passed} tests passed, expected at least {RUST_MIN[name]}')
    if name.startswith('test-') and not stats.get('ran'):
        raise ValueError(f'{name}: missing Python test evidence')
    if name == 'gpui':
        metrics = frame_metrics(''.join(frames))
        stats['p95_us'] = {page: row['p95_us'] for page, row in metrics.items()}
    if name == 'stress':
        stress = json.loads((OUTPUT / 'stress-smoke.json').read_text())
        if stress['status'] != 'passed' or stress['completed_cycles'] != 1:
            raise ValueError('incomplete stress cycle')
        cases = stress['cycles'][0]['scenarios'].values()
        stats['passed'] = sum(scenario['passed'] for scenario in cases)
        stats['max_child_rss_bytes'] = max(scenario['peak_rss_bytes'] for scenario in cases)
    return 0


def markdown(report):
    lines = [f"# Metis H3 Studio · {report['mode']} · {report['status']}", '',
             f"{report['utc']} · {report['revision']} (checkout base)", '',
             '| Check | Status | Seconds | Test evidence |', '| --- | --- | ---: | --- |']
    for name, step in report['checks'].items():
        evidence = ', '.join(f'{k}: {step[k]}' for k in ('passed', 'ignored', 'ran', 'p95_us', 'max_child_rss_bytes') if k in step)
        lines.append(f"| {name} | {step['status']} | {step.get('seconds', '-')} | {evidence} |")
    if 'quality' in report:
        scan = report['quality']
        counts = Counter((f['category'], f['status']) for f in scan['findings'])
        lines.extend(['', f"{scan['files']} Rust files · {scan['lines']} lines · {scan['functions']} functions",
                      '', '| Category | Accepted debt | Warnings | Errors |', '| --- | ---: | ---: | ---: |'])
        for c in ('complexity', 'ui', 'duplicates'):
            lines.append(f"| {c} | {counts[c, 'accepted']} | {counts[c, 'warning']} | {counts[c, 'error']} |")
        lines.extend(['', '## Largest files and functions', ''])
        lines.extend(f"- `{f['path']}`: {f['lines']} lines" for f in scan['longest_files'][:5])
        lines.extend(f"- `{f['key']}:{f['line']}`: {f['function_lines']} lines, complexity {f['complexity']}"
                     for f in scan['longest_functions'][:5])
        lines.extend(['', '## Risks and clones (full inventory in health.json)', ''])
        for f in scan['findings']:
            if f['status'] != 'accepted' or f['category'] != 'complexity':
                lines.append(f"- {f['status']} `{f['key']}:{f['line']}` {f['metric']}={f['value']} "
                             f"(limit {f['limit']}) {f.get('origin', '')}".rstrip())
    return '\n'.join(lines) + '\n'


def publish(report, output):
    output.mkdir(parents=True, exist_ok=True)
    for name, body in [('health.md', markdown(report)), ('health.json', json.dumps(report, indent=2) + '\n')]:
        with tempfile.NamedTemporaryFile('w', dir=output, encoding='utf-8', delete=False) as f:
            f.write(body)
        os.replace(f.name, output / name)


def run(mode, steps, output):
    checks = dict.fromkeys(['instructions', 'quality'])
    checks.update(steps)
    revision = os.environ.get('GITHUB_SHA')
    if not revision and mode != 'staged' and Path('.git').exists():
        revision = subprocess.run(['git', 'rev-parse', 'HEAD'], capture_output=True, text=True).stdout.strip()
    report = dict(mode=mode, status='passed', utc=datetime.now(timezone.utc).isoformat(),
                  revision=revision or 'snapshot', checks={name: dict(status='skipped') for name in checks})
    for name, cmd in checks.items():
        print(f'\n== {name} ==', flush=True)
        start = time.monotonic()
        try:
            code = execute(name, cmd, report)
        except (ValueError, OSError, KeyError) as exc:
            print(f'{name}: {exc}', file=sys.stderr)
            code = 1
        report['checks'][name].update(status='failed' if code else 'passed', exit=code,
                                      seconds=round(time.monotonic() - start, 2))
        if code:
            report['status'] = 'failed'
            break
    if mode != 'staged':
        publish(report, output)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    group = parser.add_mutually_exclusive_group()
    for mode in ('staged', 'report', 'ci', 'all'):
        group.add_argument('--' + mode, dest='mode', action='store_const', const=mode)
    parser.set_defaults(mode='quick')
    parser.add_argument('--fetch', action='store_true', help='allow fetching GPUI test dependencies')
    parser.add_argument('--baseline', type=Path, help='also compare local timings in --all mode')
    args = parser.parse_args()
    if args.baseline and args.mode != 'all':
        parser.error('--baseline requires --all')
    if args.fetch and args.mode not in ('ci', 'all'):
        parser.error('--fetch requires --ci or --all')
    report = run(args.mode, commands(args.mode, args.fetch, args.baseline), OUTPUT)
    print(f"{args.mode}: {report['status']}" + (' · .build/governance/health.md' if args.mode != 'staged' else ''))
    return int(report['status'] != 'passed')


if __name__ == '__main__':
    sys.exit(main())
