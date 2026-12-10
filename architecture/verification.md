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

Existing identifiers do not imply implemented probes. The first discriminating
end-to-end probe comes before a generalized executor.
