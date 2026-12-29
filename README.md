# Uriel

**Multi-agent thinking, deliberation, and shared memory for Rust**

<p align="center">
  <picture>
    <img src="./assets/uriel-banner.svg" alt="Uriel - Multi-agent thinking, deliberation, and shared memory" width="100%">
  </picture>
</p>

Uriel is a Rust framework for building AI agents that can reason privately, participate in structured discussions, evaluate consensus, and retrieve durable knowledge from a shared graph-backed memory store.

It combines a typed domain model, pluggable provider interfaces, structured room orchestration, and a SurrealDB 4.x adapter in a modular workspace.

**Status:** early-stage and actively evolving. Uriel is a library workspace with a small Copilot-backed deliberation CLI, not a turnkey agent platform or hosted service.

[Features](#why-uriel) · [Use cases](#use-cases) · [Architecture](#architecture) · [Roadmap](#product-direction-and-feature-roadmap) · [Quick start](#quick-start) · [CLI](#uriel-cli) · [Alternatives](#related-projects-and-alternatives) · [Build and test](#build-and-test)

### Community and mission

- [Contributing to Uriel](./CONTRIBUTING.md) — local setup, contribution standards, and review rules.
- [AI agent contribution skill](./.github/skills/uriel-contributor/SKILL.md) — bounded workflow for external coding agents.
- [AI agent setup guide](./docs/ai-agent-setup.md) — Claude Code, Codex CLI, current APIs, and efficient validation.
- [Ethics and stewardship](./docs/ethics-and-stewardship.md) — human safety, accountability, fairness, and planetary safeguards.
- [Open contribution economy](./docs/open-contribution-economy.md) — sustainable funding and fair participation without paywalls around the core.
- [Planetary and public-good applications](./docs/planetary-impact.md) — responsible project ideas for climate, health, education, and community resilience.
- [AI and human codebase education](./docs/education-guide.md) — mentoring patterns for safer, kinder, and more maintainable engineering.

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

Uriel is an in-progress Rust workspace. The core domain types and traits, orchestration engine, provider fallbacks, SurrealDB adapter, migration, recall, bounded world-model provider contract, and plan/simulate/evaluate/re-plan graph are implemented.

The MCP server and general-purpose agent runtime remain planned. `uriel-providers` now includes feature-gated Anthropic Claude, Gemini API, and Google Cloud Vertex AI text providers; the CLI also supports Copilot, Claude Code, Gemini CLI, and Codex CLI backends.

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

### Capability map and implementation priorities

This is a product-scope comparison, not a feature-parity claim or performance benchmark. Platform descriptions were checked against their linked official documentation on 2026-12-29. Uriel's status below reflects this repository's current APIs.

| Platform | Documented capability focus | Uriel has today | Highest-value gap for Uriel |
|---|---|---|---|
| [LangGraph](https://docs.langchain.com/oss/python/langgraph/overview) | Stateful graph orchestration, durable execution, streaming, persistence, and human-in-the-loop control | A typed node/router graph with conditional routing, fan-out, step limits, serialized checkpoints, and an in-memory checkpoint store ([graph API](./crates/uriel-engine/src/graph/)) | Durable checkpoint storage, explicit human pause/continue, and graph execution events |
| [Microsoft AutoGen](https://github.com/microsoft/autogen) | Conversable multi-agent applications and agent/human collaboration | Shared rooms, participant roles, private thinking, evidence-linked messages, and consensus decisions ([discussion API](./crates/uriel-engine/src/discussion.rs)) | Integration boundaries for external agent runners and task handoffs, not a second model/tool runtime. **AutoGen was archived on 2026-11-20; Microsoft points new users to [Microsoft Agent Framework](https://github.com/microsoft/agent-framework).** |
| [CrewAI](https://docs.crewai.com/en/concepts/agents) | Role-oriented agents, tools, tasks, delegation, crews, and event-driven flows | Room participant roles, graph workflows, shared decisions, and role/capability-routed crew task handoffs with lifecycle events | Integration recipes for host-owned tools and event-driven task execution; capability labels route work but do not grant permissions |
| [Letta](https://docs.letta.com/configuration/memory) | Stateful agents with inspectable, evolving memory and background memory maintenance | Private thoughts, episodic rooms, typed long-term memories, scoped recall, supersession, and contradiction links ([core memory API](./crates/uriel-core/src/traits.rs)) | Reviewable memory consolidation and a context builder that preserve source lineage and dissent |
| [Mem0](https://docs.mem0.ai/open-source/overview) | Persistent memory operations, configurable components, filters/reranking, and self-hosted or managed integration | Async `MemoryStore`, lexical/vector hybrid recall, opt-in bounded multi-query RRF, configurable embedding providers, and a SurrealDB adapter | Reproducible retrieval/context evaluation and measured quality; REST, multimodal, and hosted-service parity are not goals for core |

Build toward these use cases in this order:

1. **Make the existing path tangible:** ship a runnable, credential-free example that combines graph execution, shared deliberation, and memory recall. Measure checkout-to-success and keep the example in CI.
2. **Harden stateful workflows:** add a durable `CheckpointStore` adapter, explicit human interrupt/continue semantics, and observable graph step events. Test interrupted runs, restarts, and failure paths before advertising long-running workflow support.
3. **Connect existing agent runtimes:** provide least-privilege protocol/tool adapters and small integration examples for graph runtimes and team frameworks. Keep model invocation, credentials, tool execution, and scheduling in the host application.
4. **Evaluate model-based planning:** measure forecast calibration and uncertainty handling for the implemented bounded plan/simulate/evaluate/re-plan graph before making domain claims. Keep simulation and real-world execution separate.
5. **Complete memory continuity:** implement budgeted context assembly and reviewable consolidation with provenance, validity, supersession, and contradiction handling. Preserve append-and-link history rather than silently deleting disputed knowledge.
6. **Raise the operational bar:** add authorization-boundary tests, tracing, retry/limit guidance, and recovery procedures before broadening storage or provider choices.

Each milestone should be independently useful and validated by tests or a reproducible example. Do not copy a competitor feature into core unless it serves a Rust-first shared-memory or deliberation use case and has a measurable acceptance criterion.

### Phased roadmap

This is a proposed order of work, not a release commitment. Dates and exact scope should follow user feedback and evaluation results.

| Phase | Status | Planned capabilities | Completion evidence |
|---|---|---|---|
| **Foundation** | **Implemented baseline** | Rust workspace; typed core and async traits; private thinking and room lifecycle; bounded agent/human conversations; role/capability-based task handoffs and lifecycle events; consensus evaluation; state graphs; bounded world-model provider contract and plan/simulate/evaluate/re-plan graph; SurrealDB adapter and schema guard; deterministic provider; optional FastEmbed; embedded integration tests | Workspace tests cover graph execution, crew handoffs, bounded re-planning, world-model validation, core scoring, schema compatibility, deliberation, recall, and room isolation |
| **Workflow MVP** | **Next** | Runnable credential-free roundtable example; durable graph checkpoint adapter; explicit human interrupt/continue; budgeted context builder; reviewable memory consolidation | A new developer can run an offline graph, interrupt and resume it, trace a room decision to its source evidence, and verify that simulated actions are never automatically executed |
| **External integration** | **Next** | MCP server with least-privilege tools/resources; graph step/event examples; provider retries and configuration; integration recipes for external agent runtimes | Integrations use trusted caller identity and configured scope; failures are observable and retryable; examples build without proprietary model credentials |
| **Measured memory** | **After integration MVP** | Versioned retrieval evaluation set; hybrid-recall tuning; provenance and freshness policies; explainable recall results; deduplication and conflict review; configurable consolidation policies | CI reports retrieval and context-quality metrics against a fixed baseline; changes are judged on relevance, source traceability, and token cost |
| **Production readiness** | **Parallel hardening track** | Strong identity and access-control model; tenant/room isolation tests; safe schema and embedding migrations; durable event delivery option; tracing, health checks, backup/recovery guidance, and operational limits | Security tests exercise cross-scope access; migration/recovery procedures are tested; operators can diagnose failed storage, provider, and event paths |
| **Developer ecosystem** | **Following validation** | Stable public API and crate docs; examples for existing orchestration frameworks; provider configuration and retries; optional CLI inspection and maintenance tools; compatibility and upgrade guides | Documented integrations build in CI; semver and migration policies are published; examples do not require proprietary model credentials |
| **Differentiating extensions** | **Exploratory** | Multimodal memory; additional storage/provider adapters; richer audit and human-approval workflows; optional hosted management layer | Each extension is backed by a concrete use case and comparative evaluation; core remains usable without hosted services |

### Uriel self-upgrade loop

Uriel should upgrade itself as a governed engineering workflow, not by silently rewriting source code. The implementation sequence is:

1. Record the repository change request as a private or room-scoped goal.
2. Run parallel graph nodes for inspection, API impact analysis, test impact analysis, and security review.
3. Promote selected findings into a room and require evidence-backed support or contradiction edges.
4. Use a synthesize node to produce a bounded implementation plan.
5. Use one implementation node per coherent surface, checkpoint the graph after each step, and run targeted tests.
6. Route failures back to investigation or implementation nodes; stop on a cycle limit.
7. Require human approval for source edits and git operations, then record the validated decision and memories.

The room or graph must not grant a model authority to bypass tests, authorization boundaries, or the existing worktree. See [the self-upgrade workflow plan](./docs/self-upgrade-workflow.md).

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
        WorldModel["WorldModelSession"]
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

## Quick start

Explore the workspace crates from the [workspace manifest](./Cargo.toml). The complete dependency declarations and crate-specific features are in each crate's [`Cargo.toml`](./crates/uriel-core/Cargo.toml), [`Cargo.toml`](./crates/uriel-engine/Cargo.toml), [`Cargo.toml`](./crates/uriel-providers/Cargo.toml), and [`Cargo.toml`](./crates/uriel-surreal/Cargo.toml).

For the first run, use the in-memory database and deterministic embedder in the [embedded integration tests](./crates/uriel-surreal/tests/mem_integration.rs). This is the lowest-friction setup for tests and local experiments; it does not persist data between processes.

### Uriel CLI

The default CLI backend is [GitHub Copilot CLI](https://docs.github.com/en/copilot/github-copilot-in-the-cli). Other options include direct Anthropic/Gemini/Vertex AI APIs and read-only Claude Code, Gemini CLI, or Codex CLI adapters. Select one explicitly:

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
# Run the complete workspace test suite
cargo test --workspace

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
│   ├── architecture.md
│   ├── deployment-and-security.md
│   └── integration-guide.md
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
