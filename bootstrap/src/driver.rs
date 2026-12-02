use std::path::PathBuf;

use clap::Parser;

use crate::ci::{Config, run_ci};

#[derive(Debug, Parser)]
pub struct Args {
    // Input source file.
    input: PathBuf,
}

pub fn run(args: Args) {
    let Args { input } = args;

    let cfg = Config {};
    run_ci(cfg, |ci| {});
}
