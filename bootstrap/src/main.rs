use clap::Parser;

use shkc::driver::{Args, run};

fn main() -> std::process::ExitCode {
    run(Args::parse())
}
