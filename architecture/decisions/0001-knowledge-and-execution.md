# 0001: Knowledge and execution

## Decision

The Registry owns knowledge; Norte owns inference execution and general
semantics.

## Reason

A registry of contracts describes what providers do. Executing inference,
modeling messages, streaming and tool calls is Norte's responsibility. Mixing
them would make the knowledge product depend on an execution stack and force
duplicate vocabulary.

## Consequences

- `icr` depends only on the smallest Norte semantic packages.
- Execution integration, credentials and transport live outside `icr`.
- General inference concepts are contributed upstream in Norte, not redefined.

## Invariants

Published knowledge is consumable without the maintenance system, and no Norte
package depends on ICR.
