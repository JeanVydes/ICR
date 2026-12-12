# Maintenance

The specialized, bounded research and verification system.

## Boundary

`icr-maintenance` owns source retrieval, research execution, probe execution,
operational state, triggers, scheduling and publication coordination. It uses
Norte for inference and consumes `icr` for validation, resolution and
integration. It never reimplements them.

It is independent of Norte Code: a specialized harness, not a general-purpose
agent runtime.

## Task model

```
pub struct ResearchTaskSpec {
    objective: ResearchObjective,
    scope: ResearchScope,
    instructions: Option<ResearchInstructions>,
    leads: Vec<ResearchLead>,
}
```

`ResearchObjective` is `Discover`, `Investigate`, `Verify` or `Review`. The agent
role is not the objective: agents are configured strategies capable of
compatible objectives, and one runner executes them all.

Operator instructions are bounded validated text that supplements an agent's
strategy. They never replace mandatory policy, expand authorized destinations,
expenditure, tools or publication effects, and are never concatenated into the
system policy as though external material could issue instructions.

A `ResearchLead` (URL, existing source or observation, or a reported behavior)
motivates an investigation; it is not evidence. Targets may be existing entities
or prospective discoveries, so a provider-wide investigation can bootstrap an
empty Registry.

## Agent and model are separate

```
pub struct AgentSpec {
    id: AgentId,
    instructions: InstructionRef,
    tools: Vec<...>,
    budget: ExecutionBudget,
}
```

An agent is a reusable strategy; a model is an execution dependency selected per
run through a named model profile. Selection order: explicit run override,
agent default, deployment default, then a typed admission error. A selected but
unavailable model is never silently replaced. Each admitted run freezes its
effective configuration (agent revision, profile, actual model reference,
provider, wire, parameters, tools, budget, base revision, policy revision, Norte
revision) without credential values.

The harness does not need complete Registry knowledge to configure its own inference. A profile is either explicit Norte-compatible connection configuration or Registry-backed (an offering and surface from a published revision); both resolve to the same Norte model.

## Bounded runner

The runner is a small composition over Norte's `Model`, `ModelRequest`,
`ModelStream`, `StreamAccumulator`, `Message`, `ToolRegistry`, `Cancellation`
and `Usage`. It owns no durable conversation graph:

```
establish deadline and budgets
while budget allows a request:
    check cancellation
    build the Norte request from context and effective tools
    execute through Norte; accumulate with Norte
    record reported usage; preserve required continuity
    if tool calls: validate, reserve effect budgets, execute, append results, continue
    if a final result: parse, validate and return it
    else return InvalidModelOutcome
return BudgetExhausted
```

No unbounded loop, unmanaged background tasks, custom tool-call codec, custom
stream accumulator, parallel `Message` type, provider branch inside the neutral
runner, silent truncation of required history, or implicit retry of
non-idempotent effects.

## Budgets

`ExecutionBudget` bounds requests, tool calls, elapsed time, context bytes,
response bytes and cost. A cost policy is one of no paid operations, explicit
spending authorization, or a provider-side hard budget. The representation makes
unauthorized paid execution impossible, and missing token usage never yields a
guaranteed monetary ceiling. A comprehensive investigation's child tasks consume
reservations from the parent budget; they do not each receive a copy of it.

## Decomposition

A provider-wide investigation may exceed one context or budget. A `ResearchPlan`
of `PlannedTask`s is validated by the host before admission; the planner cannot
grant itself resources or permissions. `icr run plan` inspects the plan without
executing its tasks. There is no subagent runtime, recursive spawning,
agent-to-agent conversation, workflow language or persistent conversation graph.

## Tools

Narrow tools only: `search_sources`, `fetch_source`, `inspect_registry`,
`inspect_evidence`, `compare_source`, `run_probe` and `submit_proposal`. Tools use
the same domain and maintenance operations as CLI callers. The model never gets
`approve_pr`, `merge_pr`, `modify_policy`, `set_verification_passed`,
`grant_budget` or `change_credentials`, unrestricted shell, Git mutation,
arbitrary network access or private filesystem access. `submit_observation` does
not accept an agent assertion as a successful experimental result; observations
are produced by the executor.

## Triggers, admission and durable work

All origins (`Scheduled`, `SourceChanged`, `Webhook`, `Manual`, `Retry`) enter one
admission mechanism. Admission verifies trigger identity, scope, a semantic
deduplication key, policy revision, base Registry revision, required
capabilities, budget authorization and existing pending work. A webhook is a
signal to investigate, not knowledge.

Operational persistence (SQLite when the durable worker exists, never in `icr`)
holds tasks, runs, attempts, leases, source checkpoints, budget reservations,
proposal references and publication attempts. It is never authoritative for
published knowledge.

`RunState` keeps terminal outcomes structurally distinct: `Queued`,
`Running`, `Waiting`, `Completed`, `Failed`, `Cancelled`. A lease has fencing
preconditions so a stale worker cannot finalize a newer attempt, and an
ambiguous external outcome is never automatically replayed.

## Implemented contract

The operational model lives in `crates/icr/src/maintenance.rs`; the bounded
research run lives in `research.rs`. CLI task dispatch uses a provider-neutral
executor registry. Provider adapters supply preflight and execution callbacks,
while workers receive only an opaque prepared context and never persist it.

`TaskStore` holds one `TaskRecord` per task, whose `TaskState` is exactly one of
`Pending`, `Claimed`, `Running`, `AwaitingReview`, `ReadyForIntegration`,
`Completed`, `Failed`, `Cancelled`, `RetryScheduled`, `Blocked` or
`Indeterminate`. There is no combination of booleans that could express
"running and cancelled".

Three properties are load-bearing and are pinned by
`tests/maintenance_lifecycle.rs`:

- **Atomic claim.** `claim(id, now, expires_at)` succeeds only from a pending,
  finished or expired state and allocates a new `AttemptId`; a duplicate trigger
  is harmless because admission is keyed by task identity.
- **Fencing.** `start` and `settle` compare the attempt identity, so a worker
  whose lease expired cannot settle a newer attempt, and `start` refuses once
  the lease has ended.
- **Recovery.** `recover(now)` turns an unsettled claim or run into
  `Indeterminate` rather than retrying it: a crash mid-effect leaves external
  effects unknown until they are reconciled, and an indeterminate task is not
  silently claimable.

A research run is `ResearchRun`, which borrows an immutable `Registry` and a
host-controlled `ResearchPolicy`. It may charge steps, execute only the probes
the host authorized, and submit exactly one proposal. The budget is checked
before the work, not by the model; an unauthorized probe and an exhausted budget
are typed refusals, cancellation takes effect immediately, and the run cannot
extend its own policy. `tests/research_runner.rs` pins these.

`TaskStore` remains the in-memory transition model. `SqliteTaskStore` is its
durable adapter: it serializes updates with `BEGIN IMMEDIATE`, stores operational
state in WAL mode, and atomically couples webhook replay admission to task
admission. The API provides durable periodic schedules, bounded catch-up,
restart recovery and fenced worker execution. `scheduler::run_scheduler` is the
continuously supervised host loop used by the CLI. Live SubQ research is wired
through that durable path; other payload kinds fail safely until a trusted task
executor is configured. Expired work becomes indeterminate rather than being
replayed when provider-side effects may already have happened.

The runtime links system SQLite rather than `rusqlite`'s bundled copy to keep
the declared Rust 1.85 MSRV and use an upstream security-fixed release.
`scripts/setup-sqlite.sh` downloads SQLite 3.55.0, verifies its SHA-256, and
builds it under a generated temporary prefix; local verification and CI use
that same script. This checkout's host did not include SQLite development
files, so a prior build used `work/sqlite-patched`; that ignored directory is
not required after setup. The build script rejects system SQLite older than
3.55.0. The cargo-deny exception for RUSTSEC-2026-0459 is limited to this
non-bundled configuration; it is not permission to use a vulnerable library.

`contribution::github_server::serve_github_webhooks` is the HTTP ingress.
It authenticates bounded PR and PR-review events, checks repository/reviewer
allowlists and candidate commit bindings, and persists replay-safe review state.
The CLI can materialize and push an isolated candidate branch, open a draft PR,
and publish a candidate snapshot only after an independent approval for its
current head, base and digest. Production deployment must terminate TLS at the
ingress proxy. The GitHub REST client never merges.

The SubQ CLI campaign discovers official pages from the provider sitemap,
fetches a bounded set of same-host documentation pages without credentials, and
uses independent `reqwest` raw and Norte SDK paths. It persists synthetic
request/response bytes, source revisions, scoped observations and canonical
metadata in the candidate publication manifest. Probe reports do not authorize
accepted knowledge; independent review and Git admission remain required.

## Configuration ownership

| Configuration                   | Location                   |
| ------------------------------- | -------------------------- |
| Canonical published data        | `registry/`                |
| Research definitions and policy | `research/`                |
| Deployment configuration        | Operator-supplied, local   |

Deployment configuration holds model selection, credential references, allowed
destinations, concurrency, storage paths, webhook configuration, schedule
overrides and expenditure limits. It is typed, validated once at the boundary,
and never read from environment variables deep inside domain functions.
