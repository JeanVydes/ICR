# Verification

How the Registry records what was actually observed.

## Probes

A probe answers a defined contract question and is trusted Rust code or a
bounded declarative fixture. A research agent cannot supply arbitrary code as a
probe.

```
pub struct ProbeDefinition {
    id: ProbeId,
    revision: ProbeRevision,
    target: ProbeTarget,
    assertions: Vec<AssertionDefinition>,
    budget: ProbeBudget,
}
```

## Outcomes

```
pub enum ProbeOutcome {
    Passed(PassedProbe),
    Failed(FailedProbe),
    Inconclusive(InconclusiveProbe),
    Skipped(SkippedProbe),
}
```

| Observation                    | Interpretation                                                   |
| ------------------------------ | ---------------------------------------------------------------- |
| Invalid credentials            | Inconclusive                                                     |
| Rate limited                   | Inconclusive                                                     |
| Transport interrupted          | Inconclusive                                                     |
| Parameter explicitly rejected  | Potential negative evidence for that parameter under that scope  |
| Valid expected structure       | Positive evidence for the tested assertion                       |
| Model did not select two tools | Usually insufficient to prove lack of parallel calls             |
| Probe not authorized           | Skipped                                                          |
| Unknown probe cost             | Skipped unless separately authorized                             |

A failure is not automatically "unsupported".

## Raw protocol verification

Use the existing Norte HTTP transport (`HttpTransport`, `HttpRequest`,
`HttpResponse`). Construct the native request directly for the behavior under
test; do not pass it through the adapter being evaluated. Record the raw
response boundary before native decoding changes it. Do not create another HTTP
client to call a test "independent".

## Implemented contract

The probe vocabulary lives in `crates/icr/src/probe.rs` and its executor in
`probe/execute.rs`. A specification is `ProbeSpec`: identity, version, class,
target operation and surface, the wire request, the named expectations, and its
request, byte and time bounds. `ProbeClass` separates a `RawProtocol`
observation from an `SdkIntegration` one; they are different evidentiary claims
and are never interchanged.

The executor is `execute(&ProbeSpec, &RecordedResponse)`. It evaluates every
declared expectation and returns a `ProbeReport` carrying one `ProbeOutcome` and
one `AssertionRecord`-shaped outcome per assertion. A recorded response may come
from a local fixture or a loopback transport, so the architecture is exercised
without paid credentials.

`ProbeOutcome` is the closed vocabulary the earlier design named, with the
distinctions that matter preserved:

| Outcome | Meaning | Positive evidence |
| --- | --- | --- |
| `Verified` | every assertion held | yes |
| `Contradicted` | an assertion was evaluated and did not hold | no (negative evidence) |
| `Inconclusive` | nothing was established either way | no |
| `UnsupportedProbe` | the provider explicitly does not implement the route | no |
| `InvalidRequest` | the request itself was rejected as malformed | no |
| `AuthenticationFailure` / `PermissionFailure` | the credentials, not the feature, failed | no |
| `RateLimited`, `Timeout`, `NetworkFailure`, `ProviderUnavailable` | the provider was not reached as intended | no |
| `BudgetExhausted` | the authorized budget was spent | no |
| `UnexpectedProtocolBehavior` | an answer outside the specification | no |

Only `Verified` is positive evidence, and only `UnsupportedProbe` says a
capability is unsupported. `tests/probe_execution.rs` pins that a 429, a 401, a
503, a 408 and an absent value are none of them a missing capability, and that
an absent JSON value is `Inconclusive` rather than `Contradicted`.

## Observations

An `Observation` is created by the verification executor, never accepted from a
model. It records the probe implementation revision, the applicable provider,
model identifier and surface, the relevant request configuration, the evaluated
assertions, the result and limitations, sanitized artifact references, and the
environment or account scope when relevant. It never contains provider secrets
or private account details, and a successful operation is not verification of
every capability involved.

## Initial suite

Implemented incrementally, each when it exercises a genuinely different
mechanism:

| Probe                      | Assertion                                           |
| -------------------------- | --------------------------------------------------- |
| `generation/basic`         | Valid response structure for a controlled request   |
| `generation/stream`        | Valid event structure and termination               |
| `tools/call`               | Tool-call identity and argument representation       |
| `tools/continuation`       | Valid continuation using corresponding tool results |
| `structured-output/schema` | Requested structured-output constraint              |
| `reasoning/continuation`   | Required reasoning-continuity material              |
| `usage/reporting`          | Presence and applicable meaning of usage fields     |
| `errors/invalid-request`   | Controlled error classification                     |

## Live execution

Ordinary CI never requires paid inference credentials: fixtures and loopback
transports exercise the same evaluation path. A live-provider probe is an
explicitly authorized, budgeted act, and the host, not the model, decides
whether credentials may be spent.

Existing identifiers do not imply implemented probes. The specification above
is implemented; the initial suite below is incremental work, each entry added
only when it exercises a genuinely different mechanism.
