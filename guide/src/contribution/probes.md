# Reproducible probes

A probe is a description of an experiment and its recorded result, not a job
for ICR to execute. Describe the hypothesis, provider/offering/surface/wire,
operation and model; include relevant configuration, expected result, recorded
request/response, outcome, time, conditions, scope and limitations. State the
tool path: raw HTTP, named SDK and version, other client, or fixture.

Do not conflate transport, protocol and semantics. HTTP 200 without a valid
tool call does not establish tool calling. HTTP 400 without a clear cause is
inconclusive. A completed continuation does not prove semantic recovery. A
completed inference does not prove a cache hit. SDK completion with unexpected
semantics does not verify the expected capability. Fixtures do not establish
current remote behavior.

## Safe experiments

Use synthetic inputs. Obtain authorization for credentials, spend and external
effects. Avoid user data. Record resources created and clean up only resources
created by that experiment; never delete pre-existing resources. Do not repeat
an ambiguous non-idempotent operation blindly. Sanitize secrets and private
responses before contributing artifacts. ICR does not provide credentials,
send requests or perform cleanup.
