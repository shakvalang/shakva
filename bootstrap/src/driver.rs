use crate::{
    ci::{CompilerInstance, Config, run_ci},
    query::compile_package,
    source_file::Span,
};
use clap::Parser;
use codespan_reporting::{
    diagnostic::{Diagnostic, Label},
    files::SimpleFiles,
    term,
};
use std::{
    fs, io,
    path::PathBuf,
    process::{Command, ExitCode},
};

/// Compile and run independent Shakva files in order.
#[derive(Debug, Parser)]
pub struct Args {
    /// Source files in execution order.
    #[arg(required = true)]
    input: Vec<PathBuf>,
    /// Save an executable instead of running it.
    #[arg(short)]
    output: Option<PathBuf>,
}

/// Returns failure if compilation or execution fails.
pub fn run(args: Args) -> ExitCode {
    run_ci(Config {}, |ci| {
        if let Some(output) = &args.output
            && let Ok(dest) = output.canonicalize()
            && args
                .input
                .iter()
                .any(|p| p.canonicalize().is_ok_and(|src| src == dest))
        {
            eprintln!("error: executable would overwrite a source file");
            return ExitCode::FAILURE;
        }
        let mut files = vec![];
        for path in &args.input {
            files.push(match ci.sm.load(path) {
                Ok(file) => file,
                Err(error) => {
                    eprintln!("error: {error}");
                    return ExitCode::FAILURE;
                }
            });
        }
        let Some(program) = compile_package(ci, &files) else {
            report_errors(ci);
            return ExitCode::FAILURE;
        };
        if let Some(output) = &args.output
            && let Ok(dest) = output.canonicalize()
            && ci.sm.get_by_path(&dest).is_some()
        {
            eprintln!("error: executable would overwrite a source file");
            return ExitCode::FAILURE;
        }
        match build_and_run(&program, args.output) {
            Ok(code) => code,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    })
}

fn build_and_run(source: &str, output: Option<PathBuf>) -> io::Result<ExitCode> {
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
    if let Some(output) = output {
        // Publish only a complete executable, even across filesystems.
        let staged = tempfile::NamedTempFile::new_in(
            output.parent().unwrap_or_else(|| std::path::Path::new(".")),
        )?;
        fs::copy(exe, staged.path())?;
        staged.persist(output)?;
        return Ok(ExitCode::SUCCESS);
    }
    let status = Command::new(exe).status()?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn report_errors(ci: &CompilerInstance) {
    for diag in ci.dctx.accumulated() {
        let mut input = SimpleFiles::new();
        let mut ids = std::collections::HashMap::new();
        let mut label = |span: Span, style| {
            let (file, local) = ci
                .sm
                .resolve_span(span)
                .expect("diagnostic spans refer to registered sources");
            let id = *ids
                .entry(file.path.clone())
                .or_insert_with(|| input.add(file.path.display().to_string(), file.text.clone()));
            Label::new(style, id, usize::from(local.lo())..usize::from(local.hi()))
        };
        use codespan_reporting::diagnostic::LabelStyle;
        let mut labels = vec![label(diag.primary_span, LabelStyle::Primary)];
        labels.extend(
            diag.labels
                .into_iter()
                .map(|l| label(l.span, LabelStyle::Secondary).with_message(l.msg)),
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
