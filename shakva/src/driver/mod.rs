mod repl;
#[cfg(feature = "dev-tools")]
mod xtask;

use clap::{Parser, Subcommand};

use repl::run_repl;

#[cfg(feature = "dev-tools")]
use xtask::{XtaskArgs, run_xtask};

pub fn run(args: ShkArgs) {
    let cmd = args.cmd.unwrap_or(ShkCommand::Repl);

    match cmd {
        ShkCommand::Repl => run_repl(),
        #[cfg(feature = "dev-tools")]
        ShkCommand::Xtask(args) => run_xtask(args),
    }
}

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
    #[cfg(feature = "dev-tools")]
    Xtask(XtaskArgs),
}
