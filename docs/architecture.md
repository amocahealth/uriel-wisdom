# Uriel — Multi-Agent Thinking & Shared Discussion Memory Framework

> *"Uriel" — the wisdom of God.*  
> **Status:** Design Specification (v0.2 — no implementation code yet)  
> **Target Runtime:** Rust **nightly** (`rust-toolchain.toml`: `channel = "nightly"`, Edition `2024`)  
> **Database:** SurrealDB `4.x` (`surrealdb = "4.1.5"` — embedded `mem://`, persistent embedded `surrealkv://`, and remote `ws://` server via Docker Compose)  
> **Default Remote Provider:** Google Gemini (`gemini-embedding-2`, `gemini-4-hydrogen`, optional `gemini-4-carbon`, calibrated conflict checks via `gemini-decision-1`)  
> **Primary External Agent Interface:** MCP Server (`uriel-mcp` using official Rust SDK `rmcp` v3.17, stdio + Streamable HTTP)

---

## 1. Goals, Non-Goals & Design Principles

### 1.1 Goals
1. **Separate private thinking from shared discussion.** Agents think privately (scratchpad/hypothesis traces), selectively publish proposals or critiques into shared discussion rooms, and distill lasting knowledge into scoped long-term memory.
2. **Model beliefs, agreement, and conflict explicitly.** Use typed graph edges (`supports`, `contradicts`, `refines`, `depends_on`, `derived_from`, `supersedes`, `voted_on`) so agents reason over *why* something is believed and preserve dissent instead of flattening everything into a linear chat log.
3. **Use SurrealDB as a single unified memory substrate.** Combine document storage, typed graph relations, HNSW vector search, BM25 full-text search, Reciprocal Rank Fusion (`search::rrf`), bi-temporal validity, and transactional `LIVE SELECT` notifications in one engine.
4. **Maximize local embedding quality for this machine, with Gemini as the default remote provider.** Run strong CPU-optimized local embeddings (`fastembed` v8 ONNX / `candle`) tuned for a 6C/12T AVX2 CPU with 38 GiB RAM, switch cleanly to Gemini (`GEMINI_API_KEY`) for remote reasoning/embeddings/calibrated conflict detection, and retain deterministic zero-download fallbacks for instant CI/unit tests.
5. **Expose Uriel first through MCP (`uriel-mcp`).** Let external agents (Claude, Gemini, Codex, custom loops) join shared rooms, record thoughts, debate, vote, and perform hybrid recall natively via Model Context Protocol (stdio or Streamable HTTP).
6. **Run identically across embedded and server modes.** Same core API and test suite run against:
   - `mem://` (ephemeral in-memory, fast unit/integration tests)
   - `surrealkv://path` (native Rust persistent embedded engine — note RocksDB/`kv-rocksdb` was removed in SurrealDB 4.0)
   - `ws://host:port` (Docker Compose SurrealDB v4 server for multi-process agents)

### 1.2 Non-Goals (for v1)
- Shipping a web UI, desktop app, or hosted SaaS control plane.
- Replacing agent execution loops. Uriel is the **memory, deliberation state, and shared-cognition layer** that agent loops plug into (directly in Rust or via MCP).
- Multi-region clustered consensus (Community Edition `LIVE SELECT` is single-node; distributed live queries are an Enterprise feature).
- Building a custom REST/GraphQL API before `uriel-mcp` is complete (MCP takes priority).

### 1.3 Core Principles
- **Provenance over overwrite:** Never silently mutate or erase an accepted decision or disputed belief. Append a new record and connect it with `supersedes` or `contradicts`.
- **Scope-first retrieval:** Visibility (`private` / `room` / `shared`) and temporal validity are enforced *before* ranking.
- **Hybrid recall by default:** Exact identifiers/code symbols (BM25) and semantic similarity (HNSW) complement each other and are fused with graph context and cognitive scoring.
- **Strict embedding-space hygiene:** Never mix vectors from incompatible models — enforce both `embed_model` and `embed_dim` in `schema_meta`.

---

## 2. Target Machine & Toolchain Baseline

Inspected environment for `study-rattle`:

| Component | Detected Value | Implication for Uriel |
|---|---|---|
| **CPU** | AMD Ryzen 5 7530U (Zen 3, 6 cores / 12 threads, `avx2`, `fma`, `f16c`; no AVX-512) | ONNX CPU INT8/FP32 with AVX2 performs well for dense retrieval models up to ~0.6B params; avoid GPU-only deps. |
| **GPU** | Integrated AMD Radeon (Barcelo), no discrete GPU | Default to CPU inference (`fastembed` ONNX / `candle` CPU) locally; offload heavy synthesis to Gemini. |
| **RAM** | **38 GiB total** (~34 GiB available) | Abundant memory for full-precision/quantized large embedding models **plus** resident SurrealKV HNSW graphs. |
| **Disk** | NVMe SSD (146 GiB free) | Comfortable headroom for cached Hugging Face / ONNX models and local SurrealKV databases. |
| **Rust** | `beta` (active) & `1.99.0` installed | Target **`nightly`** via `rust-toolchain.toml` (run `rustup toolchain install nightly` before M0 build). |

---

## 3. High-Level Architecture

```mermaid
flowchart TB
    subgraph Agents["AI Agent Runtimes"]
        EXT["External Agents via MCP<br/>(Claude / Gemini / Codex)"]
        INT["In-Process Rust Agents<br/>(CLI / Custom Loops)"]
    end

    subgraph MCP["uriel-mcp (Priority Server — rmcp v3.17)"]
        STDIO["stdio Transport<br/>(local single-host)"]
        HTTP["Streamable HTTP Transport<br/>(shared multi-agent host)"]
        TOOLS["MCP Tools + Resources + Prompts"]
    end

    subgraph Engine["uriel-engine (Orchestration Layer)"]
        TS["ThinkingSession<br/>(private scratchpad)"]
        DR["DiscussionRoom<br/>(turns, phases, voting)"]
        CB["ContextBuilder<br/>(budgeted prompt assembly)"]
        CW["ConsolidationWorker<br/>(distill, dedupe, decay)"]
    end

    subgraph Core["uriel-core (Contracts & Pure Logic)"]
        DOM["Domain Types & Scopes"]
        TRAITS["Traits: MemoryStore, EventBus,<br/>EmbeddingProvider, LlmProvider,<br/>DecisionProvider"]
        SCORE["Hybrid Reranker &<br/>Token Budgeter"]
    end

    subgraph Providers["uriel-providers"]
        LOCAL["Local Embeddings (Maximized)<br/>mxbai-embed-large-v1 / bge-large<br/>Qwen3-Embedding-0.6B / 4B<br/>+ Deterministic Fallback"]
        GEMINI["Gemini (Default Remote)<br/>gemini-embedding-2<br/>gemini-4-hydrogen / carbon<br/>gemini-decision-1"]
    end

    subgraph Store["uriel-surreal (SurrealDB 4.x Adapter)"]
        SDB["SurrealClient<br/>(mem:// | surrealkv:// | ws://)"]
        LIVE["EventBridge<br/>(LIVE SELECT + broadcast)"]
        MIG["Schema Migrations<br/>(.surql + schema_meta guard)"]
    end

    DB[("SurrealDB 4.x<br/>Docs + Graph + HNSW + BM25")]

    EXT --> STDIO & HTTP --> TOOLS --> TS & DR & CB & CW
    INT --> TS & DR & CB
    TS & DR & CB & CW --> TRAITS
    TS & DR & CB & CW --> SCORE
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

### 4.3 Core Node Tables (`schema/0001_init.surql`)

```surrealql
-- Analyzer for BM25 full-text recall (handles code identifiers & prose)
DEFINE ANALYZER OVERWRITE memory_analyzer
    TOKENIZERS blank, class, camel, punct
    FILTERS lowercase, snowball(english);

-- ── Agents ──────────────────────────────────────────────────────────────
DEFINE TABLE OVERWRITE agent SCHEMAFULL;
DEFINE FIELD OVERWRITE name           ON agent TYPE string;
DEFINE FIELD OVERWRITE role           ON agent TYPE string;
DEFINE FIELD OVERWRITE capabilities   ON agent TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE model_meta     ON agent TYPE object FLEXIBLE DEFAULT {};
DEFINE FIELD OVERWRITE status         ON agent TYPE string
    ASSERT $value IN ['idle', 'thinking', 'discussing', 'offline'] DEFAULT 'idle';
DEFINE FIELD OVERWRITE created_at     ON agent TYPE datetime DEFAULT time::now();

-- ── Discussion Rooms ────────────────────────────────────────────────────
DEFINE TABLE OVERWRITE room SCHEMAFULL;
DEFINE FIELD OVERWRITE title            ON room TYPE string;
DEFINE FIELD OVERWRITE goal             ON room TYPE string;
DEFINE FIELD OVERWRITE visibility       ON room TYPE string
    ASSERT $value IN ['private', 'room', 'shared'] DEFAULT 'room';
DEFINE FIELD OVERWRITE phase            ON room TYPE string
    ASSERT $value IN [
        'open', 'divergent', 'pitch', 'debate',
        'synthesis', 'consensus', 'closed', 'archived'
    ] DEFAULT 'open';
DEFINE FIELD OVERWRITE turn_policy      ON room TYPE string
    ASSERT $value IN ['free_form', 'round_robin', 'moderated', 'phase_gated']
    DEFAULT 'phase_gated';
DEFINE FIELD OVERWRITE consensus_policy ON room TYPE object FLEXIBLE DEFAULT {
    strategy: 'majority',   -- 'unanimous' | 'majority' | 'quorum' | 'moderator'
    quorum: 2,
    min_confidence: 0.65,
    max_rounds: 5
};
DEFINE FIELD OVERWRITE round            ON room TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE next_seq         ON room TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE active_speaker   ON room TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE moderator        ON room TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE created_by       ON room TYPE record<agent>;
DEFINE FIELD OVERWRITE created_at       ON room TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE updated_at       ON room TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE closed_at        ON room TYPE option<datetime>;

-- ── Private / Promoted Thoughts ─────────────────────────────────────────
DEFINE TABLE OVERWRITE thought SCHEMAFULL;
DEFINE FIELD OVERWRITE author         ON thought TYPE record<agent>;
DEFINE FIELD OVERWRITE room           ON thought TYPE option<record<room>>;
DEFINE FIELD OVERWRITE kind           ON thought TYPE string
    ASSERT $value IN [
        'hypothesis', 'observation', 'critique',
        'plan', 'reflection', 'question'
    ];
DEFINE FIELD OVERWRITE visibility     ON thought TYPE string
    ASSERT $value IN ['private', 'room', 'shared'] DEFAULT 'private';
DEFINE FIELD OVERWRITE content        ON thought TYPE string;
DEFINE FIELD OVERWRITE parent         ON thought TYPE option<record<thought>>;
DEFINE FIELD OVERWRITE confidence     ON thought TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.5;
DEFINE FIELD OVERWRITE tags           ON thought TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE promoted_at    ON thought TYPE option<datetime>;
DEFINE FIELD OVERWRITE content_hash   ON thought TYPE string;
DEFINE FIELD OVERWRITE embedding      ON thought TYPE option<array<float>>;
DEFINE FIELD OVERWRITE created_at     ON thought TYPE datetime DEFAULT time::now();

-- ── Discussion Messages (Shared Turns) ──────────────────────────────────
DEFINE TABLE OVERWRITE message SCHEMAFULL;
DEFINE FIELD OVERWRITE room           ON message TYPE record<room>;
DEFINE FIELD OVERWRITE author         ON message TYPE record<agent>;
DEFINE FIELD OVERWRITE seq            ON message TYPE int;
DEFINE FIELD OVERWRITE round          ON message TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE kind           ON message TYPE string
    ASSERT $value IN [
        'statement', 'proposal', 'rebuttal', 'synthesis',
        'question', 'evidence', 'decision_notice'
    ];
DEFINE FIELD OVERWRITE content        ON message TYPE string;
DEFINE FIELD OVERWRITE thread_root    ON message TYPE option<record<message>>;
DEFINE FIELD OVERWRITE token_count    ON message TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE confidence     ON message TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.7;
DEFINE FIELD OVERWRITE tags           ON message TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE content_hash   ON message TYPE string;
DEFINE FIELD OVERWRITE embedding      ON message TYPE option<array<float>>;
DEFINE FIELD OVERWRITE created_at     ON message TYPE datetime DEFAULT time::now();

-- ── Long-Term Distilled Memories ────────────────────────────────────────
DEFINE TABLE OVERWRITE memory SCHEMAFULL;
DEFINE FIELD OVERWRITE kind           ON memory TYPE string
    ASSERT $value IN ['episodic', 'semantic', 'procedural', 'decision'];
DEFINE FIELD OVERWRITE scope          ON memory TYPE string
    ASSERT $value IN ['private', 'room', 'shared'] DEFAULT 'shared';
DEFINE FIELD OVERWRITE owner          ON memory TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE room           ON memory TYPE option<record<room>>;
DEFINE FIELD OVERWRITE content        ON memory TYPE string;
DEFINE FIELD OVERWRITE summary        ON memory TYPE option<string>;
DEFINE FIELD OVERWRITE importance     ON memory TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.5;
DEFINE FIELD OVERWRITE confidence     ON memory TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.7;
DEFINE FIELD OVERWRITE access_count   ON memory TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE last_accessed  ON memory TYPE option<datetime>;
DEFINE FIELD OVERWRITE valid_from     ON memory TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE valid_until    ON memory TYPE option<datetime>;
DEFINE FIELD OVERWRITE superseded_by  ON memory TYPE option<record<memory>>;
DEFINE FIELD OVERWRITE tags           ON memory TYPE array<string> DEFAULT [];
DEFINE FIELD OVERWRITE metadata       ON memory TYPE object FLEXIBLE DEFAULT {};
DEFINE FIELD OVERWRITE content_hash   ON memory TYPE string;
DEFINE FIELD OVERWRITE embedding      ON memory TYPE option<array<float>>;
DEFINE FIELD OVERWRITE created_at     ON memory TYPE datetime DEFAULT time::now();

-- ── Decisions (Crystallized Room Outcomes) ──────────────────────────────
DEFINE TABLE OVERWRITE decision SCHEMAFULL;
DEFINE FIELD OVERWRITE room            ON decision TYPE record<room>;
DEFINE FIELD OVERWRITE version         ON decision TYPE int DEFAULT 1;
DEFINE FIELD OVERWRITE title           ON decision TYPE string;
DEFINE FIELD OVERWRITE summary         ON decision TYPE string;
DEFINE FIELD OVERWRITE rationale       ON decision TYPE string;
DEFINE FIELD OVERWRITE status          ON decision TYPE string
    ASSERT $value IN ['proposed', 'accepted', 'rejected', 'superseded']
    DEFAULT 'proposed';
DEFINE FIELD OVERWRITE confidence      ON decision TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.5;
DEFINE FIELD OVERWRITE consensus_score ON decision TYPE option<float>;
DEFINE FIELD OVERWRITE proposed_by     ON decision TYPE record<agent>;
DEFINE FIELD OVERWRITE superseded_by   ON decision TYPE option<record<decision>>;
DEFINE FIELD OVERWRITE created_at      ON decision TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE resolved_at     ON decision TYPE option<datetime>;

-- ── Canonical Entities (Optional Multi-Hop Anchors) ─────────────────────
DEFINE TABLE OVERWRITE entity SCHEMAFULL;
DEFINE FIELD OVERWRITE name           ON entity TYPE string;
DEFINE FIELD OVERWRITE kind           ON entity TYPE string DEFAULT 'concept';
DEFINE FIELD OVERWRITE canonical_key  ON entity TYPE string;
DEFINE FIELD OVERWRITE created_at     ON entity TYPE datetime DEFAULT time::now();

-- ── Cursors / Checkpoints (Replay & Resumability) ───────────────────────
DEFINE TABLE OVERWRITE checkpoint SCHEMAFULL;
DEFINE FIELD OVERWRITE agent          ON checkpoint TYPE record<agent>;
DEFINE FIELD OVERWRITE room           ON checkpoint TYPE record<room>;
DEFINE FIELD OVERWRITE last_seq       ON checkpoint TYPE int DEFAULT 0;
DEFINE FIELD OVERWRITE updated_at     ON checkpoint TYPE datetime DEFAULT time::now();
```

### 4.4 Typed Graph Relation Tables (`TYPE RELATION`)

```surrealql
DEFINE TABLE OVERWRITE participates_in TYPE RELATION IN agent OUT room SCHEMAFULL;
DEFINE FIELD OVERWRITE role          ON participates_in TYPE string DEFAULT 'contributor';
DEFINE FIELD OVERWRITE joined_at     ON participates_in TYPE datetime DEFAULT time::now();
DEFINE FIELD OVERWRITE last_read_seq ON participates_in TYPE int DEFAULT 0;

DEFINE TABLE OVERWRITE authored TYPE RELATION IN agent OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE created_at    ON authored TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE replies_to TYPE RELATION IN message OUT message SCHEMAFULL;
DEFINE FIELD OVERWRITE kind          ON replies_to TYPE string
    ASSERT $value IN ['direct', 'quote', 'clarification', 'follow_up'] DEFAULT 'direct';

-- Epistemic / Argumentation Edges
DEFINE TABLE OVERWRITE supports TYPE RELATION
    IN thought|message|memory OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE weight        ON supports TYPE float DEFAULT 1.0;
DEFINE FIELD OVERWRITE rationale     ON supports TYPE option<string>;
DEFINE FIELD OVERWRITE author        ON supports TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE created_at    ON supports TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE contradicts TYPE RELATION
    IN thought|message|memory OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE severity      ON contradicts TYPE float
    ASSERT $value >= 0.0 AND $value <= 1.0 DEFAULT 0.7;
DEFINE FIELD OVERWRITE rationale     ON contradicts TYPE option<string>;
DEFINE FIELD OVERWRITE author        ON contradicts TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE resolved_by   ON contradicts TYPE option<record<decision|memory>>;
DEFINE FIELD OVERWRITE created_at    ON contradicts TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE refines TYPE RELATION
    IN thought|message|memory OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE rationale     ON refines TYPE option<string>;
DEFINE FIELD OVERWRITE author        ON refines TYPE option<record<agent>>;
DEFINE FIELD OVERWRITE created_at    ON refines TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE depends_on TYPE RELATION
    IN thought|message|memory|decision OUT thought|message|memory|decision SCHEMAFULL;
DEFINE FIELD OVERWRITE created_at    ON depends_on TYPE datetime DEFAULT time::now();

-- Lineage & Lifecycle Edges
DEFINE TABLE OVERWRITE derived_from TYPE RELATION
    IN thought|message|memory|decision OUT thought|message|memory SCHEMAFULL;
DEFINE FIELD OVERWRITE transform     ON derived_from TYPE string
    ASSERT $value IN ['promotion', 'synthesis', 'reflection', 'consolidation', 'revision'];
DEFINE FIELD OVERWRITE created_at    ON derived_from TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE supersedes TYPE RELATION
    IN memory|decision OUT memory|decision SCHEMAFULL;
DEFINE FIELD OVERWRITE reason        ON supersedes TYPE option<string>;
DEFINE FIELD OVERWRITE created_at    ON supersedes TYPE datetime DEFAULT time::now();

DEFINE TABLE OVERWRITE mentions TYPE RELATION
    IN thought|message|memory OUT entity SCHEMAFULL;

DEFINE TABLE OVERWRITE voted_on TYPE RELATION
    IN agent OUT decision|message SCHEMAFULL;
DEFINE FIELD OVERWRITE stance        ON voted_on TYPE string
    ASSERT $value IN ['support', 'oppose', 'abstain', 'conditional'];
DEFINE FIELD OVERWRITE weight        ON voted_on TYPE float DEFAULT 1.0;
DEFINE FIELD OVERWRITE rationale     ON voted_on TYPE option<string>;
DEFINE FIELD OVERWRITE created_at    ON voted_on TYPE datetime DEFAULT time::now();
```

### 4.5 Indexes (B-Tree, Full-Text BM25 & HNSW)

```surrealql
-- Metadata guard enforcing BOTH embed_model and embed_dim compatibility
DEFINE TABLE OVERWRITE schema_meta SCHEMAFULL;
DEFINE FIELD OVERWRITE version       ON schema_meta TYPE int;
DEFINE FIELD OVERWRITE embed_model   ON schema_meta TYPE string;
DEFINE FIELD OVERWRITE embed_dim     ON schema_meta TYPE int;
DEFINE FIELD OVERWRITE applied_at    ON schema_meta TYPE datetime DEFAULT time::now();

-- Uniqueness & ordering
DEFINE INDEX OVERWRITE agent_name_uniq       ON agent   FIELDS name UNIQUE;
DEFINE INDEX OVERWRITE entity_key_uniq       ON entity  FIELDS canonical_key UNIQUE;
DEFINE INDEX OVERWRITE msg_room_seq_uniq     ON message FIELDS room, seq UNIQUE;
DEFINE INDEX OVERWRITE checkpoint_pair_uniq  ON checkpoint FIELDS agent, room UNIQUE;
DEFINE INDEX OVERWRITE part_pair_uniq        ON participates_in FIELDS in, out UNIQUE;

-- Temporal & scope filters
DEFINE INDEX OVERWRITE thought_author_time   ON thought FIELDS author, visibility, created_at;
DEFINE INDEX OVERWRITE memory_scope_valid    ON memory  FIELDS scope, kind, valid_until;
DEFINE INDEX OVERWRITE memory_owner_idx      ON memory  FIELDS owner, last_accessed;
DEFINE INDEX OVERWRITE memory_hash_idx       ON memory  FIELDS scope, owner, content_hash;
DEFINE INDEX OVERWRITE decision_room_status  ON decision FIELDS room, status;

-- Full-text BM25 indexes (SurrealDB 3+/4+ syntax)
DEFINE INDEX OVERWRITE thought_content_fts   ON thought FIELDS content
    FULLTEXT ANALYZER memory_analyzer BM25 HIGHLIGHTS;
DEFINE INDEX OVERWRITE message_content_fts   ON message FIELDS content
    FULLTEXT ANALYZER memory_analyzer BM25 HIGHLIGHTS;
DEFINE INDEX OVERWRITE memory_content_fts    ON memory  FIELDS content
    FULLTEXT ANALYZER memory_analyzer BM25 HIGHLIGHTS;

-- HNSW vector indexes (dimension templated at migration time from active EmbeddingProvider)
DEFINE INDEX OVERWRITE thought_emb_hnsw      ON thought FIELDS embedding
    HNSW DIMENSION {{EMBED_DIM}} DIST COSINE;
DEFINE INDEX OVERWRITE message_emb_hnsw      ON message FIELDS embedding
    HNSW DIMENSION {{EMBED_DIM}} DIST COSINE;
DEFINE INDEX OVERWRITE memory_emb_hnsw       ON memory  FIELDS embedding
    HNSW DIMENSION {{EMBED_DIM}} DIST COSINE;
```

---

## 5. Embedding & AI Provider Strategy (Tuned for This Host + Gemini)

### 5.1 Maximized Local Embedding Tiers (Ryzen 5 7530U · 12 Threads · AVX2 · 38 GiB RAM)

Because this machine has **38 GiB RAM** and **6C/12T AVX2 CPU** (no discrete GPU), we can skip tiny 384-dim models as the primary local choice and run **1024-dim** (and optionally **2560-dim** async) embeddings locally with zero API cost:

| Profile | Model | Backend / Crate | Dim | Approx. RAM | CPU Speed (6C/12T AVX2) | Best Use |
|---|---|---|---|---|---|---|
| **`local-default`** *(recommended)* | `mixedbread-ai/mxbai-embed-large-v1` (or `BAAI/bge-large-en-v1.5`) | `fastembed` v8 (ONNX CPU, FP32 or INT8 `Q`) | **1024** | ~0.4–1.3 GiB | Fast (~tens of ms/msg) | Primary interactive local embedding for `uriel-mcp` & rooms |
| **`local-multilingual`** | `Qwen/Qwen3-Embedding-0.6B` | `fastembed` v8 (`qwen3` feature, `candle` CPU) | **1024** | ~1.2–2.4 GiB | Moderate | Strong multilingual + code/reasoning retrieval |
| **`local-max`** *(high RAM, offline batch)* | `Qwen/Qwen3-Embedding-4B` | `fastembed` v8 (`qwen3` feature, `candle` CPU) | **2560** | ~8–10 GiB (fits easily in 38 GiB) | Slow per-query on CPU | Maximum local semantic fidelity for offline consolidation / deep archival |
| **`local-hash`** *(zero download)* | `DeterministicEmbedder` | Pure Rust (Blake3 feature-hashing, L2-norm) | **1024** (configurable) | <1 MiB | <0.1 ms | CI, unit tests, offline smoke checks |

*Optimization guidance for Ryzen 5 7530U:*
- Configure ONNX Runtime intra-op threads to **6** (physical Zen 3 cores, avoiding SMT contention for matrix multiplications), inter-op to **1**.
- Batch writes during consolidation (e.g., batch size `16–32`) instead of embedding one sentence at a time.
- With 34 GiB free RAM, keep HNSW graphs warm in memory and prefer generous recall parameters (`EF = 128–200`).
- **One embedding model per DB/namespace:** Switching between `local-default`, `local-multilingual`, `local-max`, or `gemini` uses a separate SurrealDB namespace/database (or explicit re-embed migration), enforced by `schema_meta`.

### 5.2 Default Remote Provider: Google Gemini (`provider-gemini`)

When `GEMINI_API_KEY` is configured (or explicitly selected in config), Uriel defaults to the current Gemini API lineup:

| Role | Gemini Model | API / Endpoint | Key Properties |
|---|---|---|---|
| **Embeddings (`EmbeddingProvider`)** | `gemini-embedding-2` | `POST /v1beta/models/gemini-embedding-2:embedContent` & `:batchEmbedContents` | 8,192-token input limit; flexible output dimension `128–3072` (recommended **`1536`** or **`3072`** for remote DBs, or `1024` if matching a 1024-dim HNSW schema — *note: still incompatible with `gemini-embedding-001` and local models*). |
| **Default Reasoning & Extraction (`LlmProvider`)** | `gemini-4-hydrogen` | Interactions API (`POST /v1beta/interactions`) with JSON Schema `response_format` | Fast agentic execution, 1M context window, substantially lower hallucination rate (>5× fewer fabricated claims vs `gemini-3.8-flash`). |
| **Deep Synthesis / Arbitration (optional)** | `gemini-4-carbon` | Interactions API | Configurable override for final `synthesis`, cross-room meta-reflection, or tie-breaking high-severity conflicts. |
| **Calibrated Conflict & Gate Checks (`DecisionProvider`)** | `gemini-decision-1` | Decisions API | Calibrated probabilities (yes/no, choice, score) with **0 output tokens** (up to 1,000 questions/request) — ideal for `check_conflict()` and `should_consolidate()`. |

> **Security:** Read `GEMINI_API_KEY` only from the environment or secret manager; never log or persist keys inside SurrealDB records or config files committed to git.

### 5.3 Strict Embedding Space Guard (`schema_meta`)
On startup, `uriel-surreal` checks `schema_meta`:
- Empty → apply `schema/0001_init.surql` substituting `{{EMBED_DIM}}` and write `{ version, embed_model, embed_dim }`.
- Match (`embed_model` **and** `embed_dim` match active provider) → proceed.
- Mismatch → **fail fast** with an actionable error (suggesting either selecting the matching provider, targeting a separate DB/namespace, or running an explicit re-embed command).

---

## 6. Access Control, Isolation & Epistemic Hygiene

### 6.1 Visibility Tiers
Every retrieval and mutation accepts an `AgentContext { agent_id, active_rooms, roles }`:
- **`private`**: Readable/writable only when `owner == agent_id` (or `author == agent_id` for `thought`).
- **`room`**: Readable only by agents with an active `participates_in` edge to `room`.
- **`shared`**: Readable across all agents in the current SurrealDB namespace/database; write/supersede preserves original `author` and requires provenance.

In **embedded mode** (`mem://`, `surrealkv://`), `uriel-surreal` enforces these filters via parameterized SurrealQL clauses. In **remote multi-process server mode** (`ws://`), optional SurrealDB `DEFINE ACCESS` + table `PERMISSIONS` policies can mirror the same rules for untrusted external agents.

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
1. **Dissent preservation:** `contradicts` edges are never dropped during consolidation; unresolved high-severity contradictions are actively surfaced in `ContextBuilder` alongside the dominant belief.
2. **Confidence calibration:** Self-reported confidence starts capped (e.g., `<= 0.8` for uncorroborated `thought`) and increases only with independent corroboration (`supports` from distinct agents) or accepted `decision` votes.
3. **Deduplication without flattening:** Identical `content_hash` values merge access/corroboration counts instead of inflating recall with N copies of one agent's repetition.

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

### 7.2 SurrealQL Hybrid Recall Skeleton
```surrealql
LET $vs = (
    SELECT id, vector::distance::knn() AS distance
    FROM memory
    WHERE embedding <|40, 128|> $query_vec
      AND superseded_by IS NONE
      AND (valid_until IS NONE OR valid_until > time::now())
      AND (
          scope = 'shared'
          OR (scope = 'private' AND owner = $agent)
          OR (scope = 'room' AND room IN $rooms)
      )
    ORDER BY distance ASC
    LIMIT 40
);

LET $ft = (
    SELECT id, search::score(0) AS bm25
    FROM memory
    WHERE content @0@ $query_text
      AND superseded_by IS NONE
      AND (valid_until IS NONE OR valid_until > time::now())
      AND (
          scope = 'shared'
          OR (scope = 'private' AND owner = $agent)
          OR (scope = 'room' AND room IN $rooms)
      )
    ORDER BY bm25 DESC
    LIMIT 40
);

SELECT id, rrf_score
FROM search::rrf([$vs, $ft], 60)
ORDER BY rrf_score DESC
LIMIT 50;
```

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
`ContextBuilder` packs a `ContextPacket` within `max_tokens` using proportional slots (unused budget reallocates greedily):

| Slot | Default Share | Contents |
|---|---|---|
| **Active Room Window** | 35% | Recent messages (`seq DESC`) + room goal & phase |
| **Accepted Decisions** | 15% | Active `decision` records relevant to the room/query |
| **Long-Term Memories** | 30% | Top reranked `semantic` & `procedural` memories (+ 1-hop `supports`/`refines`) |
| **Open Conflicts & Questions** | 10% | Unresolved `contradicts` pairs + unanswered `question` messages |
| **Private Scratchpad** | 10% | Caller agent's recent `thought` trace for continuity |

Read-side telemetry (`access_count`, `last_accessed`) flushes asynchronously in batches so retrieval latency stays low.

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
- **`free_form`:** Any participant posts at any time; strictly ordered by transactional `seq`.
- **`round_robin`:** Join-order turns enforced via `active_speaker`.
- **`moderated`:** Only `moderator` advances phases or grants `active_speaker`.
- **`phase_gated` (default):** Parallel private thinking in `divergent` → proposals in `pitch` → critiques & epistemic edges in `debate` → `synthesis` → `voted_on` stances in `consensus`.

### 8.3 Real-Time Event Bus (`LIVE SELECT` + Local Broadcast)
- **Remote (`ws://`):** SurrealDB table-level `LIVE SELECT * FROM message WHERE room = $room` (plus `decision` and `voted_on`). Fires strictly on transaction commit (4.0+). Cleaned up with `KILL $query_id` on shutdown.
- **Embedded (`mem://`, `surrealkv://`):** `tokio::sync::broadcast` emitted strictly *after* transaction commit behind the same `EventBus` trait.

### 8.4 Concurrency & Idempotency
- Monotonic `room.seq` allocated inside one transaction (`UPDATE $room SET next_seq += 1 RETURN AFTER` + `CREATE message`).
- Optimistic updates on `room.phase` and `decision.version` return typed `ConflictError`.
- Optional caller `idempotency_key` prevents duplicate turns on retry.

---

## 9. Memory Consolidation & Lifecycle

1. **Triggers:** Room `closed`, message/token threshold (e.g., 20 messages), explicit `consolidate_room`, or idle sweep.
2. **Segment:** Load messages since last checkpoint.
3. **Extract candidates:**
   - *Gemini (`gemini-4-hydrogen`):* Structured JSON extraction of atomic facts, procedural lessons, open questions, and explicit conflict pairs.
   - *Offline fallback (`RuleBasedReasoner`):* Promotes accepted `decision` records, high-confidence `synthesis` messages, and tagged items (`#remember`, `#fact`, `#lesson`).
4. **Embed:** Batch-embed using active `EmbeddingProvider` (local or Gemini).
5. **Deduplicate & Conflict-Check:**
   - Exact `content_hash` → merge corroboration/importance.
   - Cosine ≥ `0.92` → link `refines` or `supersedes`.
   - Moderate similarity (e.g., `0.72–0.92`) → call `DecisionProvider::check_conflict` (`gemini-decision-1` calibrated yes/no probability when online, heuristic negation check offline) → add `contradicts` edge if positive.
6. **Link Lineage:** Create `derived_from` and `mentions` edges.
7. **Decay & Soft Archival:** Low-importance episodic items unaccessed past TTL get `valid_until = time::now()` (hidden from default recall, kept for audit). Accepted decisions and high-importance procedural items are exempt.

---

## 10. Priority External Interface: MCP Server (`uriel-mcp`)

Built with the official Rust MCP SDK **`rmcp` (`v3.17`)** (`server`, `macros`, `transport-io`, `transport-streamable-http-server`).

### 10.1 Transports & Multi-Agent Topology
- **Stdio (`transport-io`):** Launched by a single MCP host (e.g., Claude Desktop, Gemini CLI, Codex). Reads `URIEL_AGENT_ID`, `URIEL_DB_URI` (typically `ws://127.0.0.1:8000` so multiple stdio servers share one SurrealDB server), and optional `GEMINI_API_KEY`.
- **Streamable HTTP (`transport-streamable-http-server`):** Single long-running `uriel-mcp` process backing multiple external agents simultaneously over HTTP/SSE, able to run directly over embedded `surrealkv://` (single lock owner) or remote `ws://`. Identifies caller via `X-Uriel-Agent-Id` header or explicit `agent_id` tool arg.

### 10.2 MCP Tools

| Tool | Purpose | Visibility / Side Effect |
|---|---|---|
| `uriel_register_agent` | Register or update an agent identity, role, and capabilities | Writes `agent` |
| `uriel_create_room` | Create a shared discussion room with goal, turn policy, and consensus policy | Writes `room` + `participates_in` |
| `uriel_join_room` | Join an existing room with a role (`contributor`, `critic`, `moderator`, `observer`) | Writes `participates_in` |
| `uriel_think` | Record a private thought (`hypothesis`, `critique`, `plan`, `reflection`, etc.) | Writes `thought` (`private`) |
| `uriel_promote_thought` | Publish a private thought into a room as a typed `message` with `derived_from` | Writes `message` + edge |
| `uriel_post_message` | Post a `statement`, `proposal`, `rebuttal`, `synthesis`, `question`, or `evidence` | Writes `message` + atomic `seq` |
| `uriel_link_relation` | Add `supports`, `contradicts`, `refines`, `depends_on`, or `replies_to` edge | Writes graph edge |
| `uriel_transition_phase` | Advance room lifecycle phase with optimistic concurrency check | Updates `room.phase` |
| `uriel_propose_decision` | Propose a crystallized room decision | Writes `decision` (`proposed`) |
| `uriel_vote` | Cast `support` / `oppose` / `abstain` / `conditional` stance with rationale | Writes `voted_on` |
| `uriel_resolve_decision` | Finalize decision status (`accepted` / `rejected` / `superseded`) per policy | Updates `decision` |
| `uriel_remember` | Store an explicit long-term `memory` (`private`, `room`, or `shared`) | Writes `memory` + embedding |
| `uriel_recall` | Hybrid HNSW + BM25 + RRF + cognitive rerank query | Read-only (async telemetry) |
| `uriel_build_context` | Assemble a token-budgeted `ContextPacket` with active conflicts | Read-only |
| `uriel_list_contradictions` | Fetch unresolved `contradicts` pairs visible to the caller | Read-only |
| `uriel_consolidate_room` | Trigger consolidation/distillation for a room | Writes `memory` + `derived_from` |

### 10.3 MCP Resources & Prompts
- **Resources:**
  - `uriel://rooms` — list active/open rooms visible to the agent
  - `uriel://room/{id}/transcript` — ordered room dialogue (`seq ASC`)
  - `uriel://room/{id}/decisions` — proposed and accepted decisions with vote tallies
  - `uriel://room/{id}/conflicts` — unresolved `contradicts` pairs in the room
  - `uriel://agent/{id}/thoughts` — caller's own private thought scratchpad (enforced owner-only)
  - `uriel://memory/{id}` — single memory record with provenance graph summary
- **Prompts:**
  - `deliberate_proposal` — structures divergent thinking → pitch → evidence checks
  - `critique_round` — guides an agent to emit grounded `supports` / `contradicts` / `refines` edges
  - `synthesize_consensus` — reconciles proposals and surfaces preserved dissent

---

## 11. Rust Workspace & Trait Design

### 11.1 Proposed Workspace Layout (Not Yet Created)
```text
study-rattle/
├── rust-toolchain.toml             # channel = "nightly"
├── Cargo.toml                      # Workspace manifest (edition = "2024", resolver = "3")
├── docs/
│   └── architecture.md             # This specification
├── schema/
│   └── 0001_init.surql             # Templated SurrealDB 4.x schema
├── deploy/
│   └── docker-compose.yml          # Persistent SurrealDB v4 server (SurrealKV)
└── crates/
    ├── uriel-core/                 # Domain structs, errors, traits, scoring, token budgeting
    ├── uriel-surreal/              # SurrealDB 4.x store, migrations, schema_meta guard, EventBridge
    ├── uriel-providers/            # fastembed/candle local tiers + Gemini remote + hash fallback
    ├── uriel-engine/               # ThinkingSession, DiscussionRoom, ContextBuilder, Consolidator
    ├── uriel-mcp/                  # Priority MCP server (rmcp v3.17, stdio + Streamable HTTP)
    └── uriel-cli/                  # Roundtable demo, DB inspector, re-embed utility
```

### 11.2 Core Trait Contracts (Design Sketches)

```rust
#[async_trait::async_trait]
pub trait MemoryStore: Send + Sync {
    async fn register_agent(&self, agent: NewAgent) -> Result<AgentRecord>;
    async fn create_room(&self, room: NewRoom) -> Result<RoomRecord>;
    async fn join_room(&self, room: &RoomId, agent: &AgentId, role: ParticipantRole) -> Result<()>;

    async fn record_thought(&self, thought: NewThought) -> Result<ThoughtRecord>;
    async fn promote_thought(&self, thought: &ThoughtId, room: &RoomId, kind: MessageKind) -> Result<MessageRecord>;

    async fn post_message(&self, msg: NewMessage) -> Result<MessageRecord>;
    async fn add_relation(&self, edge: NewRelation) -> Result<()>;
    async fn transition_phase(&self, room: &RoomId, expected: RoomPhase, next: RoomPhase) -> Result<RoomRecord>;

    async fn propose_decision(&self, decision: NewDecision) -> Result<DecisionRecord>;
    async fn cast_vote(&self, vote: NewVote) -> Result<()>;
    async fn resolve_decision(&self, decision: &DecisionId, outcome: DecisionOutcome) -> Result<DecisionRecord>;

    async fn upsert_memory(&self, memory: NewMemory) -> Result<MemoryRecord>;
    async fn supersede_memory(&self, old: &MemoryId, new: NewMemory, reason: &str) -> Result<MemoryRecord>;
    async fn recall(&self, req: RecallRequest) -> Result<Vec<RecalledItem>>;
    async fn expand_graph(&self, seeds: &[NodeRef], hops: u8) -> Result<GraphSubgraph>;
    async fn list_contradictions(&self, ctx: &AgentContext, nodes: &[NodeRef]) -> Result<Vec<Contradiction>>;
}

#[async_trait::async_trait]
pub trait EmbeddingProvider: Send + Sync {
    fn model_id(&self) -> &str;
    fn dimension(&self) -> usize;
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

#[async_trait::async_trait]
pub trait LlmProvider: Send + Sync {
    fn model_id(&self) -> &str;
    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse>;
    async fn extract_memories(&self, transcript: &[MessageRecord]) -> Result<Vec<MemoryCandidate>>;
}

#[async_trait::async_trait]
pub trait DecisionProvider: Send + Sync {
    async fn check_conflict(&self, a: &str, b: &str) -> Result<ConflictAssessment>;
}

#[async_trait::async_trait]
pub trait EventBus: Send + Sync {
    async fn subscribe_room(&self, room: &RoomId) -> Result<EventStream>;
    async fn publish(&self, event: UrielEvent) -> Result<()>;
}
```

*(Note: `DecisionProvider` is separated from `LlmProvider` so Gemini's zero-output-token `gemini-decision-1` can handle high-volume conflict & gating checks independently from `gemini-4-hydrogen` / `gemini-4-carbon` generation.)*

---

## 12. Deployment & Development Modes

| Mode | Connection URI | Cargo Features | When to Use |
|---|---|---|---|
| **Ephemeral Embedded** | `mem://` | `kv-mem` | Unit & integration tests, CI |
| **Persistent Embedded** | `surrealkv://./data/uriel.db` | `kv-surrealkv` | Single-process CLI or single `uriel-mcp` Streamable HTTP server |
| **Persistent Server (Docker)** | `ws://127.0.0.1:8000` | `protocol-ws` | Multiple stdio MCP servers / multi-process agents sharing one DB + `LIVE SELECT` |

### Planned `deploy/docker-compose.yml`
```yaml
services:
  surrealdb:
    image: surrealdb/surrealdb:latest
    container_name: uriel-surrealdb
    restart: unless-stopped
    ports:
      - "8000:8000"
    volumes:
      - uriel-surreal-data:/data
    environment:
      - SURREAL_USER=root
      - SURREAL_PASS=secret # override via .env outside local dev
    command:
      - start
      - --bind
      - 0.0.0.0:8000
      - surrealkv:/data/uriel.db

volumes:
  uriel-surreal-data:
```

---

## 13. Testing Strategy

1. **Unit tests (`uriel-core`, `uriel-providers`):** Pure tests for RRF fusion, cognitive reranking, exponential decay, token budget reallocation, `DeterministicEmbedder` determinism & L2 normalization, and `RuleBasedReasoner`.
2. **Embedded integration tests (`mem://`):** Full lifecycle with `local-hash` (zero download) — private thoughts, promotion, epistemic edges, voting/consensus, hybrid recall, contradiction surfacing, consolidation, and supersession.
3. **Local embedding quality & perf test (`#[ignore]` or feature-gated):** Runs `mxbai-embed-large-v1` (and optional `Qwen3-Embedding-0.6B` / `4B`) on this Ryzen 5 7530U verifying throughput, thread scaling (6 threads), and semantic recall accuracy vs. lexical fallback.
4. **Persistence tests (`surrealkv://` + `tempfile`):** Write, drop, reopen, verify `schema_meta` rejects mismatched `embed_model` / `embed_dim`, verify graph & HNSW parity.
5. **MCP protocol tests (`uriel-mcp`):** In-memory / stdio MCP client calling tools, reading resources, verifying private-thought isolation across two agent IDs, and testing Streamable HTTP concurrent sessions.
6. **Concurrency & live-event tests (`mem://` + optional `#[ignore]` `ws://`):** Concurrent `post_message` gapless `seq`, optimistic `transition_phase` conflicts, commit-only `LIVE SELECT` notifications, and `KILL` on drop.

---

## 14. Implementation Status & Product Roadmap

The original M0–M2 foundation is implemented in this workspace. The roadmap below replaces the original bootstrap checklist; it separates current capabilities from proposed work. It is an ordering proposal, not a release schedule.

### Implemented foundation

- **Workspace and domain:** Edition 2024 Cargo workspace, `uriel-core` domain types, async storage/provider traits, scoring, and token-budget primitives.
- **Storage and retrieval:** `uriel-surreal` supports in-memory storage by default, optional SurrealKV and WebSocket features, schema migration, embedding-space compatibility checks, hybrid recall, graph expansion, and contradiction listing.
- **Provider baseline:** deterministic offline embedding, rule-based reasoning, heuristic conflict checks, and optional local FastEmbed.
- **Orchestration:** private `ThinkingSession`, `DiscussionRoom`, phase transitions, relations, decision voting, consensus evaluation, and event bus abstractions.
- **Verification:** unit and embedded integration tests, including end-to-end deliberation, recall, and isolation cases.

### Proposed phases

1. **MVP workflow**
   - Add a context builder that combines room state, recent messages, decisions, recalled memories, contradictions, and private scratchpad entries within a caller-supplied token budget.
   - Add an explicit consolidation workflow for extracting, reviewing, deduplicating, and superseding long-term memories.
   - Complete the MCP server and provide an offline roundtable CLI/demo.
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
2. **Remote model integrations:** provider traits exist, but remote Gemini or other hosted LLM/decision provider implementations are not part of the current workspace.
3. **Public integration surface:** validate whether MCP is the primary agent-facing interface and which operations require a CLI or another protocol.
4. **Authorization model:** define principal identity, tenant boundaries, and access policy before exposing shared stores to untrusted clients.
5. **Durable events:** determine whether consumers need replayable delivery, and choose an outbox or equivalent design based on ordering and recovery requirements.
6. **Optionality:** keep SurrealDB and built-in providers useful defaults while deciding whether user demand justifies additional storage adapters, providers, or hosted services.
