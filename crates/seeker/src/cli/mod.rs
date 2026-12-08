//! Command-line parsing and dispatch to the role modules. Kept thin.

mod dev;
mod info;

use clap::{Parser, Subcommand};
use std::error::Error;

#[derive(Parser)]
#[command(
    name = "seeker",
    version,
    about = "Split work into tasks and run them on idle machines"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Print the version and check the native libraries linked into this build.
    Info,
    /// Developer tools for trying parts of Seeker on one machine.
    #[command(subcommand)]
    Dev(dev::DevCommand),
}

pub fn run() -> Result<(), Box<dyn Error>> {
    match Cli::parse().command {
        Command::Info => Ok(info::print_build_info()?),
        Command::Dev(command) => dev::run(command),
    }
}
