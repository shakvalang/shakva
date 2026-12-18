use std::{
    fs,
    process::{Command, Output},
};

fn run(source: &str) -> Output {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("input.shk");
    fs::write(&path, source).unwrap();
    Command::new(env!("CARGO_BIN_EXE_shkc"))
        .arg(path)
        .output()
        .unwrap()
}

#[test]
fn fibonacci() {
    // arrange
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../examples/fibonacci.shk");

    // act
    let result = Command::new(env!("CARGO_BIN_EXE_shkc"))
        .arg(path)
        .output()
        .unwrap();

    // assert
    assert!(result.status.success(), "{result:?}");
    assert_eq!(result.stdout, b"55\n");
    assert!(result.stderr.is_empty(), "{result:?}");
}

#[test]
fn evaluates_integer_programs() {
    // arrange
    let cases = [
        ("print(0); println(007 + 1)", "08\n"),
        ("println(9223372036854775806 + 1)", "9223372036854775807\n"),
        (
            "mut i := 0; while (i + 1 < 4) { i += 1 }; println(i)",
            "3\n",
        ),
        (
            "x := 7; mut i := 0; while i < 1 { x := x + 1; print(x); i += 1 }; println(x)",
            "87\n",
        ),
        ("mut int := 0\r\nint = (1 +\n 2) + 3\nprintln(int)", "6\n"),
    ];
    for (source, expected) in cases {
        // act
        let result = run(source);

        // assert
        assert!(result.status.success(), "{source}: {result:?}");
        assert_eq!(result.stdout, expected.as_bytes(), "{source}");
    }
}

#[test]
fn rejects_invalid_source_before_execution() {
    // arrange
    let cases = [
        ("x := 0\nx = 1", "immutable binding", "2:1"),
        ("x := 0; x += 2", "immutable binding", "1:9"),
        (
            "while 1 < 2 { println := 0 }",
            "cannot shadow `std.core.println`",
            "1:15",
        ),
        ("mut print := 1", "cannot shadow `std.core.print`", "1:5"),
        ("x := 1; x := 2", "duplicate binding", "1:9"),
        (
            "while 1 < 0 { x := 1 }\nprintln(x)",
            "unknown name `x`",
            "2:9",
        ),
        (
            "println(0)\nprintln(9223372036854775808)",
            "stage0 signed 64-bit limit",
            "2:9",
        ),
        ("mut x := 1\nx\n+= 2", "unexpected newline", "3:1"),
        ("println\n(1)", "unexpected newline", "2:1"),
        ("while 0 < 1 {", "expected `}`", "1:14"),
        ("println(1) println(2)", "expected a newline", "1:12"),
        ("while 1 {}", "comparison", "1:7"),
    ];
    for (source, message, location) in cases {
        // act
        let result = run(source);
        let error = String::from_utf8_lossy(&result.stderr);

        // assert
        assert!(!result.status.success(), "{source}");
        assert!(result.stdout.is_empty(), "{source}");
        assert!(error.contains(message), "{source}: {error}");
        assert!(
            error.contains(&format!("input.shk:{location}\n")),
            "{source}: {error}"
        );
    }
}

#[test]
fn checked_addition_stops_execution_on_overflow() {
    // arrange
    for source in [
        "println(9223372036854775807 + 1)",
        "mut n := 9223372036854775807; n += 1; println(n)",
    ] {
        // act
        let result = run(source);

        // assert
        assert!(!result.status.success(), "{source}");
        assert!(result.stdout.is_empty(), "{source}");
        assert!(
            String::from_utf8_lossy(&result.stderr)
                .contains("addition exceeds the stage0 signed 64-bit limit"),
            "{source}: {result:?}"
        );
    }
}
