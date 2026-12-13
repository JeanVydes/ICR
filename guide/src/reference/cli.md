# CLI reference

The CLI is a thin front end to the `icr` library. Run `icr --help` and the
relevant subcommand's `--help` for the compiled interface. Input files and
registry paths are explicit; validation and resolution are read-only.

The current basic commands are:

```sh
icr validate [registry-path]
icr inspect --offering <id> [--registry <path>]
icr resolve --offering <id> --surface <id> [--operation <name>] \
  [--as-of <RFC3339>] [--registry <path>]
icr integrate --registry <path> --revision <git-revision> \
  [--output <candidate.json>] <proposal.json>
icr proposal-validate --registry <path> --revision <git-revision> <proposal.json>
icr candidate-verify <candidate.json> --registry <base-registry>
icr candidate-diff <candidate.json> --registry <base-registry>
icr candidate-materialize <candidate.json> --registry <base-registry> \
  --output <new-registry-directory>
icr diff <before> <after> --from <revision> --to <revision>
icr schema [output-directory]
icr export --registry <path> --output <new-directory> [--source-revision <revision>]
icr verify [snapshot-directory]
icr review <review.json> --candidate <base-revision>@<digest> \
  --candidate-file <candidate.json> --registry <base-registry>
```

Integration writes a private candidate JSON export containing the proposal and
candidate identity. Verification replays the proposal against the supplied base
Registry, so the export does not duplicate the full dataset. The CLI requires
the checked-out revision and the complete Registry file set and contents on
disk to match the declared Git base. Candidate diff is recomputed from that
base. Candidate materialization writes a new Registry directory and refuses to
replace an existing destination. `review` verifies the candidate export and
binds the report to that exact candidate identity. Candidate inputs and exports
are limited to 4 MiB; oversized exports are rejected before they are written.
Snapshot export writes ordinary files; it does not coordinate writers, readers,
retention or crash durability. These operations create no canonical authority.
No command starts an
investigator, sends provider requests, schedules work, serves a webhook or
administers a pull request.

`proposal-validate` applies the same deterministic integration checks in memory
and does not write an output file. Use `integrate` when you want the derived
candidate artifact for diff, review and materialization.

Commands return a nonzero exit status on invalid input or failed validation.
Use JSON output where the command supports it; never infer acceptance from
human-readable progress text. Update this page with any CLI contract change.
