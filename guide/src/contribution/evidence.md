# Sources, evidence and observations

Keep separate the source's assertion, the captured observation, the proposed
claim and the conclusion that the evidence can support. Record a stable source
identity, revision/version, locator, retrieval time and relevant validity or
applicability. An EvidenceRef should point to the evidence relevant to the
specific claim, not merely to a general source.

For experiments, preserve provenance: protocol or SDK, SDK version, operation,
request and response artifacts after sanitization, observed time, conditions,
outcome, scope and limitations. Distinguish raw protocol verification from a
named SDK, transport success from semantic success, and fixtures from live
observations.

A URL alone may not make a changing source reproducible. Cite a specific
revision and locator when available. A digest detects byte changes; it does not
prove source authenticity, observer identity or that a claim follows from the
artifact. Reviewers assess sufficiency and authenticity.

Never commit credentials, private user data or unsanitized account-specific
responses. See [probe safety](probes.md#safe-experiments).
