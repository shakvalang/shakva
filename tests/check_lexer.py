"""Check the spelling tables and execute the compiled Shakva lexer."""

import json
import re
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def spellings(sketch, name):
    # These two lists contain only unescaped, single-quoted spellings.
    pattern = rf"const\s+{name}\s*:=\s*\[((?:'[^'\\]+'|[,\s])*)\]"
    match = re.search(pattern, sketch)
    if not match:
        raise ValueError(f"cannot read {name} in shkc/lex.shk")
    words = re.findall(r"'([^']+)'", match[1])
    if not words:
        raise ValueError(f"empty {name} in shkc/lex.shk")
    if len(set(words)) != len(words):
        raise ValueError(f"duplicate spelling in {name}")
    return words


def check_tables(sketch, grammar):
    keywords = spellings(sketch, "keywords")
    punctuation = spellings(sketch, "punctuation")
    for i, prefix in enumerate(punctuation):
        for longer in punctuation[i + 1:]:
            if longer.startswith(prefix):
                raise ValueError(f"{longer!r} must precede {prefix!r} in punctuation")

    productions = re.sub(r"\(\*.*?\*\)", "", grammar, flags=re.DOTALL)
    required = set(re.findall(r'"([^"]+)"', productions))
    fixed = set(keywords + punctuation + ["_"])
    if required - fixed:
        raise ValueError(f"missing grammar spellings {sorted(required - fixed)}")
    tags = {"IntLit", "FloatLit", "StrLit", "Comment", "WS", "NewLine", "Ident", "Unknown"}
    return fixed, tags


def check_case(case, fixed, tags):
    source = case["source"].encode("utf-8")
    tokens = case["tokens"]
    if not tokens or tokens[-1] != ["Eof", len(source)]:
        raise ValueError(f"missing EOF at byte {len(source)} in {source!r}")
    start = 0
    for kind, end, *payload in tokens[:-1]:
        if kind not in fixed and kind not in tags:
            raise ValueError(f"unknown token kind {kind!r} in {source!r}")
        if kind == "Eof" or not start < end <= len(source):
            raise ValueError(f"invalid {kind} span [{start}, {end}) in {source!r}")
        text = source[start:end].decode("utf-8")
        if kind == "StrLit":
            if len(payload) != 1 or type(payload[0]) is not bool:
                raise ValueError(f"expected a termination flag in {source!r}")
            # An escaped quote at EOF does not close the literal.
            suffix = "'" if payload[0] else r"\\?"
            if not re.fullmatch(r"'(?:[^'\\\r\n]|\\[^\r\n])*" + suffix, text):
                raise ValueError(f"inconsistent termination flag for {text!r}")
        elif payload:
            raise ValueError(f"unexpected payload for {kind!r} in {source!r}")
        if kind in fixed and text != kind:
            raise ValueError(f"expected {kind!r}, found {text!r} in {source!r}")
        start = end
    if start != len(source):
        raise ValueError(f"uncovered bytes starting at {start} in {source!r}")


def check_output(exe, source, tokens=None):
    data = subprocess.run([exe], input=source, capture_output=True, check=True, timeout=10).stdout
    offset = 0
    for base in (0, 7):
        pos = base
        actual = []
        while True:
            fields = []
            for _ in range(4):
                stop = data.index(b" ", offset)
                fields.append(data[offset:stop])
                offset = stop + 1
            kind = fields[0].decode()
            start, end, terminated = map(int, fields[1:])
            if start != pos or not start <= end <= base + len(source):
                raise ValueError(f"bad span {fields} at {pos}")
            if (kind == "Eof") != (start == end):
                raise ValueError(f"no progress or nonempty EOF at {fields}")
            spelling = source[start-base:end-base] + b"\n"
            if not data.startswith(spelling, offset):
                raise ValueError(f"wrong spelling for {fields}")
            offset += len(spelling)
            pos = end
            entry = [kind, end-base]
            if kind == "StrLit":
                entry.append(bool(terminated))
            if actual and actual[-1][0] == "Eof":
                if entry != ["Eof", len(source)]:
                    raise ValueError(f"unstable EOF {fields}")
                break
            actual.append(entry)
        if tokens is not None and actual != tokens:
            raise ValueError(f"{source!r} at {base}: expected {tokens}, got {actual}")
    if offset != len(data):
        raise ValueError("unexpected trailing tokens")


def check_lexer(compiler):
    sketch = (ROOT / "shkc/lex.shk").read_text(encoding="utf-8")
    grammar = (ROOT / "docs/shakva.ebnf").read_text(encoding="utf-8")
    fixed, tags = check_tables(sketch, grammar)
    cases = json.loads((ROOT / "tests/lexer.json").read_text(encoding="utf-8"))
    for case in cases:
        check_case(case, fixed, tags)
    with tempfile.TemporaryDirectory() as directory:
        exe = Path(directory) / "tokens"
        subprocess.run([compiler, "shkc/lex.shk", "tests/tokens.shk", "-o", exe],
                       cwd=ROOT, check=True, timeout=30)
        for case in cases:
            check_output(exe, case["source"].encode(), case["tokens"])
        for path in [ROOT / "examples/fibonacci.shk", *ROOT.glob("shkc/**/*.shk")]:
            check_output(exe, path.read_bytes())
    print(f"Checked {len(fixed)} fixed spellings and {len(cases)} lexer fixtures")


if __name__ == "__main__":
    check_lexer(ROOT / "target/debug/shkc")
