#!/usr/bin/env python3
"""Check explicit Rust module paths against docs/architecture.md, without expanding macros."""
import argparse
from pathlib import Path
import re
import sys

LAYERS = (
    "backend changes config engine_session i18n json media model storage tools video",
    "facefix hunyuan longclip ltx refmod repaint timed timeline upscale wan",
    "runtime validation",
    "board download production prompt_templates queue",
    "ui",
)
LEVEL = {name: level for level, names in enumerate(LAYERS) for name in names.split()}
# These foundational modules must also avoid cycles inside their layer.
ALLOWED = {"json": set(), "model": set(), "i18n": {"json", "model"}, "tools": {"model", "i18n"}}

# Consume literals and comments before inspecting path segments. A lifetime such as
# 'a remains a normal token rather than starting an unterminated character literal.
TOKEN = re.compile(
    r'//[^\n]*|/\*|(?:b|c)?r(?P<hash>\#*)".*?"(?P=hash)|'
    r'''"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])'|(?P<code>(?:r#)?\w+|::|[{};,!*])''',
    re.S,
)
BLOCK = re.compile(r"/\*|\*/")


def tokens(source):
    pos, line = 0, 1
    while match := TOKEN.search(source, pos):
        line += source.count("\n", pos, match.start())
        if match.group("code"):
            yield match.group().removeprefix("r#"), line
        pos = match.end()
        if match.group() == "/*":
            depth = 1
            for pair in BLOCK.finditer(source, pos):
                depth += 1 if pair.group() == "/*" else -1
                if depth == 0:
                    pos = pair.end()
                    break
        line += source.count("\n", match.start(), pos)


def roots(words, i):
    """First segments of a path or grouped import, ignoring nested members."""
    if words[i] != "{":
        yield i
        return
    depth = 0
    for j in range(i, len(words) - 1):
        if words[j] == "{":
            depth += 1
        elif words[j] == "}":
            depth -= 1
            if not depth:
                return
        if depth == 1 and words[j] in ("{", ",") and words[j+1] != "}":
            yield j + 1


def check(path, source):
    module = path.parts[0] if len(path.parts) > 1 else path.stem
    if module != "main" and module not in LEVEL:
        yield f"{path}:1: unclassified module '{module}'"
        return
    items = list(tokens(source))
    words = [word for word, _ in items] + ["", ""]
    # mod.rs and foo.rs represent the same module depth in Rust's two layouts.
    depth = len(path.parts) - (path.name == "mod.rs")
    braces = []
    for i, (word, line) in enumerate(items):
        if module == "main":
            if word == "mod" and not braces and words[i+1] not in LEVEL:
                yield f"{path}:{line}: unclassified module '{words[i+1]}'"
        if word == "{":
            inline = i >= 2 and words[i-2] == "mod"
            braces.append(inline)
            depth += inline
        elif word == "}" and braces:
            depth -= braces.pop()
        if module == "main":
            continue  # Composition root wires all five layers.
        if module in ("json", "model") and word in ("tr", "lprintln", "leprintln") and words[i+1] == "!":
            yield f"{path}:{line}: {module} cannot depend on localization"
        if word == "use":
            start = i + 1
        elif word == "crate" and words[i+1] == "::":
            start = i + 2
        elif word == "super" and words[i+1] == "::":
            start = i
            while words[start] == "super" and words[start+1] == "::":
                start += 2
            if (start - i) // 2 != depth:
                continue
        else:
            continue
        for j in roots(words, start):
            target = words[j]
            if target == "*":
                yield f"{path}:{items[j][1]}: use explicit crate imports instead of a root glob"
            if target not in LEVEL or target == module:
                continue
            if LEVEL[target] > LEVEL[module] or (module in ALLOWED and target not in ALLOWED[module]):
                yield f"{path}:{items[j][1]}: forbidden dependency {module} -> {target}"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("src", nargs="?", type=Path, default=Path(__file__).resolve().parents[1] / "src")
    parser.add_argument("--sizes", action="store_true",
                        help="report physical line counts (including tests, comments and blank lines)")
    args = parser.parse_args()
    src = args.src
    files = sorted(src.rglob("*.rs"))
    if not files:
        parser.error(f"no Rust files under {src}")
    errors, sizes = [], []
    for path in files:
        source = path.read_text()
        relative = path.relative_to(src)
        errors.extend(check(relative, source))
        if args.sizes:
            sizes.append((len(source.splitlines()), relative))
    if args.sizes:
        # Size prompts a review, not a layer violation or an automatic split.
        print(f"{sum(n for n, _ in sizes)} lines; "
              f"{sum(n > 500 for n, _ in sizes)} over 500; "
              f"{sum(n > 1000 for n, _ in sizes)} over 1000")
        for count, path in sorted(sizes, key=lambda item: (-item[0], item[1])):
            print(f"{count:5}  {path}")
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print(f"Architecture OK: {len(files)} Rust files, {len(LAYERS)} layers")
    return 0


if __name__ == "__main__":
    sys.exit(main())
