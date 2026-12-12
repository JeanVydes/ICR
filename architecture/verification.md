# Verification records

Verification records describe the basis and scope of a claim. They do not
execute probes. A recorded experiment may be checked deterministically against
its declared specification and artifacts, but such checking establishes
consistency of the record, not the authenticity of the observer or freshness of
remote behavior.

Keep documentation-derived, raw protocol, SDK-specific, transport,
semantic, fixture and third-party observations distinguishable. An HTTP 2xx
proves transport success only. A fixture proves only what its captured bytes
show. A specific SDK claim names the SDK and version. Every result carries
conditions, applicability, observed time and limitations where the schema
provides them.

Reviewers decide whether a source is authentic and sufficient for the proposed
claim. ICR's deterministic validator checks structure, types, references and
domain rules; it cannot certify experimental truth.
