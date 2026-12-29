//! Async trait boundaries implemented by `uriel-surreal` and `uriel-providers`.

use std::pin::Pin;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use futures_core::Stream;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::Result;
use crate::ids::{AgentId, DecisionId, MemoryId, MessageId, NodeRef, RoomId, ThoughtId};
use crate::scoring::ScoringConfig;
use crate::types::{
    AgentContext, AgentRecord, Contradiction, DecisionOutcome, DecisionRecord, GraphSubgraph,
    MemoryKind, MemoryRecord, MessageKind, MessageRecord, NewAgent, NewDecision, NewMemory,
    NewMessage, NewRelation, NewRoom, NewThought, NewVote, ParticipantRole, RelationKind,
    RoomPhase, RoomRecord, ThoughtRecord, VoteStance,
};

/// Optional filters narrowing hybrid recall before fusion and reranking.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RecallFilters {
    pub kinds: Vec<MemoryKind>,
    pub tags: Vec<String>,
    pub include_superseded: bool,
    pub include_expired: bool,
}

/// Request executed by `MemoryStore::recall`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecallRequest {
    pub ctx: AgentContext,
    pub query_text: String,
    pub query_embedding: Option<Vec<f32>>,
    pub limit: usize,
    pub filters: RecallFilters,
    pub scoring: ScoringConfig,
}

/// Single scored result returned from hybrid recall.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecalledItem {
    pub memory: MemoryRecord,
    pub rrf_score: f32,
    pub final_score: f32,
    pub support_degree: usize,
    pub contradiction_severity: f32,
}

/// Token-budgeted context assembly returned to agents.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ContextPacket {
    pub room: Option<RoomRecord>,
    pub recent_messages: Vec<MessageRecord>,
    pub decisions: Vec<DecisionRecord>,
    pub memories: Vec<RecalledItem>,
    pub contradictions: Vec<Contradiction>,
    pub scratchpad: Vec<ThoughtRecord>,
    pub estimated_tokens: usize,
}

/// Storage abstraction implemented by `uriel-surreal`.
#[async_trait]
pub trait MemoryStore: Send + Sync {
    async fn register_agent(&self, agent: NewAgent) -> Result<AgentRecord>;
    async fn create_room(&self, room: NewRoom) -> Result<RoomRecord>;
    async fn join_room(&self, room: &RoomId, agent: &AgentId, role: ParticipantRole) -> Result<()>;

    async fn record_thought(&self, thought: NewThought) -> Result<ThoughtRecord>;
    async fn promote_thought(
        &self,
        thought: &ThoughtId,
        room: &RoomId,
        kind: MessageKind,
    ) -> Result<MessageRecord>;

    async fn post_message(&self, msg: NewMessage) -> Result<MessageRecord>;
    async fn add_relation(&self, edge: NewRelation) -> Result<()>;
    async fn transition_phase(
        &self,
        room: &RoomId,
        expected: RoomPhase,
        next: RoomPhase,
    ) -> Result<RoomRecord>;

    async fn propose_decision(&self, decision: NewDecision) -> Result<DecisionRecord>;
    async fn cast_vote(&self, vote: NewVote) -> Result<()>;
    async fn resolve_decision(
        &self,
        decision: &DecisionId,
        outcome: DecisionOutcome,
    ) -> Result<DecisionRecord>;

    async fn upsert_memory(&self, memory: NewMemory) -> Result<MemoryRecord>;
    async fn supersede_memory(
        &self,
        old: &MemoryId,
        new: NewMemory,
        reason: &str,
    ) -> Result<MemoryRecord>;
    async fn recall(&self, req: RecallRequest) -> Result<Vec<RecalledItem>>;
    async fn expand_graph(&self, seeds: &[NodeRef], hops: u8) -> Result<GraphSubgraph>;
    async fn list_contradictions(
        &self,
        ctx: &AgentContext,
        nodes: &[NodeRef],
    ) -> Result<Vec<Contradiction>>;
}

/// Pluggable embedding provider (local `mxbai-embed-large-v1`, Qwen3, Gemini, or hash fallback).
#[async_trait]
pub trait EmbeddingProvider: Send + Sync {
    fn model_id(&self) -> &str;
    fn dimension(&self) -> usize;
    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

/// Prompt request for `LlmProvider`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionRequest {
    pub system: Option<String>,
    pub prompt: String,
    pub json_schema: Option<Value>,
    pub max_output_tokens: Option<usize>,
    pub temperature: Option<f32>,
}

/// Prompt response from `LlmProvider`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionResponse {
    pub text: String,
    pub model: String,
}

/// Candidate memory distilled from discussion transcripts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryCandidate {
    pub kind: MemoryKind,
    pub content: String,
    pub summary: Option<String>,
    pub importance: f32,
    pub confidence: f32,
    pub tags: Vec<String>,
    pub sources: Vec<NodeRef>,
}

/// Pluggable generation/extraction provider (Gemini `gemini-4-hydrogen` / `carbon` or offline fallback).
#[async_trait]
pub trait LlmProvider: Send + Sync {
    fn model_id(&self) -> &str;
    async fn complete(&self, req: CompletionRequest) -> Result<CompletionResponse>;
    async fn extract_memories(&self, transcript: &[MessageRecord]) -> Result<Vec<MemoryCandidate>>;
}

/// Calibrated conflict assessment (backed by `gemini-decision-1` remotely or heuristic offline).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictAssessment {
    pub contradicts: bool,
    pub probability: f32,
    pub rationale: Option<String>,
}

/// Separate decision trait so zero-output-token classifiers (`gemini-decision-1`) plug in cleanly.
#[async_trait]
pub trait DecisionProvider: Send + Sync {
    async fn check_conflict(&self, a: &str, b: &str) -> Result<ConflictAssessment>;
}

/// Proposed action evaluated against a caller-supplied snapshot by a world model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldModelRequest {
    pub current_state: Value,
    pub action: String,
    pub horizon_steps: u32,
}

/// One possible outcome of a simulated action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldModelOutcome {
    pub description: String,
    /// Optional likelihood estimate; providers should omit it when uncalibrated.
    pub likelihood: Option<f32>,
}

/// Forecast returned by a world-model provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldModelForecast {
    pub predicted_state: Value,
    pub outcomes: Vec<WorldModelOutcome>,
    pub assumptions: Vec<String>,
    pub uncertainties: Vec<String>,
}

/// Provider-neutral action simulator, separate from answer-oriented reasoning.
#[async_trait]
pub trait WorldModelProvider: Send + Sync {
    fn model_id(&self) -> &str;
    async fn simulate(&self, request: WorldModelRequest) -> Result<WorldModelForecast>;
}

/// Typed lifecycle events emitted by room operations and workflow coordination.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UrielEvent {
    RoomPhaseChanged {
        room: RoomId,
        from: RoomPhase,
        to: RoomPhase,
        round: u32,
        at: DateTime<Utc>,
    },
    MessagePosted {
        room: RoomId,
        message_id: MessageId,
        author: AgentId,
        seq: u64,
        kind: MessageKind,
    },
    EdgeAdded {
        relation: RelationKind,
        from: NodeRef,
        to: NodeRef,
        author: Option<AgentId>,
    },
    DecisionProposed {
        room: RoomId,
        decision_id: DecisionId,
        version: u32,
    },
    VoteCast {
        room: RoomId,
        target: NodeRef,
        agent: AgentId,
        stance: VoteStance,
    },
    DecisionResolved {
        room: RoomId,
        decision_id: DecisionId,
        status: DecisionOutcome,
        consensus_score: f32,
    },
    TaskAssigned {
        room: RoomId,
        task_id: String,
        description: String,
        required_role: ParticipantRole,
        required_capabilities: Vec<String>,
        assigned_by: AgentId,
        assigned_to: AgentId,
        previous_assignee: Option<AgentId>,
        at: DateTime<Utc>,
    },
    TaskCompleted {
        room: RoomId,
        task_id: String,
        completed_by: AgentId,
        result: String,
        at: DateTime<Utc>,
    },
    MemoryConsolidated {
        room: Option<RoomId>,
        memory_ids: Vec<MemoryId>,
    },
}

pub type EventStream = Pin<Box<dyn Stream<Item = Result<UrielEvent>> + Send>>;

/// Real-time event bus (`broadcast` embedded, `LIVE SELECT` remote).
///
/// Store-backed operations publish after commit. Workflow events may be
/// transient and are not a durable queue or authorization boundary.
#[async_trait]
pub trait EventBus: Send + Sync {
    async fn subscribe_room(&self, room: &RoomId) -> Result<EventStream>;
    async fn publish(&self, event: UrielEvent) -> Result<()>;
}
