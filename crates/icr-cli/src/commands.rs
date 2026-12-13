use crate::{
    cli::{Cli, CliError, Command},
    contribution,
};

/// Prints a value as pretty JSON.
pub(crate) fn print_json<T: serde::Serialize>(value: &T) -> Result<(), CliError> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// Exports the snapshot as ordinary files in a new directory.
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
    std::fs::create_dir(output).map_err(|error| {
        CliError::Argument(format!(
            "creating snapshot directory {}: {error}",
            output.display()
        ))
    })?;
    let result: Result<(), CliError> = (|| {
        for artifact in &snapshot.artifacts {
            let path = output.join(artifact.path());
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|error| {
                    CliError::Argument(format!(
                        "creating snapshot directory {}: {error}",
                        parent.display()
                    ))
                })?;
            }
            std::fs::write(&path, artifact.bytes()).map_err(|error| {
                CliError::Argument(format!(
                    "writing snapshot artifact {}: {error}",
                    path.display()
                ))
            })?;
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(output);
    }
    result?;
    println!(
        "exported {} artifacts to {} (dataset digest {})",
        snapshot.artifacts.len(),
        output.display(),
        snapshot.manifest.dataset_digest
    );
    Ok(())
}

#[allow(
    clippy::too_many_lines,
    reason = "this is the exhaustive CLI command dispatch and delegates every operation"
)]
pub(crate) fn execute(cli: Cli) -> Result<(), CliError> {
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
            output,
        } => contribution::integrate_proposal(&registry, &revision, &proposal, output.as_deref()),
        Command::ProposalValidate {
            registry,
            revision,
            proposal,
        } => contribution::validate_proposal(&registry, &revision, &proposal),
        Command::CandidateVerify {
            candidate,
            registry,
        } => contribution::verify_candidate(&candidate, &registry),
        Command::CandidateDiff {
            candidate,
            registry,
        } => contribution::diff_candidate(&candidate, &registry),
        Command::CandidateMaterialize {
            candidate,
            output,
            registry,
        } => contribution::materialize_candidate(&candidate, &output, &registry),
        Command::Review {
            review,
            candidate,
            candidate_file,
            registry,
        } => contribution::check_review(&review, &candidate, &candidate_file, &registry),
    }
}
