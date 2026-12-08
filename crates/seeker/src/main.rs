//! `seeker`: the single Seeker binary. Roles are subcommands (`coordinator`, `worker`, `run`,
//! `init`, `invite`, `join`, `ui`), plus `info` and `dev` tools. See ADR-0003.
//!
//! Module rule: `coordinator` and `worker` never import each other; they share only
//! `seeker-core` and `seeker-protocol`.

#![forbid(unsafe_code)]

mod cli;
mod client;
mod coordinator;
mod mandelbrot;
mod store;
mod worker;

fn main() -> std::process::ExitCode {
    match cli::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("seeker: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}
