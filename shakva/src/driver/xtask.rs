use std::{
    fs::{create_dir_all, write},
    path::PathBuf,
};

use clap::{Args, Subcommand};

use crate::syntax;

pub(super) fn run_xtask(args: XtaskArgs) {
    match args.cmd {
        XtaskCommand::GenerateSyntax { output_dir } => run_generate_syntax(output_dir),
    }
}

#[derive(Debug, Args)]
pub struct XtaskArgs {
    #[command(subcommand)]
    pub cmd: XtaskCommand,
}

#[derive(Debug, Subcommand)]
pub enum XtaskCommand {
    GenerateSyntax {
        #[arg(short, long)]
        output_dir: PathBuf,
    },
}

fn run_generate_syntax(output_dir: PathBuf) {
    let generated_syntax = syntax::codegen::generate();

    create_dir_all(&output_dir).unwrap();

    write(output_dir.join("kind.rs"), generated_syntax.kind).unwrap();
}
