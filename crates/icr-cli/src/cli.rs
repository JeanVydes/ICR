use std::{net::SocketAddr, path::PathBuf};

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
    /// Prints one offering's record.
    Inspect {
        /// The offering identity.
        #[arg(long)]
        offering: String,
        /// Location of the Registry data.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Resolves the effective contract of an offering on a surface.
    Resolve {
        /// The offering identity.
        #[arg(long)]
        offering: String,
        /// The surface identity.
        #[arg(long)]
        surface: String,
        /// The operation, such as `generation`.
        #[arg(long, default_value = "generation")]
        operation: String,
        /// The evaluation time, as an RFC 3339 timestamp.
        #[arg(long, default_value = "2026-01-01T00:00:00Z")]
        as_of: String,
        /// Location of the Registry data.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Computes the semantic changes between two Registry datasets.
    Diff {
        /// The earlier Registry dataset.
        before: PathBuf,
        /// The later Registry dataset.
        after: PathBuf,
        /// The Git revision of the earlier dataset.
        #[arg(long)]
        from: String,
        /// The Git revision of the later dataset.
        #[arg(long)]
        to: String,
    },
    /// Publishes a deterministic snapshot of the Registry.
    Export {
        /// Output directory.
        #[arg(long, default_value = "dist")]
        output: PathBuf,
        /// Location of the Registry data.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        /// The Git revision the snapshot is published from, if known.
        #[arg(long)]
        source_revision: Option<String>,
    },
    /// Verifies a published distribution against its manifest.
    Verify {
        /// The published distribution directory.
        #[arg(default_value = "dist")]
        path: PathBuf,
    },
    /// Integrates a proposal into a candidate and prints its semantic changes.
    Integrate {
        /// Location of the Registry data.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        /// The Git revision the dataset is at.
        #[arg(long)]
        revision: String,
        /// The proposal document.
        proposal: PathBuf,
    },
    /// Checks a review report against a candidate identity.
    Review {
        /// The review report.
        review: PathBuf,
        /// The candidate, as `<base revision>@<digest>`.
        #[arg(long)]
        candidate: String,
    },
    /// Materializes, pushes and opens a draft pull request for a candidate.
    OpenPullRequest {
        /// GitHub repository in `owner/name` form.
        #[arg(long)]
        repository: String,
        /// Local repository whose configured remote has push access.
        #[arg(long)]
        repo_path: PathBuf,
        /// Registry directory relative to the local repository.
        #[arg(long, default_value = "registry")]
        registry_dir: PathBuf,
        /// Git remote used to verify the base and push the candidate branch.
        #[arg(long, default_value = "origin")]
        remote: String,
        /// Target branch.
        #[arg(long)]
        base: String,
        /// Pull request title.
        #[arg(long)]
        title: String,
        /// Pull request description.
        #[arg(long, default_value = "")]
        body: String,
        /// Candidate identity as `<base revision>@<digest>`; the PR is opened as a draft for review.
        #[arg(long)]
        candidate: String,
    },
    /// Publishes a candidate snapshot after its current GitHub PR head is independently approved.
    PublishCandidate {
        /// GitHub repository in `owner/name` form.
        #[arg(long)]
        repository: String,
        /// Local repository with the configured remote.
        #[arg(long)]
        repo_path: PathBuf,
        /// Registry directory relative to the local repository.
        #[arg(long, default_value = "registry")]
        registry_dir: PathBuf,
        /// Git remote used to verify current base and candidate branches.
        #[arg(long, default_value = "origin")]
        remote: String,
        /// Target branch.
        #[arg(long)]
        base: String,
        /// GitHub pull request number.
        #[arg(long)]
        pull_request: u64,
        /// Candidate identity as `<base revision>@<digest>`.
        #[arg(long)]
        candidate: String,
        /// Pre-review evidence bundle whose index must match the candidate.
        #[arg(long)]
        evidence_bundle: PathBuf,
        /// Output directory for the deterministic snapshot.
        #[arg(long, default_value = "dist")]
        output: PathBuf,
    },
    /// Executes bounded, synthetic `SubQ` raw protocol probes.
    SubqProbe {
        /// File receiving the evidence bundle (credentials are never included).
        #[arg(long, default_value = "work/subq-probe-evidence.json")]
        output: PathBuf,
    },
    /// Runs the persistent bounded task scheduler until interrupted.
    Scheduler {
        /// SQLite operational database.
        #[arg(long, default_value = ".icr/operations.sqlite")]
        database: PathBuf,
        /// Canonical Registry snapshot used for candidate publication.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        /// Directory receiving durable research reports and proposals.
        #[arg(long, default_value = "work/maintenance-runs")]
        output_dir: PathBuf,
        /// Delay between durable schedule polls.
        #[arg(long, default_value_t = 5)]
        poll_seconds: u64,
        /// Maximum task execution lease.
        #[arg(long, default_value_t = 1800)]
        lease_seconds: u64,
        /// Maximum concurrent workers.
        #[arg(long, default_value_t = 1)]
        workers: usize,
    },
    /// Adds or replaces a persistent periodic Registry validation schedule.
    Schedule {
        /// SQLite operational database.
        #[arg(long, default_value = ".icr/operations.sqlite")]
        database: PathBuf,
        /// Stable schedule identity.
        #[arg(long)]
        id: String,
        /// Recurrence interval in seconds.
        #[arg(long)]
        every_seconds: u64,
        /// Registry revision captured on generated tasks, if known.
        #[arg(long)]
        base_revision: String,
        /// Location of the Registry data used to verify the base.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        /// JSON task payload containing a registered executor kind.
        #[arg(long)]
        payload: PathBuf,
    },
    /// Admits one durable live `SubQ` research run for the scheduler.
    SubqResearch {
        /// SQLite operational database.
        #[arg(long, default_value = ".icr/operations.sqlite")]
        database: PathBuf,
        /// Stable task identity.
        #[arg(long)]
        id: String,
        /// Immutable Registry revision used for proposal/candidate identity.
        #[arg(long)]
        base_revision: String,
        /// Location of the Registry data used to verify the base.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
    },
    /// Serves the authenticated GitHub pull-request webhook endpoint.
    ServeWebhook {
        /// Address to bind. Terminate TLS in the deployment ingress.
        #[arg(long, default_value = "127.0.0.1:8080")]
        listen: SocketAddr,
        /// SQLite operational database.
        #[arg(long, default_value = ".icr/operations.sqlite")]
        database: PathBuf,
        /// The `GITHUB_WEBHOOK_SECRET` environment variable provides the signing secret.
        /// Allowed `owner/repository` (repeat for multiple repositories).
        #[arg(long = "allow-repository", required = true)]
        allowed_repositories: Vec<String>,
        /// Reviewer logins authorized to submit review events.
        #[arg(long = "allow-reviewer")]
        allowed_reviewers: Vec<String>,
    },
    /// Runs one bounded probe-backed research configuration to a reviewable proposal.
    Research {
        /// Location of the Registry data.
        #[arg(long, default_value = "registry")]
        registry: PathBuf,
        /// Git revision the proposal is based on.
        #[arg(long)]
        revision: String,
        /// Bounded research inputs, authorized probe specifications and proposal.
        #[arg(long)]
        config: PathBuf,
        /// Output JSON containing verified reports and the pending proposal.
        #[arg(long)]
        output: PathBuf,
    },
}

pub(crate) use crate::cli_error::CliError;

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::Parser;

    #[test]
    fn production_commands_are_parseable() {
        assert!(Cli::try_parse_from(["icr", "scheduler"]).is_ok());
        assert!(Cli::try_parse_from(["icr", "serve-webhook", "--allow-repository", "a/b"]).is_ok());
    }
}
