mod repl;
use clap::{Parser, Subcommand};

use repl::run_repl;

#[derive(Debug, Parser)]
#[command(version, about, long_about = None)]
#[command(propagate_version = true)]
pub struct ShkArgs {
    #[command(subcommand)]
    pub cmd: Option<ShkCommand>,
}

#[derive(Debug, Subcommand)]
pub enum ShkCommand {
    Repl,
}

pub fn run(args: ShkArgs) {
    let cmd = args.cmd.unwrap_or(ShkCommand::Repl);

    match cmd {
        ShkCommand::Repl => run_repl(),
    }
}
