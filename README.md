# Uriel

**Multi-agent thinking, deliberation, and shared memory for Rust**

<p align="center">
  <picture>
    <img src="./assets/uriel-banner.svg" alt="Uriel - Multi-agent thinking, deliberation, and shared memory" width="100%">
  </picture>
</p>

Uriel is a Rust framework for building AI agents that can reason privately, participate in structured discussions, evaluate consensus, and retrieve durable knowledge from a shared graph-backed memory store.

It combines a typed domain model, pluggable provider interfaces, structured room orchestration, and a SurrealDB 4.x adapter in a modular workspace.

**Status:** early-stage and actively evolving. Uriel is a library workspace, not a turnkey agent platform or hosted service.

[Features](#why-uriel) · [Use cases](#use-cases) · [Architecture](#architecture) · [Roadmap](#product-direction-and-feature-roadmap) · [Quick start](#quick-start) · [Alternatives](#related-projects-and-alternatives) · [Build and test](#build-and-test)

## Why Uriel

Uriel focuses on the shared state and decision process around agent work, rather than prescribing a specific agent runtime or model:

- **Private scratchpads** keep hypotheses and drafts separate from public discussion.
- **Shared rooms** manage turns, phases, evidence, rebuttals, and decisions.
- **Epistemic links** connect supporting, contradicting, derived, and superseding ideas.
- **Long-term memory** supports typed memories, semantic search, graph expansion, and contradiction-aware recall.
- **Consensus policies** cover majority, unanimous, quorum, and moderator decisions.
- **Commit-ordered events** notify subscribers after state changes have been persisted.
- **Provider boundaries** allow local, deterministic, or remote implementations for embeddings and generation.

## Use cases

Uriel is useful when an application needs multiple agents to contribute to a durable, inspectable process—not just return independent answers.

### Collaborative code review

Have specialized reviewers record private findings, promote selected findings into a shared review room, link evidence to proposed changes, and vote on decisions. The room history and typed relations make it possible to preserve the reasoning behind an outcome.

### Research and evidence synthesis

Let researcher agents gather observations independently, then share evidence, challenge contradictions, and synthesize a conclusion. Store cited source references with memories or messages in the consuming application, and use room history to inspect how the conclusion was reached.

### Persistent team or project knowledge

Use the `MemoryStore` abstraction to retain semantic, procedural, episodic, and decision memories across agent sessions. Retrieve relevant memories with hybrid recall and graph expansion rather than relying only on a transcript replay.

### Human-in-the-loop decision workflows

Represent a proposal as a room decision, collect weighted support or opposition, and resolve it using a configured consensus policy. A host application can subscribe to events and provide the UI, authorization, notifications, and human approval steps.

### Offline-first prototypes and test fixtures

Start with `mem://` and the deterministic embedder to test the deliberation flow without API credentials or embedding model downloads. Move to local FastEmbed or a persistent/remote SurrealDB deployment as the application needs change.

These are application patterns enabled by the library, not prebuilt products. Uriel does not currently ship agent personas, a web interface, task scheduler, MCP server, or hosted control plane.

## Project status

Uriel is an in-progress Rust workspace. The core domain types and traits, orchestration engine, provider fallbacks, SurrealDB adapter, migration, recall, and end-to-end deliberation test are implemented.

The MCP server and remote provider integrations described in the architecture document are planned; they are not included in the current workspace.

## Product direction and feature roadmap

No roadmap can guarantee that one project will outcompete every alternative. Uriel's goal is to be an especially strong **Rust-first shared memory and deliberation layer**: interoperable with existing agent runtimes, durable and inspectable by default, and practical to run locally or self-host.

The strategy is to win on a focused set of dimensions rather than replicate every framework's agent runtime, integration catalog, or hosted platform.

### Competitive priorities

| Priority | Feature direction | Why it matters |
|---|---|---|
| **Shared deliberation** | Make private-to-room promotion, evidence links, dissent, votes, and decisions a coherent API | Multi-agent state should represent how a decision was reached, not just store a transcript |
| **Memory quality** | Preserve provenance, versions, contradictions, and validity; evaluate retrieval against reproducible datasets | Memory should be attributable and measurable, not just a vector lookup |
| **Runtime neutrality** | Expose stable Rust traits and a small set of integration protocols instead of owning agent execution | Teams can pair Uriel with the orchestration stack they already use |
| **Trust and operations** | Add explicit authorization boundaries, migration safety, observability, and deployment guidance | Durable shared state needs production-grade controls before it is safe to depend on |
| **Low-friction adoption** | Keep a zero-credential offline path, publish focused examples, and make the common lifecycle easy to test | A specialized data layer only helps if developers can evaluate it quickly |

### Phased roadmap

This is a proposed order of work, not a release commitment. Dates and exact scope should follow user feedback and evaluation results.

| Phase | Status | Planned capabilities | Completion evidence |
|---|---|---|---|
| **Foundation** | **Implemented baseline** | Rust workspace; typed core and async traits; private thinking and room lifecycle; consensus evaluation; SurrealDB adapter and schema guard; deterministic provider; optional FastEmbed; embedded integration tests | Workspace tests cover core scoring, schema compatibility, deliberation, recall, and room isolation |
| **MVP workflow** | **Next** | Budgeted context builder; explicit memory consolidation and supersession workflow; usable event subscription examples; MCP server with least-privilege tools/resources; runnable roundtable CLI/demo | A new developer can run an offline multi-agent lifecycle end to end; MCP clients can inspect and contribute only within configured identity/scope |
| **Measured memory** | **After MVP** | Versioned retrieval evaluation set; hybrid-recall tuning; provenance and freshness policies; explainable recall results; deduplication and conflict review; configurable consolidation policies | CI reports retrieval and context-quality metrics against a fixed baseline; changes are judged on relevance, source traceability, and token cost |
| **Production readiness** | **Parallel hardening track** | Strong identity and access-control model; tenant/room isolation tests; safe schema and embedding migrations; durable event delivery option; tracing, health checks, backup/recovery guidance, and operational limits | Security tests exercise cross-scope access; migration/recovery procedures are tested; operators can diagnose failed storage, provider, and event paths |
| **Developer ecosystem** | **Following validation** | Stable public API and crate docs; examples for existing orchestration frameworks; provider configuration and retries; optional CLI inspection and maintenance tools; compatibility and upgrade guides | Documented integrations build in CI; semver and migration policies are published; examples do not require proprietary model credentials |
| **Differentiating extensions** | **Exploratory** | Multimodal memory; additional storage/provider adapters; richer audit and human-approval workflows; optional hosted management layer | Each extension is backed by a concrete use case and comparative evaluation; core remains usable without hosted services |

### What “competitive” should mean

Track evidence rather than feature-count parity:

- **Adoption:** time from checkout to a passing offline example; number of integrations that use stable interfaces.
- **Memory quality:** retrieval relevance, source coverage, stale-memory rate, contradiction surfacing, and regression results on a versioned test set.
- **Efficiency:** context tokens used for a task, retrieval latency by deployment mode, and cost per completed workflow where applicable.
- **Reliability:** successful lifecycle completion under retries and concurrent writers; migration and backup/restore test results.
- **Trust:** authorization-boundary test coverage, auditable decision lineage, and clearly documented data handling.

These are evaluation targets, not claims that Uriel currently beats other projects on those metrics. Prioritize features that improve these measures for real users over broad but shallow framework parity.

## Architecture

```mermaid
flowchart LR
    Agent["Agent Runtime"] --> Engine

    subgraph Engine["uriel-engine"]
        Thinking["ThinkingSession"]
        Room["DiscussionRoom"]
        Consensus["Consensus evaluation"]
    end

    subgraph Core["uriel-core"]
        Types["Domain types"]
        Traits["Storage and provider traits"]
        Logic["Scoring and token budgets"]
    end

    subgraph Providers["uriel-providers"]
        Deterministic["Deterministic embedder"]
        Offline["Rule-based reasoner"]
        Heuristic["Conflict heuristic"]
        FastEmbed["Optional FastEmbed"]
    end

    subgraph Storage["uriel-surreal"]
        Store["SurrealStore"]
        Migration["Schema migration"]
        Events["Broadcast event bus"]
    end

    Engine --> Core
    Engine --> Store
    Providers -. implement .-> Traits
    Store -. implement .-> Traits
    Store --> SurrealDB[("SurrealDB 4.x")]
```

| Crate | Purpose |
|---|---|
| [`uriel-core`](./crates/uriel-core) | Domain types, entity IDs, traits, hybrid scoring, cognitive reranking, and context budgeting |
| [`uriel-engine`](./crates/uriel-engine) | Private thinking sessions, discussion rooms, room phases, voting, and consensus |
| [`uriel-providers`](./crates/uriel-providers) | Deterministic embeddings, offline reasoning, conflict heuristics, and optional local FastEmbed |
| [`uriel-surreal`](./crates/uriel-surreal) | SurrealDB 4.x storage, migrations, event transport, and hybrid recall |

See [Architecture](./docs/architecture.md) for the full data model, memory taxonomy, retrieval design, and implementation roadmap.

## Quick start

Add the crates you need as path dependencies while developing within this repository:

```toml
[dependencies]
uriel-core = { path = "crates/uriel-core" }
uriel-engine = { path = "crates/uriel-engine" }
uriel-providers = { path = "crates/uriel-providers" }
uriel-surreal = { path = "crates/uriel-surreal" }
```

For the first run, start with the in-memory database and built-in deterministic embedder. This is the lowest-friction setup for tests and local experiments; it does not persist data between processes.

## Key capabilities

### Private thinking

`ThinkingSession` records agent-scoped thoughts with:

- typed thought kinds: hypothesis, observation, critique, plan, reflection, and question;
- optional room scope and parent thoughts;
- configurable tags and confidence;
- automatic embeddings through `EmbeddingProvider`;
- a 0.8 confidence cap for uncorroborated private thoughts;
- promotion into a discussion room as a shared message.

### Deliberation rooms

`DiscussionRoom` coordinates:

- room membership and participant roles;
- gated room phases from `open` to `closed`;
- proposals, evidence, rebuttals, questions, and synthesis messages;
- typed relations such as supports, contradicts, derives from, and supersedes;
- decision proposals and weighted stance votes;
- commit-then-notify event publication.

### Consensus

`evaluate_consensus` supports:

| Strategy | Behavior |
|---|---|
| `Majority` | Resolves when support exceeds opposition and conditional weight |
| `Unanimous` | Rejects if any opposition or conditional vote exists |
| `Quorum` | Accepts when weighted approval reaches the configured confidence threshold |
| `Moderator` | Waits for and follows the moderator stance |

The policy model also carries quorum, minimum-confidence, and maximum-round settings.

### Memory and retrieval

The `MemoryStore` contract provides agents with memory upsert and supersession, hybrid recall, graph expansion, contradiction listing, and context assembly primitives.

The SurrealDB adapter includes:

- schema migration `0001_init.surql`;
- embedding model and dimension metadata guards;
- in-memory, SurrealKV, and WebSocket connection modes;
- BM25 text support, vector storage, RRF fusion, and cognitive reranking hooks;
- broadcast event subscriptions for embedded deployments;
- commit-ordered room, decision, relation, and memory events.

## Provider modes

| Provider | Availability | Purpose |
|---|---|---|
| `DeterministicEmbedder` | Always available | Blake3 feature-hashed, L2-normalized vectors for offline and test use |
| `RuleBasedReasoner` | Always available | Extractive memory candidates and offline completion fallback |
| `HeuristicDecisionProvider` | Always available | Lexical overlap and negation heuristic for conflict checks |
| `FastEmbedProvider` | `local-fastembed` feature | Local ONNX embeddings using FastEmbed |

The deterministic provider uses 1024 dimensions by default and requires no downloads or API keys.

## Workspace requirements

- Rust beta toolchain as configured in [`rust-toolchain.toml`](./rust-toolchain.toml)
- Cargo
- Docker and Docker Compose for the optional remote SurrealDB service

The workspace uses Rust edition 2024.

## Build and test

```bash
# Run the complete workspace test suite
cargo test --workspace

# Run only the end-to-end deliberation tests
cargo test -p uriel-engine --test deliberation

# Run SurrealDB embedded integration tests
cargo test -p uriel-surreal --test mem_integration

# Check formatting
cargo fmt --all -- --check

# Run Clippy
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

The workspace also supports optional package features:

```bash
# Build local FastEmbed support
cargo build -p uriel-providers --features local-fastembed

# Build SurrealKV support
cargo build -p uriel-surreal --features kv-surrealkv

# Build remote WebSocket support
cargo build -p uriel-surreal --features protocol-ws
```

## SurrealDB setup

Start the included SurrealDB development service:

```bash
docker compose -f deploy/docker-compose.yml up -d
```

The compose file exposes SurrealDB on `localhost:8000` and persists data in the `uriel-surreal-data` volume.

Default development credentials:

```text
SURREAL_USER=root
SURREAL_PASS=secret
```

Override credentials when needed:

```bash
SURREAL_USER=root SURREAL_PASS=change-me docker compose -f deploy/docker-compose.yml up -d
```

For application code, build `uriel-surreal` with `protocol-ws` and use a configuration such as:

```rust
use uriel_surreal::{AuthConfig, ConnectConfig, SurrealStore};

let cfg = ConnectConfig {
    uri: "ws://127.0.0.1:8000".into(),
    namespace: "uriel".into(),
    database: "main".into(),
    auth: Some(AuthConfig {
        username: "root".into(),
        password: "secret".into(),
    }),
    embed_model: "uriel/deterministic-hash-v1".into(),
    embed_dim: 1024,
};

let store = SurrealStore::connect(cfg).await?;
store.shutdown().await?;
```

For isolated tests and examples, `mem://` is the fastest setup:

```rust
use uriel_surreal::{ConnectConfig, SurrealStore};

let cfg = ConnectConfig::memory("uriel/deterministic-hash-v1", 1024);
let store = SurrealStore::connect(cfg).await?;
```

For an embedded persistent store, enable `kv-surrealkv` and use:

```text
surrealkv://./data/uriel.db
```

The connection path, embedding model ID, and embedding dimension are validated against the active schema metadata.
The Compose credentials are development defaults only; set strong credentials and restrict network access before using a server outside a trusted local environment.

## Deliberation example

```rust
use std::sync::Arc;

use serde_json::json;
use uriel_core::{
    EmbeddingProvider, MemoryStore, NewAgent, NewRoom, ParticipantRole,
    RoomPhase, TurnPolicy, Visibility,
};
use uriel_engine::DiscussionRoom;
use uriel_providers::DeterministicEmbedder;
use uriel_surreal::{
    BroadcastEventBus, ConnectConfig, SurrealStore,
};

let embedder = Arc::new(DeterministicEmbedder::default());
let store = Arc::new(
    SurrealStore::connect(
        ConnectConfig::memory(embedder.model_id(), embedder.dimension()),
    )
    .await?,
);
let events = Arc::new(BroadcastEventBus::default());

let alice = store
    .register_agent(NewAgent {
        id: None,
        name: "Alice".into(),
        role: "researcher".into(),
        capabilities: vec!["research".into()],
        model_meta: json!({}),
    })
    .await?;

let room_record = store
    .create_room(NewRoom {
        title: "Architecture review".into(),
        goal: "Choose a database strategy".into(),
        visibility: Visibility::Room,
        turn_policy: TurnPolicy::PhaseGated,
        consensus_policy: Default::default(),
        moderator: Some(alice.id.clone()),
        created_by: alice.id.clone(),
    })
    .await?;

let room = DiscussionRoom::new(
    room_record.id,
    store,
    embedder,
    events,
);

room.join(&alice.id, ParticipantRole::Moderator).await?;
room.advance_phase(RoomPhase::Open, RoomPhase::Divergent)
    .await?;
```

This example can be embedded in an async binary or test. A complete private-think, promote, debate, vote, and resolve lifecycle is available in [`crates/uriel-engine/tests/deliberation.rs`](./crates/uriel-engine/tests/deliberation.rs).

## Related projects and alternatives

Uriel sits between multi-agent orchestration frameworks and agent-memory systems. The projects below are useful alternatives or complements, but they have different goals; this is a scope comparison, not a performance benchmark or feature-by-feature evaluation.

| Project | Common focus | How it differs from Uriel |
|---|---|---|
| [LangGraph](https://langchain-ai.github.io/langgraph/) | Stateful, graph-structured agent workflows | A broader workflow/runtime approach. Uriel focuses on the shared deliberation, typed memory, and consensus domain; it is not a general workflow engine. |
| [Microsoft AutoGen](https://github.com/microsoft/autogen) | Building applications with conversable agents and multi-agent patterns | A broader agent-app framework. Uriel provides Rust-first persistence and structured room/decision primitives rather than a complete conversation runtime. |
| [CrewAI](https://www.crewai.com/) | Role-oriented agent teams and task orchestration | Emphasizes crews and task execution. Uriel emphasizes durable discussion state, linked evidence, and decision outcomes; an application supplies the task runner. |
| [Letta](https://www.letta.com/) | Stateful agents with persistent memory | Centers on persistent agent state and memory. Uriel centers on shared, multi-agent rooms and explicit consensus alongside memory. |
| [Mem0](https://mem0.ai/) | A memory layer for AI applications | Focuses on adding memory to applications. Uriel combines a memory-store contract with a structured deliberation model, but requires you to operate and integrate its Rust components. |

### When to choose Uriel

Uriel may be a good fit when you:

- are building in Rust and want typed, async interfaces for storage and providers;
- need discussion state shared across agents, not only per-agent memory;
- want decisions, votes, evidence links, and memory in one domain model;
- prefer to own your orchestration and choose local or self-hosted infrastructure.

Consider another framework—or use Uriel alongside one—when you need a ready-to-run agent runtime, extensive prebuilt integrations, managed hosting, a visual workflow editor, or turnkey memory APIs. Uriel can provide shared memory and deliberation primitives beneath a separate orchestration layer.

The roadmap above targets complementary integration rather than replacing these projects wholesale: Uriel should make their agents better at sharing durable evidence and decisions.

## Design principles

- typed, serializable domain records;
- trait-based storage and provider boundaries;
- private-to-room-to-long-term memory promotion;
- optimistic room phase transitions;
- commit-before-notification event semantics;
- embedding model and dimension compatibility checks;
- deterministic offline behavior for tests and degraded environments;
- concise, token-budgeted context assembly.

## Repository layout

```text
.
├── assets/
│   ├── uriel-logo.svg
│   └── uriel-banner.svg
├── crates/
│   ├── uriel-core/
│   ├── uriel-engine/
│   ├── uriel-providers/
│   └── uriel-surreal/
├── deploy/
│   └── docker-compose.yml
├── docs/
│   └── architecture.md
├── schema/
│   └── 0001_init.surql
├── Cargo.toml
└── rust-toolchain.toml
```

## Brand assets

<p align="center">
  <img src="./assets/uriel-logo.svg" alt="Uriel logo mark" width="180">
</p>

| Asset | Use |
|---|---|
| [`uriel-logo.svg`](./assets/uriel-logo.svg) | App icons, package avatars, social profiles, and compact documentation headers |
| [`uriel-banner.svg`](./assets/uriel-banner.svg) | Repository headers, presentations, and project announcements |

The SVG artwork is resolution independent and uses no external fonts or image files.

## Contributing

Contributions are welcome. Before submitting a change:

1. Keep public APIs typed and serialization-safe.
2. Add focused unit or integration coverage for changed behavior.
3. Run formatting and the relevant crate tests.
4. Use the existing trait boundaries instead of introducing provider-specific dependencies into `uriel-core`.
5. Update [`docs/architecture.md`](./docs/architecture.md) when a design or implementation boundary changes.

## License

Uriel declares dual licensing under **MIT OR Apache-2.0**, as specified in the workspace package manifest.
