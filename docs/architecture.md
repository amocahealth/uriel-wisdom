# Uriel — Multi-Agent Thinking & Shared Discussion Memory Framework

> *"Uriel" — the wisdom of God.*  
> **Status:** Architecture and product roadmap; see the [README](../README.md) for current implementation status.
> **Target Runtime:** Rust beta, Edition `2024` (see [`rust-toolchain.toml`](../rust-toolchain.toml))
> **Database:** SurrealDB `4.x` with in-memory, optional embedded-persistent, and optional WebSocket modes
> **Provider Integrations:** Offline providers, feature-gated Anthropic/Gemini/Vertex AI APIs, and selected provider CLI adapters are implemented; other provider/runtime integrations remain future work
> **External Agent Interface:** MCP is a proposed integration and is not included in the current workspace

---

## 1. Goals, Non-Goals & Design Principles

### 1.1 Goals
1. **Separate private thinking from shared discussion.** Agents think privately (scratchpad/hypothesis traces), selectively publish proposals or critiques into shared discussion rooms, and distill lasting knowledge into scoped long-term memory.
2. **Model beliefs, agreement, and conflict explicitly.** Use typed graph edges (`supports`, `contradicts`, `refines`, `depends_on`, `derived_from`, `supersedes`, `voted_on`) so agents reason over *why* something is believed and preserve dissent instead of flattening everything into a linear chat log.
3. **Use SurrealDB as the initial memory substrate.** The adapter provides typed records, graph relations, hybrid recall, schema metadata checks, and an embedded event bus; richer temporal policies and a remote `LIVE SELECT` event stream remain future work.
4. **Keep providers pluggable and offline-friendly.** The workspace includes deterministic fallbacks and optional local FastEmbed support. Hosted LLM, embedding, and decision integrations can be added behind the provider traits without coupling the core domain to a vendor.
5. **Integrate with agent runtimes rather than replace them.** Uriel is a memory and deliberation layer; MCP is one proposed external interface, not a current server or a prerequisite for using the Rust crates.
6. **Support multiple storage connection modes.** The adapter exposes configuration for:
   - `mem://` (ephemeral in-memory, fast unit/integration tests)
   - `surrealkv://path` (persistent embedded storage, when enabled)
   - `ws://host:port` (remote SurrealDB, when the WebSocket protocol feature is enabled)

### 1.2 Non-Goals (for v1)
- Shipping a web UI, desktop app, or hosted SaaS control plane.
- Replacing agent execution loops. Uriel is the **memory and deliberation layer** that agent loops integrate with directly through Rust APIs or, potentially, an external protocol adapter.
- Multi-region clustered consensus (Community Edition `LIVE SELECT` is single-node; distributed live queries are an Enterprise feature).
- Shipping a REST/GraphQL API or agent runtime as part of the current workspace.

### 1.3 Core Principles
- **Provenance over overwrite:** Never silently mutate or erase an accepted decision or disputed belief. Append a new record and connect it with `supersedes` or `contradicts`.
- **Scope-first retrieval:** Visibility (`private` / `room` / `shared`) and temporal validity are enforced *before* ranking.
- **Hybrid recall by default:** Exact identifiers/code symbols (BM25) and semantic similarity (HNSW) complement each other and are fused with graph context and cognitive scoring.
- **Strict embedding-space hygiene:** Never mix vectors from incompatible models — enforce both `embed_model` and `embed_dim` in `schema_meta`.

---

## 2. Runtime & Deployment Assumptions

- **Rust:** Edition 2024, using the beta toolchain pinned in [`rust-toolchain.toml`](../rust-toolchain.toml).
- **Database:** SurrealDB 4.x through the `surrealdb` crate.
- **Default development mode:** `mem://` via the adapter's default `kv-mem` feature.
- **Optional modes:** persistent SurrealKV and WebSocket protocol support are opt-in crate features.
- **Embeddings:** deterministic Blake3 feature hashing is available without model downloads; local FastEmbed requires the `local-fastembed` feature and model assets.

No specific CPU, GPU, memory size, or embedding throughput is assumed as a project-wide baseline. Model selection and performance should be evaluated on the target deployment hardware.

---

## 3. High-Level Architecture

```mermaid
flowchart TB
    subgraph Agents["AI Agent Runtimes"]
        EXT["External Agents"]
        INT["In-Process Rust Agents<br/>(CLI / Custom Loops)"]
    end

    subgraph MCP["Potential MCP adapter (planned)"]
        STDIO["stdio Transport<br/>(local single-host)"]
        HTTP["Streamable HTTP Transport<br/>(shared multi-agent host)"]
        TOOLS["MCP Tools + Resources + Prompts"]
    end

    subgraph Engine["uriel-engine (Orchestration Layer)"]
        TS["ThinkingSession<br/>(private scratchpad)"]
        DR["DiscussionRoom<br/>(turns, phases, voting)"]
        CS["ConversationalSession<br/>(bounded, explicit agent turns)"]
        CR["Crew<br/>(role-based task handoffs)"]
        WM["WorldModelSession<br/>(bounded action simulation)"]
        MP["ModelBasedPlanningGraph<br/>(plan / simulate / evaluate / re-plan)"]
        SG["StateGraph<br/>(routing, fan-out, checkpoints)"]
        CB["Context assembly<br/>(planned)"]
        CW["Memory consolidation<br/>(planned)"]
    end

    subgraph Core["uriel-core (Contracts & Pure Logic)"]
        DOM["Domain Types & Scopes"]
        TRAITS["Traits: MemoryStore, EventBus,<br/>EmbeddingProvider, LlmProvider,<br/>DecisionProvider, WorldModelProvider"]
        SCORE["Hybrid Reranker &<br/>Token Budgeter"]
    end

    subgraph Providers["uriel-providers"]
        LOCAL["Deterministic fallback<br/>Optional local FastEmbed"]
        HOSTED["Anthropic, Gemini,<br/>Google Cloud Vertex AI"]
    end

    subgraph Store["uriel-surreal (SurrealDB 4.x Adapter)"]
        SDB["SurrealClient<br/>(mem:// | surrealkv:// | ws://)"]
        LIVE["In-process broadcast<br/>LIVE SELECT SQL helpers"]
        MIG["Schema Migrations<br/>(.surql + schema_meta guard)"]
    end

    DB[("SurrealDB 4.x<br/>Docs + Graph + HNSW + BM25")]

    EXT -. optional adapter .-> STDIO
    EXT -. optional adapter .-> HTTP
    STDIO --> TOOLS
    HTTP --> TOOLS
    TOOLS --> TS & DR
    INT --> TS & DR
    TS -. planned .-> CB
    DR -. planned .-> CB
    DR -. planned .-> CW
    CB -. planned .-> SCORE
    CW -. planned .-> TRAITS
    TS & DR & CS & CR --> TRAITS
    TS & DR --> SCORE
    Providers -.implements.-> TRAITS
    Store -.implements.-> TRAITS
    SDB --> DB
    LIVE --> DB
    MIG --> DB
```

### Layered Memory Taxonomy

| Layer | Table(s) | Default Visibility | Purpose | Lifetime |
|---|---|---|---|---|
| **Working / Private Thought** | `thought` | `private` (owner only) | Scratchpad chains, hypotheses, self-critiques, plans before speaking | Short-to-medium; optionally promoted |
| **Episodic / Discussion** | `room`, `message`, `voted_on` | `room` (participants) | Multi-agent dialogue, structured proposals, rebuttals, rounds, votes | Permanent audit log (summarized on close) |
| **Decision / Consensus** | `decision` | `room` or `shared` | Crystallized agreements with rationale, dissent links, and consensus score | Long-lived; versioned via `supersedes` |
| **Semantic / Knowledge** | `memory` (`kind = semantic`) | `private`, `room`, or `shared` | Distilled facts, findings, preferences, beliefs with confidence & validity window | Long-lived; bi-temporal & decayable |
| **Procedural / Playbook** | `memory` (`kind = procedural`) | `private` or `shared` | Reusable strategies, checklists, critique rubrics, lessons learned | Long-lived; updated via reflection |
| **Concept Graph** | `entity`, `mentions` | Derived from linked nodes | Canonical concepts/files/tools enabling multi-hop cross-room recall | Derived; rebuilt or pruned safely |

---

## 4. SurrealDB 4.x Data Model & Schema

### 4.1 Graph Topology

```mermaid
flowchart LR
    AG["agent"] -->|participates_in| RM["room"]
    AG -->|authored| TH["thought"]
    AG -->|authored| MS["message"]
    AG -->|authored| MM["memory"]
    AG -->|voted_on| DC["decision"]
    AG -->|voted_on| MS

    MS -->|replies_to| MS
    TH -->|derived_from| TH
    MS -->|derived_from| TH
    DC -->|derived_from| MS
    MM -->|derived_from| TH
    MM -->|derived_from| MS

    TH & MS & MM -->|supports / contradicts /<br/>refines / depends_on| TH & MS & MM
    MM & DC -->|supersedes| MM & DC
    TH & MS & MM -->|mentions| EN["entity"]
```

### 4.2 SurrealDB 4.x Compatibility Notes
This schema explicitly targets **SurrealDB 4.x** syntax and behavior:
- **Full-text search:** Uses `FULLTEXT ANALYZER` (replaces pre-v3 `SEARCH ANALYZER`).
- **Vector index:** Uses `HNSW` (replaces deprecated `MTREE`). Starting in 4.0.1+, ANN queries (`<|K,EF|>`) are **refused** without an explicit HNSW/DiskANN index.
- **Relation tables:** `TYPE RELATION` tables are strictly enforced in 4.x; altering between `NORMAL` and `RELATION` is rejected if records conflict.
- **Datetime indexes:** B-tree indexes store `datetime` numerically in 4.0+ for true chronological ordering.
- **`DEFINE INDEX ... OVERWRITE`:** In 4.x, identical definitions update metadata without triggering a full index rebuild.
- **`LIVE SELECT`:** Must target a table directly (no graph traversals inside `LIVE SELECT`), fires strictly **on transaction commit** (4.0+ behavior), and requires a `FULLTEXT` index if filtering with `@@`.

### 4.3 Core Node Tables

The authoritative, versioned schema is [`schema/0002_core_schema.surql`](../schema/0002_core_schema.surql), applied by the [`uriel-surreal` migration module](../crates/uriel-surreal/src/migrate.rs). The domain records and enums are defined in [`uriel-core`](../crates/uriel-core/src/types.rs).

At a conceptual level, the model centers on agents, rooms, private thoughts, shared messages, long-term memories, and decisions. The schema also defines metadata for embedding compatibility and supporting records for graph relationships.

### 4.4 Typed Graph Relation Tables (`TYPE RELATION`)

Relation records connect agents to rooms and content, represent replies and votes, and preserve epistemic and lifecycle links such as support, contradiction, derivation, and supersession. Their authoritative definitions also live in [`schema/0002_core_schema.surql`](../schema/0002_core_schema.surql); the typed relation kinds are in [`uriel-core`](../crates/uriel-core/src/types.rs).

### 4.5 Indexes (B-Tree, Full-Text BM25 & HNSW)

The consolidated schema migration defines the embedding contract metadata, uniqueness and ordering constraints, and indexes required by the active SurrealDB schema. Consult [`schema/0002_core_schema.surql`](../schema/0002_core_schema.surql) for current definitions; migration-time embedding compatibility checks are implemented in [`migrate.rs`](../crates/uriel-surreal/src/migrate.rs).

---

## 5. Embedding & Provider Strategy

The current provider crate offers a deterministic, download-free embedder and optional local FastEmbed support. `FastEmbedProvider::mxbai_large_default()` selects `mixedbread-ai/mxbai-embed-large-v1` with 1024 dimensions; applications can also construct a provider with another FastEmbed model. See [`uriel-providers`](../crates/uriel-providers/src/lib.rs) and its [FastEmbed implementation](../crates/uriel-providers/src/local_fastembed.rs).

`LlmProvider` and `DecisionProvider` define extension points, but the workspace does not currently include a hosted LLM, embedding, or conflict-classification provider. Applications supply their own implementation and manage credentials/network access outside `uriel-core`.

`WorldModelProvider` is a separate, provider-neutral contract for simulating a
proposed action against caller-supplied JSON state. `WorldModelSession` bounds
the requested horizon and rejects malformed outcomes; it neither runs actions
nor determines which action is best. `ModelBasedPlanningGraph` composes an
`LlmProvider` with the world model to plan, simulate, evaluate, and re-plan
within a configured budget. A selected candidate is returned for host review;
the graph contains no action executor or authorization grant. A forecast can
include an optional likelihood only when the provider supplies one, alongside
assumptions and uncertainties. No world-model implementation is included. For
healthcare use, hosts must choose a clinically validated model, protect patient
data sent to both providers, and keep qualified clinical oversight; the
contract does not make outputs diagnostic or treatment advice.

The storage adapter records and verifies both embedding model ID and dimension at connection time. Mismatches fail rather than mixing incompatible vectors; the migration and compatibility behavior is in [`migrate.rs`](../crates/uriel-surreal/src/migrate.rs). There is no built-in re-embedding utility yet.

---

## 6. Access Control, Isolation & Epistemic Hygiene

### 6.1 Visibility Tiers

The domain includes an `AgentContext` with an agent ID, active room IDs, and roles. Recall and contradiction queries use this context to apply scope-aware filtering. Intended visibility semantics are:
- **`private`**: Readable/writable only when `owner == agent_id` (or `author == agent_id` for `thought`).
- **`room`**: Readable only by agents with an active `participates_in` edge to `room`.
- **`shared`**: Readable across all agents in the current SurrealDB namespace/database; write/supersede preserves original `author` and requires provenance.

`AgentContext` is caller-supplied application data, not an authenticated principal. The current workspace does not provide a complete authentication or authorization boundary; do not expose it directly to untrusted clients without adding and testing host-level authorization and database permissions.

### 6.2 Promotion Flow (Private Thought → Shared Discourse → Long-Term Memory)
```text
thought (private)
   │  promote_to_room(thought_id, room_id, message_kind)
   ▼
message (room) ──[derived_from: promotion]──► thought
   │  debate / cross-critique (supports | contradicts | refines)
   │  vote (voted_on) -> decision (accepted | rejected)
   ▼
memory (room | shared) ──[derived_from: consolidation | synthesis]──► message / decision / thought
```

### 6.3 Guardrails Against Echo Chambers & Memory Poisoning
1. **Dissent preservation:** Future consolidation should retain `contradicts` links and surface unresolved conflicts alongside relevant memories.
2. **Confidence calibration:** `ThinkingSession` caps confidence on newly recorded private thoughts; stronger corroboration-based calibration remains future work.
3. **Deduplication without flattening:** Consolidation should avoid treating repeated copies of one assertion as independent evidence.

---

## 7. Hybrid Retrieval, Scoring & Context Assembly

### 7.1 Five-Stage Recall Pipeline

```mermaid
flowchart LR
    Q["RecallRequest<br/>(query, agent, rooms, budget)"] --> F["1. Scope & Validity<br/>Filter"]
    F --> V["2a. HNSW Vector ANN<br/>(<|K,EF|>)"]
    F --> B["2b. BM25 Full-Text<br/>(@@ + search::score)"]
    V & B --> RRF["3. Rank Fusion<br/>(search::rrf, k=60)"]
    RRF --> RR["4. Cognitive Rerank<br/>(recency, importance,<br/>confidence, graph, penalty)"]
    RR --> GX["5. 1-2 Hop Graph Expansion<br/>+ Contradiction Surfacing<br/>+ Token Budgeting"]
```

### 7.2 Hybrid Recall Implementation
Base recall combines lexical and vector candidate lists, filters by scope and
validity, fuses ranks, and applies cognitive scoring. The optional
`MultiQueryRetriever` in `uriel-engine` adds bounded, host-supplied query
alternatives; each formulation goes through the same scoped hybrid recall and
the per-query rankings are fused with a second RRF pass. An optional
`RerankProvider` then reorders a bounded, fused candidate pool against the
original query. The result reports which formulations were used, provider
identifiers, per-memory query coverage, outer RRF score, and optional reranker
score. The maintained SurrealQL queries and scoring flow are implemented in
[`uriel-surreal`](../crates/uriel-surreal/src/store.rs) and
[`uriel-core`](../crates/uriel-core/src/scoring.rs); use those files as the
source of truth rather than copying query text into this design document.

Query expansion is opt-in and can increase embedding and database work up to
the configured query limit. The expander receives the original query; the
reranker receives that query and candidate content/summaries. Hosts remain
responsible for privacy controls and provider selection. No quality advantage
is claimed until evaluated on representative, labeled retrieval datasets.

### 7.3 Composite Cognitive Reranking
```text
score = w_rrf        * norm(rrf_score)
      + w_recency    * exp(-lambda_decay * age_hours)
      + w_importance * importance
      + w_confidence * confidence
      + w_graph      * min(1.0, support_degree / 5.0)
      - w_contra     * unresolved_contradiction_penalty
```
Defaults: `w_rrf = 0.40`, `w_recency = 0.15`, `w_importance = 0.15`, `w_confidence = 0.15`, `w_graph = 0.15`, `w_contra = 0.10`, `lambda_decay = 0.002` (~14-day half-life).

### 7.4 Token-Budgeted Context Assembly
The core crate currently provides `ContextBudget`, slot allocation, and a `ContextPacket` type. A higher-level `ContextBuilder` that gathers and packs all of these sources is planned, not implemented. The proposed allocation uses these slots:

| Slot | Default Share | Contents |
|---|---|---|
| **Active Room Window** | 35% | Recent messages (`seq DESC`) + room goal & phase |
| **Accepted Decisions** | 15% | Active `decision` records relevant to the room/query |
| **Long-Term Memories** | 30% | Top reranked `semantic` & `procedural` memories (+ 1-hop `supports`/`refines`) |
| **Open Conflicts & Questions** | 10% | Unresolved `contradicts` pairs + unanswered `question` messages |
| **Private Scratchpad** | 10% | Caller agent's recent `thought` trace for continuity |

These percentages match the current `ContextBudget` defaults. Automated source gathering and read-side telemetry batching remain design proposals.

---

## 8. Multi-Agent Thinking & Shared Discussion Protocol

### 8.1 Room Lifecycle State Machine

```mermaid
stateDiagram-v2
    [*] --> open
    open --> divergent : start_thinking()
    divergent --> pitch : publish thoughts / proposals
    pitch --> debate : open cross-critique
    debate --> debate : new round (round < max_rounds)
    debate --> synthesis : moderator or quorum trigger
    synthesis --> consensus : propose decision
    consensus --> debate : rejected / insufficient quorum
    consensus --> closed : decision accepted
    closed --> archived : consolidation complete
    archived --> [*]
```

### 8.2 Turn-Taking Policies

The domain model stores the selected `TurnPolicy`, but the engine does not yet enforce a full round-robin or active-speaker scheduler. The following behaviors are design targets:

- **`free_form`:** Any participant posts at any time; strictly ordered by transactional `seq`.
- **`round_robin`:** Join-order turns enforced via `active_speaker`.
- **`moderated`:** Only `moderator` advances phases or grants `active_speaker`.
- **`phase_gated` (default):** Parallel private thinking in `divergent` → proposals in `pitch` → critiques & epistemic edges in `debate` → `synthesis` → `voted_on` stances in `consensus`.

### 8.3 Events

- **Embedded:** `BroadcastEventBus` provides in-process room subscriptions. The engine publishes events after successful storage operations.
- **WebSocket:** The adapter includes `LIVE SELECT` and `KILL` statement builders, but does not yet implement a remote live-query event stream.
- **Delivery:** The embedded broadcast channel is transient and bounded; it is not a durable event log and does not provide replay after a consumer disconnects.

### 8.4 Concurrency & Idempotency
- Message sequence numbers are allocated by the storage adapter, and room phase changes validate the expected phase before transition.
- `NewMessage` includes an optional `idempotency_key`, but duplicate suppression on that key is not currently implemented by the adapter.
- Retry and conflict behavior should be covered by integration tests before relying on it in a multi-writer deployment.

---

## 9. Proposed Memory Consolidation & Lifecycle

The workspace provides `LlmProvider::extract_memories` and an offline `RuleBasedReasoner` that can select memory candidates from a transcript. It does not yet include a consolidation worker that orchestrates extraction, deduplication, conflict assessment, embedding, lineage, and archival.

A future worker could follow these stages:

1. Select a room transcript or other bounded source segment.
2. Extract candidate memories through the configured `LlmProvider`.
3. Review candidates for duplicate content, provenance, validity, and potential contradiction.
4. Embed accepted candidates and persist them through `MemoryStore`.
5. Link each memory to its source records and preserve superseded or conflicting knowledge instead of silently overwriting it.
6. Apply any expiry or archival policy explicitly and make it observable to the caller.

---

## 10. Proposed External Interface: MCP

No MCP server crate is currently included in the workspace. This section is a candidate interface sketch, not a description of available tools, resources, or transports.

### 10.1 Transports & Multi-Agent Topology
- **Stdio:** A possible local integration for a single MCP host process.
- **Streamable HTTP:** A possible shared service transport. It would require authenticated identity mapping and authorization checks; caller-supplied agent IDs alone must not be trusted.

### 10.2 Candidate Tools

| Capability | Purpose |
|---|---|---|
| Identity and rooms | Register agents, create rooms, and manage participant roles |
| Thinking and discussion | Record private thoughts, promote thoughts, post messages, and link evidence |
| Decisions | Propose decisions, record votes, and resolve outcomes |
| Memory | Store and recall memories, inspect contradictions, and request context assembly |
| Resources and prompts | Read scoped transcripts and decisions; offer structured proposal, critique, and synthesis templates |

Any implementation must derive caller identity from trusted transport authentication, enforce scope checks before each operation, and document which calls mutate persistent state.

---

## 11. Rust Workspace & Trait Design

### 11.1 Workspace and Implementations

The current workspace membership is maintained in [`Cargo.toml`](../Cargo.toml). The implemented crate APIs are in [`uriel-core`](../crates/uriel-core/src/lib.rs), [`uriel-engine`](../crates/uriel-engine/src/lib.rs), [`uriel-providers`](../crates/uriel-providers/src/lib.rs), [`uriel-surreal`](../crates/uriel-surreal/src/lib.rs), and [`uriel-cli`](../crates/uriel-cli/src/main.rs). The schema and local database service are maintained separately in [`schema/0002_core_schema.surql`](../schema/0002_core_schema.surql) and [`docker-compose.yml`](../deploy/docker-compose.yml).

The MCP server remains a proposed extension. `uriel-cli` provides bounded quick or deliberate reasoning through selected API and CLI backends. It does not own general agent execution; Antigravity remains an external runtime recipe because its managed agent API executes tools.

For practical crate composition and operational boundaries, see the [integration guide](./integration-guide.md) and [deployment and security guide](./deployment-and-security.md).

### 11.2 Core Trait Contracts

The current `MemoryStore`, `EmbeddingProvider`, `LlmProvider`, `DecisionProvider`, and `EventBus` contracts are defined in [`uriel-core/src/traits.rs`](../crates/uriel-core/src/traits.rs). The SurrealDB adapter implements the storage contract in [`uriel-surreal/src/store.rs`](../crates/uriel-surreal/src/store.rs), and built-in offline providers are in [`uriel-providers/src/fallback.rs`](../crates/uriel-providers/src/fallback.rs).

`DecisionProvider` is separate from `LlmProvider` so applications can choose a dedicated conflict-classification implementation independently of generation.

---

## 12. Deployment & Development Modes

| Mode | Connection URI | Cargo Features | When to Use |
|---|---|---|---|
| **Ephemeral Embedded** | `mem://` | `kv-mem` | Unit & integration tests, CI |
| **Persistent Embedded** | `surrealkv://./data/uriel.db` | `kv-surrealkv` | A single application process owning the embedded database |
| **Persistent Server (Docker)** | `ws://127.0.0.1:8000` | `protocol-ws` | Applications that need multiple clients or processes to connect to one SurrealDB server |

The current local development service is defined in [`deploy/docker-compose.yml`](../deploy/docker-compose.yml). Its credentials are development defaults; configure secrets and network access appropriately before exposing a deployment.

---

## 13. Testing Strategy

### Implemented coverage

- Unit tests cover core IDs, phase transitions, schema metadata, scoring, token-budget allocation, provider fallbacks, consensus, and room event filtering.
- Embedded `mem://` integration tests exercise storage, recall, scope isolation, and the thinking/discussion lifecycle. See [`uriel-surreal/tests/mem_integration.rs`](../crates/uriel-surreal/tests/mem_integration.rs) and [`uriel-engine/tests/deliberation.rs`](../crates/uriel-engine/tests/deliberation.rs).
- The full test command and optional feature builds are documented in the [README](../README.md#build-and-test).

### Future coverage

- Persistence and reopen tests with `kv-surrealkv`.
- Remote WebSocket behavior and subscription lifecycle tests; current live-query support is limited to SQL builders.
- Concurrency, retry/idempotency guarantees, and failure injection.
- Retrieval-quality benchmarks using a versioned dataset and named embedding models.
- MCP transport, authorization, and isolation tests if/when an MCP server is added.

---

## 14. Implementation Status & Product Roadmap

The original M0–M2 foundation is implemented in this workspace. The roadmap below replaces the original bootstrap checklist; it separates current capabilities from proposed work. It is an ordering proposal, not a release schedule.

### Implemented foundation

- **Workspace and domain:** Edition 2024 Cargo workspace, `uriel-core` domain types, async storage/provider traits, scoring, and token-budget primitives.
- **Storage and retrieval:** `uriel-surreal` supports in-memory storage by default, optional SurrealKV and WebSocket features, schema migration, embedding-space compatibility checks, hybrid recall, graph expansion, and contradiction listing.
- **Provider baseline:** deterministic offline embedding, rule-based reasoning, heuristic conflict checks, and optional local FastEmbed.
- **Orchestration:** private `ThinkingSession`, `DiscussionRoom`, phase transitions, relations, decision voting, consensus evaluation, and event bus abstractions.
- **State graphs:** typed async nodes, fixed and conditional routing, fan-out nodes, step limits, serializable checkpoints, and resume support.
- **Verification:** unit and embedded integration tests, including end-to-end deliberation, recall, and isolation cases.

### Proposed phases

1. **MVP workflow**
   - Add a context builder that combines room state, recent messages, decisions, recalled memories, contradictions, and private scratchpad entries within a caller-supplied token budget.
   - Add an explicit consolidation workflow for extracting, reviewing, deduplicating, and superseding long-term memories.
   - Add graph adapters for ordinary room lifecycle stages and require checkpointing at inspect, propose, critique, synthesize, implement, and verify boundaries.
   - Complete the MCP server and provide a credential-free offline roundtable example. The current CLI uses the authenticated Copilot CLI and is not an offline model runtime.
   - Document agent identity and ensure every exposed operation is scoped and testable.

2. **Memory quality and evaluation**
   - Create a versioned retrieval dataset and report recall relevance, provenance coverage, freshness, contradiction discovery, and token use.
   - Improve hybrid retrieval and provide explainable results that show why an item was returned.
   - Test consolidation for duplicate memories, conflicting evidence, expiry, and supersession.
   - Keep benchmarks reproducible across model IDs, embedding dimensions, and store configurations.

3. **Production readiness**
   - Define authentication, authorization, tenant isolation, and room-level access policies before recommending remote multi-user deployment.
   - Add migration and re-embedding utilities with dry-run/rollback guidance.
   - Add tracing, health/diagnostic hooks, operational limits, and backup/restore documentation.
   - Offer durable event delivery where applications require recovery across process restarts; the embedded broadcast bus remains a lightweight in-process option.

4. **Developer ecosystem**
   - Stabilize and document public crate APIs, compatibility expectations, and upgrade paths.
   - Add integration recipes for existing agent orchestration frameworks rather than requiring users to migrate runtimes.
   - Add optional provider implementations and configuration helpers while keeping credentials and network calls outside `uriel-core`.

5. **Validated extensions**
   - Evaluate multimodal memory, additional storage adapters, richer human approval workflows, and optional hosted management.
   - Add extensions only when a concrete user workflow and evaluation justify the extra maintenance and operational surface.

### Success criteria

Evaluate the project on task-level evidence rather than feature-count parity:

- time and steps required to run an offline end-to-end example;
- retrieval relevance, provenance coverage, stale-memory rate, and context-token efficiency on a versioned dataset;
- lifecycle reliability with retries and concurrent writers;
- verified tenant and room isolation, migration safety, and recovery procedures;
- working integrations built against stable APIs.

These are future evaluation targets, not claims of current superiority over other frameworks. See the project README's [feature roadmap](../README.md#product-direction-and-feature-roadmap) and [alternatives overview](../README.md#related-projects-and-alternatives) for the product positioning.

## 15. Open Design Decisions

The workspace provides extension points, but several product decisions remain open and should be made from user requirements and measurements:

1. **Default production embedding:** `DeterministicEmbedder` is suitable for offline tests, not semantic production retrieval. Select a local or remote embedding model based on language/domain quality, resource use, and deployment constraints.
2. **Remote model integrations:** direct hosted generation currently covers Anthropic Claude, Gemini Developer API, and Google Cloud Vertex AI. Other APIs, decision providers, and embedding providers require separate implementations and evaluation.
3. **Public integration surface:** validate whether MCP is the primary agent-facing interface and which operations require a CLI or another protocol.
4. **Authorization model:** define principal identity, tenant boundaries, and access policy before exposing shared stores to untrusted clients.
5. **Durable events:** determine whether consumers need replayable delivery, and choose an outbox or equivalent design based on ordering and recovery requirements.
6. **Optionality:** keep SurrealDB and built-in providers useful defaults while deciding whether user demand justifies additional storage adapters, providers, or hosted services.
