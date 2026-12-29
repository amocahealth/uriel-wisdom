# Uriel Self-Upgrade Workflow

This document describes how Uriel can improve Uriel. It is an application
workflow, not an autonomous code-editing authority. The host application
remains responsible for trusted identity, source-control permissions, human
approval, test execution, and release decisions.

## Goal

Produce a bounded, reviewable change that:

- addresses a recorded repository requirement;
- preserves existing behavior;
- passes targeted and workspace tests;
- records its evidence and dissent in Uriel state;
- does not expose private state or credentials outside approved scope.

## Graph topology

```mermaid
flowchart LR
    Request["Record upgrade request"] --> Inspect["Inspect repository"]
    Request --> Recall["Retrieve relevant memories"]
    Inspect --> Analyze["Analyze API and test impact"]
    Recall --> Analyze
    Analyze --> FanOut["Fan out specialist review"]
    FanOut --> Debate["Propose and critique"]
    Debate --> Synthesize["Synthesize plan"]
    Synthesize --> Implement["Implement scoped change"]
    Implement --> Verify["Run targeted verification"]
    Verify -->|"pass"| Review["Human approval"]
    Verify -->|"failure"| Diagnose["Diagnose failure"]
    Diagnose -->|"bounded retry"| Implement
    Diagnose -->|"blocked"| Checkpoint["Interrupt and checkpoint"]
    Review -->|"approved"| Consolidate["Consolidate memory"]
    Review -->|"rejected"| Checkpoint
    Consolidate --> End["Closed"]
```

## Node responsibilities

| Node | Input | Output | Required evidence |
|---|---|---|---|
| Record request | Goal, scope, constraints | Initial graph state | User or issue source |
| Inspect repository | Repository state | Relevant files, symbols, and risks | File or symbol references |
| Recall | Agent context and task query | Ranked Uriel memories | Provenance and freshness |
| Analyze impact | Inspection and recall results | API, test, migration, and security surface | Explicit affected files |
| Specialist review | Analysis state | Separate implementation and risk findings | Evidence or contradiction links |
| Debate | Findings | Support, contradiction, and dissent | Room participant and rationale |
| Synthesize | Debate state | Ordered implementation plan | Consensus or unresolved dissent |
| Implement | Plan and approved scope | Source diff | Bounded coherent edit set |
| Verify | Source diff | Test/lint results | Exact command and outcome |
| Diagnose | Failure result | Retry, checkpoint, or blocked decision | Root-cause evidence |
| Human approval | Diff and verification | Approved or rejected | Explicit approver identity |
| Consolidate | Approved result | Durable memories and supersession links | Source decision and test IDs |

## Routing and limits

- Fixed edges encode normal stage progression.
- Conditional routers select diagnose, retry, checkpoint, or review outcomes.
- The graph uses a configurable maximum step count.
- Every resume continues from the latest checkpoint only after the host revalidates permissions and repository state.
- Cycle nodes require a retry budget and must return an interrupted status when exhausted.
- Failed or blocked graphs remain resumable; they must not silently become completed.

## State and privacy

Graph state should contain only serializable workflow data: run identifiers,
scope, relevant node outputs, and checkpoint metadata. Credentials, private
agent transcripts, signing keys, and environment secrets belong in trusted
host dependencies or approved stores, not in JSON graph state.

Room and memory operations must be scoped to registered agents and visible
rooms. Graph routing must not grant the model authority to bypass access
checks or repository controls.

## Safety gates

The host must require explicit gates for:

- source edits outside the approved scope;
- git operations that change branch, commit, or remote state;
- dependency manifest changes;
- database migrations or destructive commands;
- credential, permission, or deployment configuration changes;
- external network actions not requested or approved.

Targeted tests are the default. A workspace test run is required before
declaring an upgrade complete.

## Incremental delivery plan

### Milestone 1: Graph workflow

- Persistent `CheckpointStore` implementation for SurrealDB.
- Run, step, and checkpoint identifiers available through a structured API.
- Explicit interrupt reasons and resume validation.
- Graph event publication after each committed checkpoint.

Evidence:

- A graph can stop, reopen, and resume the same run.
- Interrupted runs cannot be mistaken for successful runs.
- A cycle exceeding the limit is recorded and recoverable.

### Milestone 2: Governed room workflow

- Room lifecycle nodes for inspect, propose, critique, synthesize, decide, implement, and verify.
- Token-budgeted context assembly for node prompts.
- Typed evidence and dissent links around each recommendation.
- Human approval before mutating operations.

Evidence:

- End-to-end offline workflow reaches a resolved decision.
- Test failures return to an investigation node.
- Approval and permission checks block unauthorized mutations.

### Milestone 3: MCP and external orchestration

- Least-privilege MCP resources and mutation tools.
- Identity derived by the transport, never by caller-supplied agent IDs alone.
- Per-room and per-agent authorization checks.
- CLI support for invoking, interrupting, and resuming workflows.

Evidence:

- MCP integration tests cover cross-room isolation.
- Mutations produce scoped audit events.
- An offline roundtable runs without hosted credentials.

### Milestone 4: Measured self-improvement

- Versioned upgrade scenarios and expected patch scope.
- Metrics for time-to-test, test pass rate, retrieval provenance, and reverted changes.
- Memory consolidation only after verified and approved outcomes.
- Regression benchmarks for graph routing and context quality.

Evidence:

- CI reports success and failure rates for named scenarios.
- Approved changes improve or preserve the baseline.
- Repeated runs reduce uncertainty rather than silently changing decisions.
