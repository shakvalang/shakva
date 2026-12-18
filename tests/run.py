"""Run trusted Shakva CLI tests with a prebuilt shkc."""

import argparse
import difflib
import os
from pathlib import Path
import signal
import subprocess
import sys

TESTS = Path(__file__).resolve().parent
DEFAULT_COMPILER = TESTS.parent / "target/debug/shkc"


def run(compiler, source):
    # shkc starts cc and the compiled program. Stop the whole group on timeout.
    with subprocess.Popen(
        [compiler, source.name],
        cwd=source.parent,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        start_new_session=True,
    ) as process:
        try:
            stdout, stderr = process.communicate(timeout=10)
        except (subprocess.TimeoutExpired, KeyboardInterrupt):
            if os.name == "posix":
                os.killpg(process.pid, signal.SIGKILL)
            else:
                process.kill()
            raise
        return process.returncode, stdout, stderr


def check(compiler, source):
    stdout = source.with_suffix(".stdout")
    stderr = source.with_suffix(".stderr")
    if not stdout.is_file() and not stderr.is_file():
        return ["missing .stdout or .stderr expectation"]

    code, out, err = run(compiler, source)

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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=DEFAULT_COMPILER)
    parser.add_argument("files", nargs="*", type=Path, help="individual .shk cases")
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    if not compiler.is_file():
        parser.error(f"{compiler} not found. Run cargo build or pass --compiler")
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
    return int(failed > 0)


if __name__ == "__main__":
    sys.exit(main())
