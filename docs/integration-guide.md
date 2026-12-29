# Integration Guide

This guide explains how to compose Uriel's workspace crates into an application. It describes the integration flow and links to the implementation and tests rather than duplicating source examples.

Uriel is a library, not a full agent runtime. Your application creates agents and configures providers, schedules work, authenticates users, and decides when to request a turn. `ConversationalSession` can perform one provider-backed reply at a time when explicitly called.

## Choose the crates

| Crate | Use it for | Reference |
|---|---|---|
| `uriel-core` | Domain types, IDs, async traits, recall requests, scoring, token budgets, and the world-model provider contract | [`lib.rs`](../crates/uriel-core/src/lib.rs), [`traits.rs`](../crates/uriel-core/src/traits.rs) |
| `uriel-engine` | Private thinking sessions, discussion rooms, bounded conversations, role-based crew handoffs, consensus evaluation, state graphs, model-based planning, and multi-query retrieval | [`lib.rs`](../crates/uriel-engine/src/lib.rs), [`thinking.rs`](../crates/uriel-engine/src/thinking.rs), [`discussion.rs`](../crates/uriel-engine/src/discussion.rs), [`conversation.rs`](../crates/uriel-engine/src/conversation.rs), [`crew.rs`](../crates/uriel-engine/src/crew.rs), [`graph/`](../crates/uriel-engine/src/graph/), [`planning.rs`](../crates/uriel-engine/src/planning.rs), [`rag.rs`](../crates/uriel-engine/src/rag.rs), [`world_model.rs`](../crates/uriel-engine/src/world_model.rs) |
| `uriel-providers` | Deterministic/offline providers and optional FastEmbed implementation | [`lib.rs`](../crates/uriel-providers/src/lib.rs), [`fallback.rs`](../crates/uriel-providers/src/fallback.rs) |
| `uriel-surreal` | SurrealDB-backed `MemoryStore`, schema migration, and embedded event bus | [`lib.rs`](../crates/uriel-surreal/src/lib.rs), [`store.rs`](../crates/uriel-surreal/src/store.rs), [`events.rs`](../crates/uriel-surreal/src/events.rs) |
| `uriel-cli` | Quick or deliberate Copilot-backed reasoning with an ephemeral Uriel room | [`main.rs`](../crates/uriel-cli/src/main.rs), [`copilot.rs`](../crates/uriel-cli/src/copilot.rs) |

Workspace dependencies and feature declarations are in the [root manifest](../Cargo.toml) and the crate [manifests](../crates/uriel-core/Cargo.toml).

## Typical application flow

1. **Select the storage mode.** Use `mem://` while testing, `surrealkv://` for a single-process persistent application, or `ws://` when connecting to a SurrealDB server. See the [deployment and security guide](./deployment-and-security.md).
2. **Choose an embedder.** The deterministic embedder is available without model downloads. Enable `local-fastembed` for the optional ONNX-based provider. Keep the provider's model ID and vector dimension consistent with the database's schema metadata.
3. **Create and register agents.** Use `MemoryStore` operations to persist agent records and create a room with its goal, visibility, turn policy, and consensus policy.
4. **Keep private work private until ready.** Use `ThinkingSession` to record agent-scoped thoughts; promote selected thoughts to a room when they are ready to become shared discussion.
5. **Coordinate the discussion.** Use `DiscussionRoom` to join participants, advance phases, post messages, link relations, propose decisions, and record votes.
6. **Run an explicit conversation if useful.** `ConversationalSession` can persist human messages and generate one provider-backed agent reply per call. Configure a maximum agent-turn count, prompt-history length, and output-token limit; supply prior messages when restoring a session. The host remains responsible for authentication, membership checks, and deciding when to request another agent turn.
7. **Delegate role-oriented tasks if useful.** Build a `Crew` from room participants, attach routing roles and capability labels, create a `CrewTask`, then call `assign_task`, `delegate_task`, and `complete_task` as your host workflow proceeds. The host executes the task and decides what tools are actually available; capability labels are routing hints, not permission grants.
8. **Evaluate consensus.** Use `VoteTally` and `evaluate_consensus` to apply the room's chosen policy. The application decides when to collect votes and when to resolve a decision.
9. **Plan against simulated outcomes when useful.** Implement `WorldModelProvider`, configure `ModelBasedPlanningGraph` with an `LlmProvider`, a `WorldModelSession`, and a finite re-plan budget, then invoke it with a state snapshot and goal. The graph proposes, simulates, evaluates, and may re-plan; `selected_for_review` is not authorization or clinical approval, and no action is executed.
10. **Recall knowledge.** Call the `MemoryStore` recall and graph/contradiction APIs with a caller-provided `AgentContext`. The application should establish that context from trusted identity and membership data; it is not authentication by itself. For an opt-in multi-query path, wrap the store and embedder with `MultiQueryRetriever` and implement `QueryExpander`; set bounded query/result limits and inspect query coverage in its result.
11. **Subscribe to events if useful.** Room subscribers receive `TaskAssigned` and `TaskCompleted` lifecycle events. These events include task descriptions and completion results; raw event subscribers can also observe them. The host must control event-bus access and avoid sending secrets in task payloads. `BroadcastEventBus` is transient and bounded, so consumers must not treat it as a durable queue or audit log.

## State graph flow

Use `GraphBuilder` when the application needs conditional, cyclic, checkpointed, or parallel execution:

1. Implement `GraphNode` for one bounded unit of work.
2. Implement `GraphRouter` only when the next state depends on runtime output.
3. Add fixed edges or conditional edges and set an entry node.
4. Compile, configure step limits and a checkpointer, and invoke with an explicit JSON state shape.
5. Inspect `GraphStatus` and `pending` checkpoint state to decide whether to resume or fail.

Keep graph state serializable and small. Do not place storage credentials, private agent prompts, or authorization tokens in workflow state. Pass trusted dependencies through node structs and reconstruct callers' `AgentContext` in the host application.

For a concrete repository-development example, see [self-upgrade-workflow.md](./self-upgrade-workflow.md).

## Reasoning and world-model boundary

`LlmProvider` supports answer-oriented reasoning. `WorldModelProvider`
separately estimates how a proposed action could change supplied state.
`WorldModelSession` rejects blank actions, zero or over-limit horizons, empty
outcome lists, blank outcome descriptions, missing/blank assumptions or
uncertainties, and non-finite or out-of-range likelihoods. Call
`WorldModelSession::model_id` when recording forecast provenance.
`ModelBasedPlanningGraph` uses structured reasoning responses to propose an
action, simulate it, evaluate the forecast, and re-plan up to `max_replans`.
It returns `selected_for_review` with `host_review_required` when reasoning
retains a candidate, or `replan_limit` when the budget is exhausted. A completed
graph run is not necessarily a selected plan. Hosts own provider evaluation
and any real-world action gates.

The planning graph sends caller-supplied JSON state to both the reasoning and
world-model providers. Do not include credentials or patient-identifiable
information unless the host has appropriate authorization, privacy controls,
and providers whose handling is approved.
For healthcare research or education, use clinically validated models and
qualified oversight; this graph is not a diagnostic or treatment system and
does not provide clinical approval. Uriel does not bundle a simulator or
medical model.

## Multi-query RAG

`MultiQueryRetriever` is an opt-in wrapper that:

1. Keeps the user's original query and requests up to `max_queries - 1`
   alternatives from `QueryExpander`.
2. Removes blank and case-insensitive duplicate alternatives.
3. Embeds each query and calls the existing scope-filtered hybrid recall
   independently.
4. Fuses per-query result rankings with RRF and reports query coverage and
   expander model ID for inspection.
5. Optionally reranks a bounded candidate pool against the original query using
   a host-supplied `RerankProvider`; scores and model ID are retained in results.

`RagConfig` bounds the number of queries (maximum 16) and results (maximum
1000); each query is limited to 4096 characters. More query variants increase
provider and storage work; they do not
guarantee better retrieval. The original query and alternatives are sent to
the embedding provider and expander, so hosts should not pass sensitive text
unless those providers are approved for it. Measure recall, precision, MRR,
and latency against a representative labeled corpus before selecting
production defaults. If reranking is enabled, the reranker receives the original
query and candidate content/summaries. The maintained integration test is
[`rag.rs`](../crates/uriel-engine/tests/rag.rs).

## End-to-end reference

The [deliberation integration test](../crates/uriel-engine/tests/deliberation.rs) is the maintained executable reference for registration, room creation, private thought promotion, discussion, evidence relations, voting, consensus, and event checks.

The [conversation integration test](../crates/uriel-engine/tests/conversation.rs) demonstrates explicitly submitting human messages and stepping two provider-backed agents through a bounded room conversation.

The [crew integration test](../crates/uriel-engine/tests/crew.rs) demonstrates role/capability routing, reassignment, task completion, and room-scoped lifecycle events.

The [world-model integration test](../crates/uriel-engine/tests/world_model.rs) demonstrates provider invocation, horizon enforcement, forecast validation, and model ID access.

The [planning integration test](../crates/uriel-engine/tests/planning.rs) demonstrates a bounded plan/simulate/evaluate/re-plan cycle, exhausted re-plan behavior, and rejection of malformed reasoning output.

The [RAG integration test](../crates/uriel-engine/tests/rag.rs) demonstrates query de-duplication, the configured expansion cap, query coverage, disabled expansion, candidate-pool reranking, and reranker output validation.

The [SurrealDB integration tests](../crates/uriel-surreal/tests/mem_integration.rs) show the in-memory store setup, schema checks, recall, and scope-related behavior. Prefer these references over copying sample code into documentation.

## Provider and storage choices

- **Offline and tests:** `DeterministicEmbedder`, `RuleBasedReasoner`, and `HeuristicDecisionProvider` need no credentials or model downloads.
- **World-model simulation:** implement the `WorldModelProvider` trait for a selected simulator. Uriel provides a bounded orchestration wrapper, not a built-in or medically validated simulator.
- **Local semantic embeddings:** enable the `local-fastembed` feature. FastEmbed may download model assets when initialized; plan for network access and local disk usage during setup.
- **Hosted model APIs:** enable `uriel-providers`' `hosted-apis` feature for `AnthropicProvider`, `GeminiProvider`, and `VertexAiProvider`. Credentials are read from `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, or Google Application Default Credentials (ADC); Vertex AI also needs `GOOGLE_CLOUD_PROJECT` and optionally `GOOGLE_CLOUD_LOCATION`.
- **Provider CLIs:** `uriel-cli` can call the installed Claude Code, Gemini CLI, or Codex CLI in bounded, non-interactive modes. Each CLI retains its own authentication, configuration, and data-retention behavior.
- **Persistent embedded storage:** enable `kv-surrealkv`; use one owning process per database path.
- **Remote SurrealDB:** enable `protocol-ws` and configure a server URI and credentials through `ConnectConfig`.

The current database schema binds a database to an embedding model ID and dimension. Changing either requires a compatible database or a deliberate migration/re-embedding process; the workspace does not yet include a re-embedding utility.

## Current boundaries

- No MCP server, web UI, scheduler, or hosted control plane is included. The `uriel` CLI composes selected model APIs and provider CLIs through `LlmProvider`; it is not a general-purpose autonomous agent runtime. Antigravity remains an external integration recipe because its managed agent API executes tools; see the [CLI guide](./cli.md).
- No complete application authentication or tenant authorization layer is included.
- `ConversationalSession` invokes caller-supplied `LlmProvider` implementations for bounded, manually stepped replies; it is not an autonomous agent runtime, scheduler, or durable transcript loader.
- `Crew` routes task handoffs and records status in process memory; task state is not persisted by `MemoryStore`, and task/result event payloads are not durable. Persist/checkpoint the workflow in the host if restart recovery is required.
- Crew capability labels do not invoke tools or grant authorization. The host owns tool execution, identity, membership, and authorization checks.
- `ContextBudget` and `ContextPacket` are available, but a full context-building orchestrator is planned rather than implemented.
- Event delivery is not durable and does not provide replay.
- Graph checkpoints are in-memory until a persistent `CheckpointStore` implementation is supplied.
- Graph routing does not itself enforce application authorization or tenant isolation.

See the [README feature roadmap](../README.md#product-direction-and-feature-roadmap) for planned capabilities and the [architecture document](./architecture.md) for design rationale.
