use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "icr", version, about)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Validates the canonical Registry dataset.
    Validate {
        #[arg(default_value = "registry")]
        path: PathBuf,
    },
    /// Writes the generated JSON Schemas to a directory.
    Schema {
        #[arg(default_value = "schema")]
        output: PathBuf,
    },
    /// Prints one offering's record.
    Inspect {
        #[arg(long)]
        offering: String,
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Resolves the effective contract of an offering on a surface.
    Resolve {
        #[arg(long)]
        offering: String,
        #[arg(long)]
        surface: String,
        #[arg(long, default_value = "generation")]
        operation: String,
        #[arg(long, default_value = "2026-01-01T00:00:00Z")]
        as_of: String,
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Computes semantic changes between two Registry datasets.
    Diff {
        before: PathBuf,
        after: PathBuf,
        #[arg(long)]
        from: String,
        #[arg(long)]
        to: String,
    },
    /// Exports a deterministic snapshot of a Registry.
    Export {
        #[arg(long, default_value = "dist")]
        output: PathBuf,
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        #[arg(long)]
        source_revision: Option<String>,
    },
    /// Verifies a generated snapshot directory against its manifest.
    Verify {
        #[arg(default_value = "dist")]
        path: PathBuf,
    },
    /// Integrates a proposal and exports a private candidate JSON document.
    Integrate {
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        #[arg(long)]
        revision: String,
        proposal: PathBuf,
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Validates a proposal against a Registry and Git base without writing.
    ProposalValidate {
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        #[arg(long)]
        revision: String,
        proposal: PathBuf,
    },
    /// Verifies the candidate identity and revalidates its Registry graph.
    CandidateVerify {
        candidate: PathBuf,
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Recomputes and prints a verified candidate's semantic diff.
    CandidateDiff {
        candidate: PathBuf,
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Materializes a verified candidate as a Registry dataset.
    CandidateMaterialize {
        candidate: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Checks a review report against a candidate identity.
    Review {
        review: PathBuf,
        #[arg(long)]
        candidate: String,
        #[arg(long)]
        candidate_file: PathBuf,
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
}

pub(crate) use crate::cli_error::CliError;

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn operational_runtime_and_github_commands_are_not_exposed() {
        for command in [
            "scheduler",
            "schedule",
            "subq-research",
            "subq-probe",
            "research",
            "serve-webhook",
            "open-pull-request",
            "publish-candidate",
        ] {
            assert!(Cli::try_parse_from(["icr", command]).is_err(), "{command}");
        }
    }
}
