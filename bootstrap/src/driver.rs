use std::{path::PathBuf, process::ExitCode};

use clap::Parser;

use crate::{
    ci::{CompilerInstance, Config, run_ci},
    query::{analyze_package, codegen_package},
};

#[derive(Debug, Parser)]
pub struct Args {
    // Input source file.
    input: PathBuf,
}

pub fn run(args: Args) -> ExitCode {
    let Args { input } = args;
    let input = input.canonicalize().expect("TODO");

    let cfg = Config {};
    run_ci(cfg, |ci| {
        let package = analyze_package(ci, &input);
        if ci.dctx.has_errors() {
            report_errors(ci);
            return ExitCode::FAILURE;
        }
        // codegen_package(ci, package);
        // TODO: compile C source
        ExitCode::SUCCESS
    })
}

fn report_errors(ci: &CompilerInstance) {}
