# Rust library

Rust consumers should call the public `icr` domain API for loading and
validating registries, resolving contracts, inspecting evidence, integrating
proposals, generating semantic diffs, materializing candidates with
`Registry::materialized_files()` and exporting or verifying snapshots. The
method returns deterministic relative paths and JSON bytes in the canonical
dataset layout; callers choose how to write them. The CLI delegates to this
same API.

Use the public types and constructors rather than constructing raw JSON values
for known domain semantics. Handle typed errors and preserve explicit unknown,
disputed and inapplicable states. The exact public signatures are documented by
crate rustdoc; this guide does not define a parallel API. Consumer applications
do not need Norte Code, an agent runtime or a server.
