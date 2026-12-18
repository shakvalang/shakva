use crate::{
    ci::{CompilerInstance, Config, run_ci},
    query::{analyze_package, codegen_package},
    source_file::{SourceFile, Span},
};
use clap::Parser;
use codespan_reporting::{
    diagnostic::{Diagnostic, Label},
    files::SimpleFile,
    term,
};
use std::{
    fs, io,
    path::PathBuf,
    process::{Command, ExitCode},
};

/// Compile a Shakva source file to C and run it.
#[derive(Debug, Parser)]
pub struct Args {
    /// Input source file.
    input: PathBuf,
}

/// Returns failure if compilation or execution fails.
pub fn run(args: Args) -> ExitCode {
    run_ci(Config {}, |ci| {
        let file = match ci.sm.load(&args.input) {
            Ok(file) => file,
            Err(error) => {
                eprintln!("error: {error}");
                return ExitCode::FAILURE;
            }
        };
        let Some(program) = analyze_package(ci, &file) else {
            report_errors(ci, &file);
            return ExitCode::FAILURE;
        };
        match build_and_run(&codegen_package(&program)) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    })
}

fn build_and_run(source: &str) -> io::Result<ExitCode> {
    let dir = tempfile::tempdir()?;
    let c_file = dir.path().join("main.c");
    let exe = dir.path().join("program");
    fs::write(&c_file, source)?;
    let status = Command::new("cc")
        .arg("-std=c11")
        .arg(c_file)
        .arg("-o")
        .arg(&exe)
        .status()
        .map_err(|error| io::Error::new(error.kind(), format!("could not run cc: {error}")))?;
    if !status.success() {
        return Err(io::Error::other(format!("cc failed with {status}")));
    }
    let status = Command::new(exe).status()?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn report_errors(ci: &CompilerInstance, file: &SourceFile) {
    let input = SimpleFile::new(file.path.to_string_lossy(), file.text.as_str());
    let range = |span: Span| {
        let local = file
            .local_span(span)
            .expect("all diagnostics refer to the single input file");
        usize::from(local.lo())..usize::from(local.hi())
    };
    for diag in ci.dctx.accumulated() {
        let mut labels = vec![Label::primary((), range(diag.primary_span))];
        labels.extend(
            diag.labels
                .into_iter()
                .map(|label| Label::secondary((), range(label.span)).with_message(label.msg)),
        );
        let diagnostic = Diagnostic::error()
            .with_message(diag.msg)
            .with_labels(labels);
        if let Err(error) = term::emit_to_io_write(
            &mut io::stderr().lock(),
            &term::Config::default(),
            &input,
            &diagnostic,
        ) {
            eprintln!("error: {error}");
        }
    }
}
