//! Command-line interface for the Registry.
//!
//! The CLI is a thin composition boundary: it parses arguments, calls the
//! knowledge core, and prints the result. It owns no domain rules.

use std::{path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "icr", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Validates the canonical Registry dataset.
    Validate {
        /// Location of the Registry data.
        #[arg(default_value = "registry")]
        path: PathBuf,
    },
    /// Writes the generated JSON Schemas to a directory.
    Schema {
        /// Directory the schemas are written to.
        #[arg(default_value = "schema")]
        output: PathBuf,
    },
}

fn main() -> ExitCode {
    match execute(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Every operation the CLI can fail with.
#[derive(Debug, thiserror::Error)]
enum CliError {
    /// The dataset is invalid.
    #[error(transparent)]
    Registry(#[from] icr::RegistryError),
    /// A generated schema could not be written.
    #[error(transparent)]
    Schema(#[from] icr::schema::SchemaError),
}

fn execute(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Validate { path } => {
            let registry = icr::Registry::load(&path)?;
            println!("{}", registry.validation_summary());
            Ok(())
        }
        Command::Schema { output } => {
            let written = icr::schema::write_committed(&output)?;
            for path in written {
                println!("{}", path.display());
            }
            Ok(())
        }
    }
}
