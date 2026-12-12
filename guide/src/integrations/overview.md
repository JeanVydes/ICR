# Integrating ICR with external tools

An external harness can use ICR through the Rust library, CLI or public JSON
Schemas. It loads a registry revision, inspects entities and evidence, creates
JSON documents, invokes deterministic validation/integration, inspects the
candidate and semantic diff, and prepares a Git contribution. It can execute
research using its own tools, subject to its own safety and authorization
controls.

Keep the adapter thin. Do not implement a second merge engine, grant a harness
special domain authority, or add agent/model/session concepts to ICR's
contribution documents. A future MCP or plugin should map to the same library
functions and formats; it should not become a required runtime.

For reproducible automation, pin the input Git revision, use explicit file
paths, capture structured output and exit status, and fail closed on validation
errors. Revalidate if any input changes. Keep research artifacts outside the
canonical registry until a reviewed proposal is integrated.
