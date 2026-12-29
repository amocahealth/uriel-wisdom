# Uriel

**Shared memory and deliberation for Rust AI agents**

<p align="center">
  <picture>
    <img src="./assets/uriel-banner.svg" alt="Uriel project banner with a simplified halo, flame, wings, and book symbol" width="100%">
  </picture>
</p>

Uriel is a Rust-first library for giving AI agents shared, durable, and inspectable memory. It provides private working thoughts, evidence-linked team discussions, explicit decisions, hybrid retrieval, and workflow primitives—without taking over your agent runtime.

**Project status:** early-stage and actively evolving. Uriel is a library workspace with an optional CLI—not a turnkey autonomous-agent platform or hosted service.

[Get started](#get-started) · [Capabilities](#key-capabilities) · [Architecture](#architecture) · [Integrations](#provider-modes) · [Roadmap](#roadmap) · [Contributing](#contributing)

**Documentation:** [Integration guide](./docs/integration-guide.md) · [Architecture](./docs/architecture.md) · [Deployment and security](./docs/deployment-and-security.md) · [CLI](./docs/cli.md)

## Why Uriel

Uriel focuses on the shared state and decision process around agent work:

- **Private scratchpads** keep hypotheses and drafts separate from public discussion.
- **Shared rooms** manage turns, phases, evidence, rebuttals, and decisions.
- **Epistemic links** connect supporting, contradicting, derived, and superseding ideas.
- **Long-term memory** supports typed memories, semantic search, graph expansion, and contradiction-aware recall.
- **Consensus policies** cover majority, unanimous, quorum, and moderator decisions.
- **Commit-ordered events** notify subscribers after state changes have been persisted.
- **Provider boundaries** allow local, deterministic, or remote implementations for embeddings and generation.

The host application remains in control of model selection, credentials, tool execution, identity, authorization, and scheduling.

## Get started

Uriel is currently consumed from this workspace and is not published as a crates.io package. It uses the Rust beta toolchain pinned in [`rust-toolchain.toml`](./rust-toolchain.toml). Clone the repository and run the offline SurrealDB integration test:

```bash
git clone https://github.com/amocahealth/uriel-wisdom.git
cd uriel-wisdom
cargo test -p uriel-surreal --test mem_integration
```

This uses `mem://` and `DeterministicEmbedder`; it needs no API key, model download, or external database. For crate composition, see the [integration guide](./docs/integration-guide.md).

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

The workspace includes core domain types and async traits, deliberation and graph orchestration, deterministic and optional hosted providers, hybrid memory recall, a SurrealDB adapter, and the optional CLI. The full agent runtime, MCP server, durable graph checkpoint adapter, and automatic context assembly are not included.

## Roadmap

Uriel is focused on being a reliable shared-memory and deliberation layer, not a replacement for every agent framework. Near-term priorities:

1. Ship a credential-free example combining graph execution, deliberation, and memory recall.
2. Add durable graph checkpoints, explicit interrupt/resume, and observable workflow events.
3. Improve memory continuity with budgeted context assembly, provenance-aware consolidation, and measurable retrieval evaluation.
4. Add least-privilege integrations and operational guidance without moving model execution or credentials into core.

These are priorities, not release commitments. See the [architecture guide](./docs/architecture.md) and [self-upgrade workflow](./docs/self-upgrade-workflow.md) for design details.

## Architecture

```mermaid
flowchart LR
    Agent["Agent Runtime"] --> Engine

    subgraph Engine["uriel-engine"]
        Thinking["ThinkingSession"]
        Room["DiscussionRoom"]
        WorldModel["WorldModelSession"]
        Retrieval["Multi-query retrieval"]
        Consensus["Consensus evaluation"]
    end

    subgraph Core["uriel-core"]
        Types["Domain types"]
        Traits["Storage, reasoning, and world-model traits"]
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
| [`uriel-engine`](./crates/uriel-engine) | Private thinking, bounded conversations, role-based crew task handoffs, discussion rooms, consensus, model-based planning, and multi-query retrieval |
| [`uriel-providers`](./crates/uriel-providers) | Deterministic embeddings, offline reasoning, conflict heuristics, optional local FastEmbed, and feature-gated Claude/Gemini/Vertex AI APIs |
| [`uriel-surreal`](./crates/uriel-surreal) | SurrealDB 4.x storage, migrations, event transport, and hybrid recall |
| [`uriel-cli`](./crates/uriel-cli) | `uriel reason` for bounded quick or deliberate reasoning through GitHub Copilot CLI |

See [Architecture](./docs/architecture.md) for the data model, memory taxonomy, retrieval design, and implementation roadmap. It distinguishes current behavior from proposed work and links to the maintained schema and source files.

### Additional guides

- [Integration guide](./docs/integration-guide.md) — how to compose the crates, use the implemented orchestration APIs, and choose providers.
- [Deployment and security](./docs/deployment-and-security.md) — storage modes, local SurrealDB setup, embedding compatibility, and security boundaries.
- [Self-upgrade workflow](./docs/self-upgrade-workflow.md) — a governed graph-based plan for repository changes and measured improvements.
- [Ethics and stewardship](./docs/ethics-and-stewardship.md) — safety, accountability, fairness, and environmental safeguards.
- [Planetary impact](./docs/planetary-impact.md) — responsible public-good application ideas.
- [AI agent setup](./docs/ai-agent-setup.md) — supported agent tools and workspace guidance.

## CLI

The optional CLI defaults to [GitHub Copilot CLI](https://docs.github.com/en/copilot/github-copilot-in-the-cli), which must be installed and authenticated. Other options include direct Anthropic/Gemini/Vertex AI APIs and read-only Claude Code, Gemini CLI, or Codex CLI adapters. Select one explicitly:

```bash
# One request with the default Copilot CLI
cargo run -p uriel-cli -- reason --depth quick "Summarize the main risks in this design"

# Direct Claude Messages API; requires ANTHROPIC_API_KEY and an explicit model
cargo run -p uriel-cli -- reason --provider claude-api --model "$CLAUDE_MODEL" "Review this change"

# Google Cloud Gemini API; requires GOOGLE_CLOUD_PROJECT, ADC, and a model
cargo run -p uriel-cli -- reason --provider vertex-ai --model "$VERTEX_MODEL" "Review this change"
```

By default, deliberate mode makes three sequential provider requests; `--depth quick` makes one. Direct hosted API calls transmit prompts to the selected provider. CLI backends have provider-specific authentication and may read local repository context under their documented read-only modes. Uriel's room is in-memory, but provider/CLI retention and quotas follow each service's policies. See the [CLI guide](./docs/cli.md) for authentication and data-handling details.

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

### State graphs

The `uriel-engine` graph runtime provides LangGraph-inspired workflow primitives:

- typed async nodes and JSON state;
- fixed edges and conditional routers;
- fan-out routing to multiple next nodes;
- cycle limits and cycle diagnostics;
- serializable execution checkpoints;
- in-memory checkpoint storage and resume support.

The graph runtime is intended to coordinate Uriel workflows. It does not replace storage, identity, or room authorization. Graph nodes should call the existing engine and store APIs only with a trusted application-owned agent context. See [self-upgrade-workflow.md](./docs/self-upgrade-workflow.md).

### Reasoning and world models

Reasoning and world modeling are separate, complementary provider responsibilities:

- **Reasoning** uses `LlmProvider` to interpret evidence and decide what action to consider.
- **World modeling** uses `WorldModelProvider` to simulate a proposed action against a caller-supplied state snapshot and report predicted state, possible outcomes, assumptions, and uncertainties.
- `ModelBasedPlanningGraph` composes `LlmProvider` reasoning with `WorldModelSession` simulation, evaluates forecasts, and re-plans only within a configured limit.
- A selected candidate is marked `selected_for_review` with `host_review_required`; the graph does not execute actions or grant authorization. Model acceptance is not evidence that a forecast is calibrated.

Uriel defines the integration contract but does not ship a simulator or medical model. Healthcare applications must use independently validated models and clinical oversight; these forecasts are not for diagnosis or treatment. The graph sends state to both configured reasoning and world-model providers, so do not send patient-identifiable data without appropriate authorization and data-handling controls.

### Memory and retrieval

The `MemoryStore` contract provides agents with memory upsert and supersession, hybrid recall, graph expansion, contradiction listing, and context assembly primitives.

The opt-in `MultiQueryRetriever` keeps the original question, adds bounded alternatives from a host-supplied `QueryExpander`, runs each through the existing scope-aware vector/BM25 recall, then fuses rankings with RRF. An optional `RerankProvider` (for example, a host-selected cross-encoder) can reorder a bounded candidate pool against the original query. Results retain query coverage, fusion scores, reranker scores, and provider IDs for inspection. The default `MemoryStore::recall` path is unchanged; this is not a claim of superiority over other RAG systems, and retrieval quality still needs evaluation against representative datasets.

The SurrealDB adapter includes:

- consolidated schema migration `0002_core_schema.surql`;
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
| `WorldModelProvider` | Host-supplied | Simulates bounded action requests; Uriel validates the forecast shape but does not provide a simulator |
| `QueryExpander` / `RerankProvider` | Host-supplied | Optional bounded multi-query recall and candidate reranking; no model is bundled |
| `FastEmbedProvider` | `local-fastembed` feature | Local ONNX embeddings using FastEmbed |
| `AnthropicProvider` | `hosted-apis` feature | Claude Messages API using `ANTHROPIC_API_KEY` |
| `GeminiProvider` | `hosted-apis` feature | Gemini Developer API using `GEMINI_API_KEY` |
| `VertexAiProvider` | `hosted-apis` feature | Google Cloud Gemini/Vertex AI using ADC, `GOOGLE_CLOUD_PROJECT`, and optional `GOOGLE_CLOUD_LOCATION` |

The deterministic provider uses 1024 dimensions by default and requires no downloads or API keys.

## Workspace requirements

- Rust beta toolchain as configured in [`rust-toolchain.toml`](./rust-toolchain.toml)
- Cargo
- Docker and Docker Compose for the optional remote SurrealDB service

The workspace uses Rust edition 2024.

## Build and test

```bash
# Run all workspace targets and tests
cargo test --workspace --all-targets

# Run only the end-to-end deliberation tests
cargo test -p uriel-engine --test deliberation

# Run only graph workflow tests
cargo test -p uriel-engine --test graph

# Run model-based planning workflow tests
cargo test -p uriel-engine --test planning

# Run SurrealDB embedded integration tests
cargo test -p uriel-surreal --test mem_integration

# Test hosted API provider request/response handling
cargo test -p uriel-providers --features hosted-apis

# Test CLI provider selection and command profiles
cargo test -p uriel-cli

# Check formatting
cargo fmt --all -- --check

# Run Clippy
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

The workspace also supports optional package features:

```bash
# Build local FastEmbed support
cargo build -p uriel-providers --features local-fastembed

# Build hosted model API support
cargo build -p uriel-providers --features hosted-apis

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

For application setup, enable the [`protocol-ws` feature](./crates/uriel-surreal/Cargo.toml) and follow the [`ConnectConfig` / `SurrealStore` implementation](./crates/uriel-surreal/src/store.rs). The in-memory setup used by tests is also shown in the [SurrealDB integration tests](./crates/uriel-surreal/tests/mem_integration.rs).

For an embedded persistent store, enable `kv-surrealkv` and use:

```text
surrealkv://./data/uriel.db
```

The connection path, embedding model ID, and embedding dimension are validated against the active schema metadata.
The Compose credentials are development defaults only; set strong credentials and restrict network access before using a server outside a trusted local environment.

## Deliberation example

The [end-to-end deliberation test](./crates/uriel-engine/tests/deliberation.rs) demonstrates agent registration, room creation, private thought promotion, discussion, evidence linking, voting, consensus, and event checks. The corresponding orchestration APIs are in [`thinking.rs`](./crates/uriel-engine/src/thinking.rs) and [`discussion.rs`](./crates/uriel-engine/src/discussion.rs).

## Related projects and alternatives

Uriel sits between multi-agent orchestration frameworks and agent-memory systems. The projects below are useful alternatives or complements, but they have different goals; this is a scope comparison, not a performance benchmark or feature-by-feature evaluation.

| Project | Common focus | How it differs from Uriel |
|---|---|---|
| [LangGraph](https://docs.langchain.com/oss/python/langgraph/overview) | Stateful graph orchestration, persistence, streaming, and human-in-the-loop control | Uriel has a smaller Rust state-graph runtime plus shared memory and deliberation; it does not yet offer durable graph checkpoints, streaming, or explicit human interrupts. |
| [Microsoft AutoGen](https://github.com/microsoft/autogen) | Conversable multi-agent applications; repository archived on 2026-11-20 | Historical comparison only: Microsoft directs new users to [Microsoft Agent Framework](https://github.com/microsoft/agent-framework). Uriel supports bounded, explicitly stepped agent/human room conversations, but not a full agent runtime or task scheduler. |
| [CrewAI](https://docs.crewai.com/en/concepts/agents) | Role-oriented agents, tasks, delegation, crews, and event-driven flows | Uriel models room roles and decisions; an application still owns agent loops, task scheduling, and tools. |
| [Letta](https://docs.letta.com/configuration/memory) | Stateful agents with inspectable and evolving memory | Uriel offers scoped memory and explicit provenance/contradiction links, not a complete agent harness or background memory-maintenance service. |
| [Mem0](https://docs.mem0.ai/open-source/overview) | Persistent memory APIs with configurable retrieval and self-hosted or managed deployment | Uriel offers an async Rust store contract and hybrid recall, not a turnkey REST service, multimodal API, or hosted platform. |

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
- token-budget primitives, with automated context assembly still planned.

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
│   ├── architecture.md
│   ├── deployment-and-security.md
│   └── integration-guide.md
├── schema/
│   └── 0002_core_schema.surql
├── Cargo.toml
└── rust-toolchain.toml
```

## Brand assets

<p align="center">
  <img src="./assets/uriel-logo.svg" alt="Minimal Uriel emblem with a halo, rising flame, paired wings, and open book" width="180">
</p>

| Asset | Use |
|---|---|
| [`uriel-logo.svg`](./assets/uriel-logo.svg) | Simplified Uriel emblem for app icons, package avatars, social profiles, and compact documentation headers |
| [`uriel-banner.svg`](./assets/uriel-banner.svg) | Matching Uriel wordmark banner for repository headers, presentations, and project announcements |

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
