use crate::{
    cli::{Cli, CliError, Command},
    contribution, operations,
    providers::subq::{self, SubqResearchExecutor},
    research_runtime,
    task_executor::TaskExecutorRegistry,
};

/// Prints a value as pretty JSON.
pub(crate) fn print_json<T: serde::Serialize>(value: &T) -> Result<(), CliError> {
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

#[allow(
    clippy::too_many_lines,
    reason = "this is the exhaustive CLI command dispatch and delegates every operation"
)]
pub(crate) async fn execute(cli: Cli) -> Result<(), CliError> {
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
        Command::OpenPullRequest {
            repository,
            repo_path,
            registry_dir,
            remote,
            base,
            title,
            body,
            candidate,
        } => contribution::open_github_pr(
            &repository,
            &repo_path,
            &registry_dir,
            &remote,
            &base,
            &title,
            &body,
            &candidate,
        ),
        Command::PublishCandidate {
            repository,
            repo_path,
            registry_dir,
            remote,
            base,
            pull_request,
            candidate,
            evidence_bundle,
            output,
        } => contribution::publish_candidate_snapshot(
            &repository,
            &repo_path,
            &registry_dir,
            &remote,
            &base,
            pull_request,
            &candidate,
            &evidence_bundle,
            &output,
        ),
        Command::SubqProbe { output } => {
            tokio::task::spawn_blocking(move || subq::probe::execute_from_env(&output))
                .await
                .map_err(|error| CliError::Argument(format!("probe task failed: {error}")))?
                .map_err(CliError::Argument)
        }
        Command::Schedule {
            database,
            id,
            every_seconds,
            base_revision,
            registry,
            payload,
        } => operations::configure_schedule(
            &database,
            &id,
            every_seconds,
            &base_revision,
            &registry,
            &payload,
        ),
        Command::SubqResearch {
            database,
            id,
            base_revision,
            registry,
        } => operations::enqueue_task(
            &database,
            &id,
            &base_revision,
            &registry,
            subq::research_payload(),
        ),
        Command::Scheduler {
            database,
            registry,
            output_dir,
            poll_seconds,
            lease_seconds,
            workers,
        } => {
            let mut executors = TaskExecutorRegistry::default();
            executors.register(SubqResearchExecutor::new(
                registry,
                database.clone(),
                output_dir,
            ));
            operations::run_scheduler(database, poll_seconds, lease_seconds, workers, executors)
                .await
        }
        Command::ServeWebhook {
            listen,
            database,
            allowed_repositories,
            allowed_reviewers,
        } => {
            let secret = std::env::var("GITHUB_WEBHOOK_SECRET")
                .map_err(|_| CliError::Argument("GITHUB_WEBHOOK_SECRET is required".to_owned()))?;
            operations::serve_webhook(
                listen,
                database,
                secret,
                allowed_repositories,
                allowed_reviewers,
            )
            .await
        }
        Command::Research {
            registry,
            revision,
            config,
            output,
        } => research_runtime::execute(&registry, &revision, &config, &output)
            .map_err(CliError::Argument),
    }
}
