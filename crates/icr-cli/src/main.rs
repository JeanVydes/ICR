//! Command-line entry point for ICR.

mod cli;
mod cli_error;
mod commands;
mod contribution;

use clap::Parser;
use std::process::ExitCode;

fn main() -> ExitCode {
    match commands::execute(cli::Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
