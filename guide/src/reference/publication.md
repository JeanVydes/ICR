# Candidate and snapshot artifacts

A candidate is a deterministic result of integrating a proposal against its
declared Registry revision. Its identity binds the base and resulting content.
Candidate export is review material and is not canonical publication.

ICR generates a snapshot in memory from validated Registry content. The
`export` command writes its manifest and artifacts into a new directory;
`verify` checks a supplied snapshot directory. The manifest records the schema
version, source revision and artifact digests. Rebuilding from the same inputs
produces the same bytes.

Git remains the authority for accepted knowledge. Snapshot files do not grant
publication or merge authority. Concurrent distribution, atomic replacement,
retention, recovery and durability are responsibilities of the external system
that stores or serves the snapshot.
