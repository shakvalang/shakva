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
PARSER = ["shkc/lex.shk", "shkc/parse.shk"]
CHECKER = [*PARSER, "shkc/check.shk", "shkc/driver.shk"]


def run(command, source, *, stdin=False):
    # shkc starts cc and the compiled program. Stop the whole group on timeout.
    with subprocess.Popen(
        command,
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


def check(command, source, *, expectations=None, stdin=False):
    expected = expectations / source.name if expectations else source
    stdout = expected.with_suffix(".stdout")
    stderr = expected.with_suffix(".stderr")
    if not stdout.is_file() and not stderr.is_file():
        return ["missing .stdout or .stderr expectation"]

    code, out, err = run(command, source, stdin=stdin)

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


def frontend(compiler, phase, selected=None):
    root = TESTS.parent
    expectations = TESTS / phase
    inputs = sorted(expectations.glob("*.shk"))
    inputs.append(root / "examples/fibonacci.shk")
    if phase == "checker":
        sources = [*CHECKER, "shkc/check_main.shk"]
        inputs.append(TESTS / "cli/run/shadowing.shk")
        for case in ("unknown_name", "unknown_assignment", "out_of_scope",
                     "string_add", "missing_comparison",
                     "duplicate_binding", "string_assignment", "string_add_assign", "shadow_println"):
            inputs.append(TESTS / "cli/reject" / f"{case}.shk")
    else:
        sources = [*PARSER, "shkc/main.shk"]
    with tempfile.TemporaryDirectory() as directory:
        exe = Path(directory) / phase
        subprocess.run([compiler, *sources, "-o", exe], cwd=root, check=True, timeout=30)
        for source in selected or inputs:
            errors = check([exe], source, expectations=expectations, stdin=True)
            if errors:
                print(f"FAIL {phase} {source}", *errors, sep="\n")
                return False
            print(f"PASS {phase} {source}")
        if selected or phase != "parser":
            return True
        # A self-parse must reach the last declaration, including its body.
        for source in sorted(root.glob("shkc/**/*.shk")):
            code, out, err = run([exe], source, stdin=True)
            data = source.read_bytes()
            header = f"File 0..{len(data)}\n".encode()
            items = re.findall(rb"^  \w+ \d+\.\.(\d+)", out, re.MULTILINE)
            complete = items and int(items[-1]) == len(data.rstrip())
            if code or err or not out.startswith(header) or not complete:
                print(f"FAIL parsing {source}", err.decode(errors="replace"))
                return False
            print(f"PASS parsing {source}")
    return True


def emitter_inputs():
    yield TESTS.parent / "examples/fibonacci.shk"
    yield from sorted((TESTS / "emitter").glob("*.shk"))
    for case in ("add_assign", "assignment", "comments", "leading_zeros", "max_int",
                 "mixed_newlines", "print", "shadowing", "unicode_identifier",
                 "while_condition", "wildcard"):
        yield TESTS / "cli/run" / f"{case}.shk"
    for case in ("addition_overflow", "add_assign_overflow", "wildcard_overflow"):
        yield TESTS / "cli/runtime" / f"{case}.shk"
    for case in ("duplicate_binding", "unknown_name", "literal_overflow"):
        yield TESTS / "cli/reject" / f"{case}.shk"
    yield TESTS / "checker/parse_error.shk"


def check_emitted(emitter, source):
    expectations = TESTS / "emitter"
    if source.parent in (TESTS / "cli/reject", TESTS / "checker"):
        # A failed translation must leave stdout empty, even for a late error.
        if not (expectations / source.with_suffix(".stderr").name).is_file():
            expectations = TESTS / "checker"
        return check([emitter], source, expectations=expectations, stdin=True)

    code, out, err = run([emitter], source, stdin=True)
    if code or err:
        return [f"emitter exited with {code}", err.decode(errors="replace")]

    program = emitter.parent / "program"
    build = subprocess.run(["cc", "-std=c11", "-pedantic-errors", "-x", "c", "-", "-o", program],
                           input=out, capture_output=True, timeout=10)
    if build.returncode:
        return ["cc failed", build.stderr.decode(errors="replace")]
    if source.parent == TESTS / "cli/runtime":
        return check([program], source, expectations=expectations)
    return check([program], source)


def emitter_suite(compiler, selected=None):
    with tempfile.TemporaryDirectory() as directory:
        emitter = Path(directory) / "emit"
        subprocess.run([compiler, *CHECKER, "shkc/emit.shk", "shkc/emit_main.shk", "-o", emitter],
                       cwd=TESTS.parent, check=True, timeout=30)
        for source in selected or emitter_inputs():
            try:
                errors = check_emitted(emitter, source.resolve())
            except (OSError, subprocess.TimeoutExpired) as error:
                errors = [str(error)]
            if errors:
                print(f"FAIL emitter {source}", *errors, sep="\n")
                return False
            print(f"PASS emitter {source}")
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=DEFAULT_COMPILER)
    phases = parser.add_mutually_exclusive_group()
    phases.add_argument("--checker", action="store_true", help="run only the Shakva checker")
    phases.add_argument("--emit-c", action="store_true", help="test the Shakva C generator with cc")
    parser.add_argument("files", nargs="*", type=Path, help="individual .shk cases")
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    if not compiler.is_file():
        parser.error(f"{compiler} not found. Run cargo build or pass --compiler")
    if args.checker:
        return int(not frontend(compiler, "checker", args.files))
    if args.emit_c or (args.files and all(p.resolve().parent == TESTS / "emitter" for p in args.files)):
        return int(not emitter_suite(compiler, args.files))
    for phase in ("parser", "checker"):
        if args.files and all(path.resolve().parent == TESTS / phase for path in args.files):
            return int(not frontend(compiler, phase, args.files))
    cases = args.files or list(discover())
    if not cases:
        parser.error("no CLI tests found")

    failed = 0
    for source in cases:
        if source.suffix != ".shk" or not source.is_file():
            parser.error(f"expected a .shk file, got {source}")
        try:
            errors = check([compiler, source.name], source)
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
        if not frontend(compiler, "parser") or not frontend(compiler, "checker"):
            return 1
        if not emitter_suite(compiler):
            return 1
    return int(failed > 0)


if __name__ == "__main__":
    sys.exit(main())
