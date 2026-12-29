# Uriel

**Multi-agent thinking, deliberation, and shared memory for Rust**

Uriel is a Rust framework for building AI agents that can reason privately, participate in structured discussions, evaluate consensus, and retrieve durable knowledge from a shared graph-backed memory store.

It combines a typed domain model, pluggable provider interfaces, structured room orchestration, and a SurrealDB 4.x adapter in a modular workspace.

## Why Uriel

Agent frameworks often optimize a single model's response. Uriel separates the pieces needed for a multi-agent deliberation system:

- **Private scratchpads** keep hypotheses and drafts separate from public discussion.
- **Shared rooms** manage turns, phases, evidence, rebuttals, and decisions.
- **Epistemic links** connect supporting, contradicting, derived, and superseding ideas.
- **Long-term memory** supports typed memories, semantic search, graph expansion, and contradiction-aware recall.
- **Consensus policies** cover majority, unanimous, quorum, and moderator decisions.
- **Commit-ordered events** notify subscribers after state changes have been persisted.
- **Provider boundaries** allow local, deterministic, or remote implementations for embeddings and generation.

## Project status

Uriel is an in-progress Rust workspace. The core domain types and traits, orchestration engine, provider fallbacks, SurrealDB adapter, migration, recall, and end-to-end deliberation test are implemented.

The architecture document also describes longer-term interfaces, including MCP servers and remote provider integrations. Those items are not yet implemented unless they exist in the workspace shown here.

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

Each policy also defines a quorum and maximum round count.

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

## Contributing

Contributions are welcome. Before submitting a change:

1. Keep public APIs typed and serialization-safe.
2. Add focused unit or integration coverage for changed behavior.
3. Run formatting and the relevant crate tests.
4. Use the existing trait boundaries instead of introducing provider-specific dependencies into `uriel-core`.
5. Update [`docs/architecture.md`](./docs/architecture.md) when a design or implementation boundary changes.

## License

Uriel declares dual licensing under **MIT OR Apache-2.0**, as specified in the workspace package manifest.
