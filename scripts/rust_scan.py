"""Small, line-preserving Rust lexer for repo checks; not a type checker."""
import re

# Lifetimes are not quotes. Raw strings may span many lines and contain comment markers.
TOKEN = re.compile(
    r'//[^\n]*|/\*|(?P<literal>(?:b|c)?r(?P<hash>\#*)".*?"(?P=hash)|'
    r'''"(?:\\.|[^"\\])*"|'(?:\\(?:x\w\w|u\{[\da-fA-F_]+\}|.)|[^'\\])')|'''
    r'(?P<code>(?:r#)?\w+|::|->|=>|&&|\|\||[^\s])', re.S,
)
BLOCK = re.compile(r'/\*|\*/')


def tokens(source, literals=False):
    pos, line = 0, 1
    while match := TOKEN.search(source, pos):
        line += source.count('\n', pos, match.start())
        if match.group('code'):
            yield match.group().removeprefix('r#'), line
        elif literals and match.group('literal'):
            yield match.group(), line
        pos = match.end()
        if match.group() == '/*':
            depth = 1
            for pair in BLOCK.finditer(source, pos):
                depth += 1 if pair.group() == '/*' else -1
                if depth == 0:
                    pos = pair.end()
                    break
            else:
                break
        line += source.count('\n', match.start(), pos)
