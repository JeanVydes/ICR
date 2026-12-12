/// Every operation the CLI can fail with.
#[derive(Debug, thiserror::Error)]
pub(crate) enum CliError {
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
    /// Persistent operational storage failed.
    #[error(transparent)]
    Store(#[from] icr::maintenance::StoreError),
    /// Persistent scheduler failed.
    #[error(transparent)]
    Scheduler(#[from] icr::maintenance::scheduler::SchedulerError),
}
