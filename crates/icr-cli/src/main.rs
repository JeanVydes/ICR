//! Command-line interface for the Registry.
//!
//! The CLI is a thin composition boundary: it parses arguments, calls the
//! knowledge core, and prints the result. It owns no domain rules.

use std::{path::PathBuf, process::ExitCode};

mod contribution;
mod subq_probe;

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
    /// Executes bounded, synthetic `SubQ` raw protocol probes.
    SubqProbe {
        /// Local JSON secret store. Only its `subq` field is read.
        #[arg(long, default_value = "/home/jean/.config/norte-code/secrets.json")]
        credentials: PathBuf,
        /// File receiving the evidence bundle (credentials are never included).
        #[arg(long, default_value = "work/subq-probe-evidence.json")]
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
    /// The request was not well formed.
    #[error("invalid argument: {0}")]
    Argument(String),
    /// Resolution rejected the request.
    #[error(transparent)]
    Resolution(#[from] icr::resolution::ResolutionError),
    /// The semantic diff failed.
    #[error(transparent)]
    Diff(#[from] icr::canonical::CanonicalError),
    /// Publication failed.
    #[error(transparent)]
    Publication(#[from] icr::publication::PublicationError),
    /// A manifest version is invalid.
    #[error(transparent)]
    Manifest(#[from] icr::ledger::ManifestError),
    /// Output could not be encoded.
    #[error("encoding output: {0}")]
    Encoding(#[from] serde_json::Error),
    /// The proposal could not be integrated.
    #[error(transparent)]
    Integration(#[from] icr::integration::IntegrationError),
    /// The review is not admissible.
    #[error(transparent)]
    Review(#[from] icr::review::ReviewError),
    /// The live probe could not complete safely.
    #[error(transparent)]
    Probe(#[from] icr::probe::SubqProbeError),
}

/// Prints a value as pretty JSON.
fn print_json<T: serde::Serialize>(value: &T) -> Result<(), CliError> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// Publishes a snapshot and reports what happened.
fn export(
    output: &std::path::Path,
    registry: &std::path::Path,
    source_revision: Option<String>,
) -> Result<(), CliError> {
    let registry = icr::Registry::load(registry)?;
    let source_revision = source_revision
        .map(|revision| {
            revision
                .parse()
                .map_err(|_| CliError::Argument(format!("invalid revision: {revision}")))
        })
        .transpose()?;
    let schema_version =
        icr::ledger::RegistrySchemaVersion::new(icr::ledger::RegistrySchemaVersion::CURRENT)?;
    let snapshot = icr::publication::generate(&registry, schema_version, source_revision)?;
    let outcome = icr::publication::publish(&snapshot, output)?;
    println!(
        "published {} artifacts to {} as generation {} (dataset digest {})",
        snapshot.artifacts.len(),
        output.display(),
        outcome.generation(),
        snapshot.manifest.dataset_digest
    );
    if let icr::publication::PublicationOutcome::PublishedWithCleanupFailure { error, .. } =
        &outcome
    {
        eprintln!("warning: published, but cleanup failed: {error}");
    }
    Ok(())
}

fn execute(cli: Cli) -> Result<(), CliError> {
    match cli.command {
        Command::Validate { path } => {
            let registry = icr::Registry::load(&path)?;
            println!("{}", registry.validation_summary());
            Ok(())
        }
        Command::Schema { output } => {
            for path in icr::schema::write_committed(&output)? {
                println!("{}", path.display());
            }
            Ok(())
        }
        Command::Inspect { offering, registry } => {
            let registry = icr::Registry::load(&registry)?;
            let id: icr::identity::OfferingId = offering
                .parse()
                .map_err(|_| CliError::Argument(format!("invalid offering id: {offering}")))?;
            let record = registry
                .offerings()
                .get(&id)
                .ok_or_else(|| CliError::Argument(format!("unknown offering: {offering}")))?;
            print_json(record)
        }
        Command::Resolve {
            offering,
            surface,
            operation,
            as_of,
            registry,
        } => {
            let registry = icr::Registry::load(&registry)?;
            let operation = serde_json::from_value(serde_json::Value::String(operation))
                .map_err(|_| CliError::Argument("unknown operation".to_owned()))?;
            let request = icr::resolution::ResolutionRequest {
                offering: offering
                    .parse()
                    .map_err(|_| CliError::Argument(format!("invalid offering id: {offering}")))?,
                surface: surface
                    .parse()
                    .map_err(|_| CliError::Argument(format!("invalid surface id: {surface}")))?,
                operation,
                conditions: icr::knowledge::Applicability::unrestricted(),
                as_of: as_of
                    .parse()
                    .map_err(|_| CliError::Argument(format!("invalid timestamp: {as_of}")))?,
            };
            print_json(&icr::resolve(&registry, &request)?)
        }
        Command::Diff {
            before,
            after,
            from,
            to,
        } => {
            let before = icr::Registry::load(&before)?;
            let after = icr::Registry::load(&after)?;
            let from = from
                .parse()
                .map_err(|_| CliError::Argument(format!("invalid revision: {from}")))?;
            let to = to
                .parse()
                .map_err(|_| CliError::Argument(format!("invalid revision: {to}")))?;
            print_json(&icr::ledger::diff(&before, &after, from, to)?)
        }
        Command::Export {
            output,
            registry,
            source_revision,
        } => export(&output, &registry, source_revision),
        Command::Verify { path } => {
            let manifest = icr::publication::verify(&path)?;
            println!(
                "verified {} artifacts (dataset digest {})",
                manifest.artifacts.len(),
                manifest.dataset_digest
            );
            Ok(())
        }
        Command::Integrate {
            registry,
            revision,
            proposal,
        } => contribution::integrate_proposal(&registry, &revision, &proposal),
        Command::Review { review, candidate } => contribution::check_review(&review, &candidate),
        Command::SubqProbe {
            credentials,
            output,
        } => subq_probe::execute(&credentials, &output).map_err(CliError::Argument),
    }
}
