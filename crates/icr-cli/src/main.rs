//! Command-line entry point for ICR.

mod cli;
mod cli_error;
mod commands;
mod contribution;
mod operations;
mod providers;
mod research_candidate;
mod research_runtime;
mod task_executor;

use clap::Parser;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match commands::execute(cli::Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
