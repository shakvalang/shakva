"""Run trusted Shakva CLI tests with a prebuilt shkc."""

import argparse
import difflib
import os
import re
from pathlib import Path
import signal
import subprocess
import sys
import tempfile

TESTS = Path(__file__).resolve().parent
DEFAULT_COMPILER = TESTS.parent / "target/debug/shkc"


def run(compiler, source, *, stdin=False):
    # shkc starts cc and the compiled program. Stop the whole group on timeout.
    with subprocess.Popen(
        [compiler] if stdin else [compiler, source.name],
        stdin=subprocess.PIPE if stdin else None,
        cwd=source.parent,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        start_new_session=True,
    ) as process:
        try:
            stdout, stderr = process.communicate(source.read_bytes() if stdin else None, timeout=10)
        except (subprocess.TimeoutExpired, KeyboardInterrupt):
            if os.name == "posix":
                os.killpg(process.pid, signal.SIGKILL)
            else:
                process.kill()
            raise
        return process.returncode, stdout, stderr


def check(compiler, source, *, parser=False):
    expected = TESTS / "parser" / source.name if parser else source
    stdout = expected.with_suffix(".stdout")
    stderr = expected.with_suffix(".stderr")
    if not stdout.is_file() and not stderr.is_file():
        return ["missing .stdout or .stderr expectation"]

    code, out, err = run(compiler, source, stdin=parser)

    errors = []
    expected_code = 1 if stderr.is_file() else 0
    if code != expected_code:
        errors.append(f"expected exit {expected_code}, got {code}")

    for path, actual in [(stdout, out), (stderr, err)]:
        expected = path.read_bytes() if path.is_file() else b""
        if expected != actual:
            diff = difflib.unified_diff(
                expected.decode(errors="backslashreplace").splitlines(keepends=True),
                actual.decode(errors="backslashreplace").splitlines(keepends=True),
                fromfile=path.name,
                tofile="actual " + path.suffix[1:],
            )
            for line in diff:
                errors.append(line.rstrip("\n"))
                if not line.endswith("\n"):
                    errors.append(r"\ No newline at end of file")
    return errors


def discover():
    yield from sorted((TESTS / "cli").rglob("*.shk"))
    # Only examples with expected output opt into the suite.
    for expected in sorted((TESTS.parent / "examples").glob("*.stdout")):
        yield expected.with_suffix(".shk")


def frontend(compiler, selected=None):
    root = TESTS.parent
    inputs = sorted((TESTS / "parser").glob("*.shk"))
    inputs.append(root / "examples/fibonacci.shk")
    with tempfile.TemporaryDirectory() as directory:
        exe = Path(directory) / "parse"
        subprocess.run([compiler, "shkc/lex.shk", "shkc/parse.shk", "shkc/main.shk", "-o", exe],
                       cwd=root, check=True, timeout=30)
        for source in selected or inputs:
            errors = check(exe, source, parser=True)
            if errors:
                print(f"FAIL parsing {source}", *errors, sep="\n")
                return False
            print(f"PASS parsing {source}")
        if selected:
            return True
        # A self-parse must reach the last declaration, including its body.
        for source in sorted(root.glob("shkc/**/*.shk")):
            code, out, err = run(exe, source, stdin=True)
            data = source.read_bytes()
            header = f"File 0..{len(data)}\n".encode()
            items = re.findall(rb"^  \w+ \d+\.\.(\d+)", out, re.MULTILINE)
            complete = items and int(items[-1]) == len(data.rstrip())
            if code or err or not out.startswith(header) or not complete:
                print(f"FAIL parsing {source}", err.decode(errors="replace"))
                return False
            print(f"PASS parsing {source}")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=DEFAULT_COMPILER)
    parser.add_argument("files", nargs="*", type=Path, help="individual .shk cases")
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    if not compiler.is_file():
        parser.error(f"{compiler} not found. Run cargo build or pass --compiler")
    if args.files and all(path.resolve().parent == TESTS / "parser" for path in args.files):
        return int(not frontend(compiler, args.files))
    cases = args.files or list(discover())
    if not cases:
        parser.error("no CLI tests found")

    failed = 0
    for source in cases:
        if source.suffix != ".shk" or not source.is_file():
            parser.error(f"expected a .shk file, got {source}")
        try:
            errors = check(compiler, source)
        except (OSError, subprocess.TimeoutExpired) as error:
            errors = [str(error)]
        if errors:
            failed += 1
            print(f"FAIL {source}", *errors, sep="\n")
        else:
            print(f"PASS {source}")
    print(f"{len(cases) - failed} passed, {failed} failed")
    if not args.files:
        from check_lexer import check_lexer
        check_lexer(compiler)
        if not frontend(compiler):
            return 1
    return int(failed > 0)


if __name__ == "__main__":
    sys.exit(main())
