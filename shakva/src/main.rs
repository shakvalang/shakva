use clap::Parser;
use shakva::driver::ShkArgs;

fn main() {
    shakva::driver::run(ShkArgs::parse());
}
