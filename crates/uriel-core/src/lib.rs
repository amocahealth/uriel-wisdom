//! Uriel core domain model, storage/provider traits, hybrid scoring, and token budgeting.

pub mod error;
pub mod hash;
pub mod ids;
pub mod scoring;
pub mod traits;
pub mod types;

pub use error::{Result, UrielError};
pub use hash::content_hash;
pub use ids::{AgentId, DecisionId, EntityId, MemoryId, MessageId, NodeRef, RoomId, ThoughtId};
pub use scoring::{
    ContextBudget, ScoringConfig, SlotAllocation, SlotDemand, cognitive_score, estimate_tokens,
    fuse_rrf,
};
pub use traits::{
    CompletionRequest, CompletionResponse, ConflictAssessment, ContextPacket, DecisionProvider,
    EmbeddingProvider, EventBus, EventStream, LlmProvider, MemoryCandidate, MemoryStore,
    RecallFilters, RecallRequest, RecalledItem, UrielEvent, WorldModelForecast, WorldModelOutcome,
    WorldModelProvider, WorldModelRequest,
};
pub use types::{
    AgentContext, AgentRecord, AgentStatus, ConsensusPolicy, ConsensusStrategy, Contradiction,
    DecisionOutcome, DecisionRecord, DecisionStatus, DerivationTransform, GraphEdge, GraphSubgraph,
    MemoryKind, MemoryRecord, MessageKind, MessageRecord, NewAgent, NewDecision, NewMemory,
    NewMessage, NewRelation, NewRoom, NewThought, NewVote, ParticipantRole, RelationKind,
    RoomPhase, RoomRecord, SchemaMeta, ThoughtKind, ThoughtRecord, TurnPolicy, Visibility,
    VoteStance,
};
