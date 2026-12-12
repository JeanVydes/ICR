# Getting started

Install the Rust toolchain required by the workspace, clone the repository and
read `AGENTS.md`. The registry can be validated and queried locally:

```sh
cargo run --locked -p icr-cli -- validate registry
cargo run --locked -p icr-cli -- inspect --offering <offering-id>
cargo run --locked -p icr-cli -- resolve --offering <offering-id> \
  --surface <surface-id> --operation generation --as-of 2026-01-01T00:00:00Z
```

For a knowledge contribution, use the exact current Git commit as the base,
inspect the relevant records and schemas, prepare evidence and a proposal, and
integrate it against that base. Inspect the candidate and semantic diff before
explicitly materializing any change. Revalidate if the base or proposal
changes. Documentation-only contributions do not need provider credentials or
live access. See [proposal instructions](contribution/proposals.md).
