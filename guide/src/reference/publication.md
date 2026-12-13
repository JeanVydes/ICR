# Candidate and canonical publication

A candidate is a deterministic result of integrating a proposal against a
declared registry revision. Its identity binds the base and resulting content.
Candidate export is local/review material and is not canonical publication.

Canonical snapshots derive from accepted Git content. A manifest records the
schema version, source revision and artifact digests. Consumers can verify the
distribution without Rust or a contributor harness. Rebuild from the same
inputs to check deterministic serialization. Never publish from an uncommitted
or dirty registry tree.
