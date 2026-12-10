# Evidence

Sources, captured revisions and the classes of evidence they provide.

## Source versus revision

A `Source` is a publisher and a location. A `SourceRevision` is one immutable
capture of it: retrieval time, SHA-256 digest of the artifact, effective URL, and
the upstream commit for a repository source. The upstream revision is never
inferred from the retrieval timestamp.

Implemented in `crates/icr/src/evidence/source.rs`.

## Evidence classes

| Evidence category           | Meaning                                          |
| --------------------------- | ------------------------------------------------ |
| Official documentation      | Provider describes a behavior                    |
| Official schema             | Provider specifies structure                     |
| Official announcement       | Provider announces an intended or actual change  |
| Discovery response          | Provider reports available resources             |
| Third-party source          | Independent or aggregated information            |
| Experimental observation    | Recorded result of a probe                       |
| SDK integration observation | Result involving a particular SDK implementation |

The class follows from the actual source and retrieval mechanism, never from
what the researching model asserts. A discovery response is evidence of what the
provider reports; it is not automatically authoritative Registry knowledge.

A research lead (a tweet, an issue, a user report) motivates an investigation but
is not evidence until the agent locates applicable corroborating sources.

## Precedence is property-specific

| Property                    | Preferred evidence                                 |
| --------------------------- | -------------------------------------------------- |
| Protocol structure          | Official schema and direct observation             |
| Authentication requirements | Official API reference                             |
| Current model availability  | Applicable discovery response and official catalog |
| Pricing                     | Official applicable pricing information            |
| Streaming behavior          | Controlled raw protocol observation                |
| Reasoning continuity        | Discriminating continuation probe                  |
| Supported parameters        | Documentation plus applicable verification         |
| Deprecation                 | Official announcement and effective date           |
| Underlying model identity   | Explicit publisher or service attribution          |

There is no universal "newer wins" or "probe beats documentation" rule.

## Freshness

Freshness is a projection at an explicit evaluation time, not a stored
`stale: bool` that forces dataset rewrites as time passes. Freshness is distinct
from validity: an old observation remains valid evidence of what happened then.
