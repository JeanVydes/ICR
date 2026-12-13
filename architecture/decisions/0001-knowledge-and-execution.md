# 0001: Knowledge and execution

## Decision

The Registry owns provider knowledge; Norte owns inference execution and general
semantics.

## Reason

The Registry describes provider behavior. Executing inference, modeling messages,
streaming and tool calls belong to Norte. Keeping these responsibilities separate
lets consumers use the knowledge engine without depending on an execution stack
or copying shared vocabulary.

## Consequences

- `icr` consumes Norte's public facade for shared inference types and the
  `norte-types` package only for shared vocabulary not exposed by that facade.
- Execution adapters, credentials and transport live outside ICR.
- General inference concepts are contributed upstream in Norte, not redefined.

## Invariants

Published knowledge is consumable without operational services, and no Norte
package depends on ICR.
