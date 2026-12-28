//! Core domain records, enums, state transitions, and schema guard helpers.

use std::fmt;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Result, UrielError};
use crate::ids::{AgentId, DecisionId, MemoryId, MessageId, NodeRef, RoomId, ThoughtId};

/// Visibility tier enforced before ranking and graph expansion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Visibility {
    Private,
    #[default]
    Room,
    Shared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AgentStatus {
    #[default]
    Idle,
    Thinking,
    Discussing,
    Offline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantRole {
    #[default]
    Contributor,
    Critic,
    Moderator,
    Observer,
}

/// Lifecycle state machine for a shared discussion room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum RoomPhase {
    #[default]
    Open,
    Divergent,
    Pitch,
    Debate,
    Synthesis,
    Consensus,
    Closed,
    Archived,
}

impl RoomPhase {
    /// Enforce valid transitions defined in the Uriel architecture specification.
    #[must_use]
    pub const fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Open, Self::Divergent)
                | (Self::Divergent, Self::Pitch)
                | (Self::Pitch, Self::Debate)
                | (Self::Debate, Self::Debate | Self::Synthesis)
                | (Self::Synthesis, Self::Consensus)
                | (Self::Consensus, Self::Debate | Self::Closed)
                | (Self::Closed, Self::Archived)
        )
    }

    pub fn validate_transition(self, next: Self) -> Result<()> {
        if self.can_transition_to(next) {
            Ok(())
        } else {
            Err(UrielError::InvalidTransition {
                from: self.to_string(),
                to: next.to_string(),
            })
        }
    }
}

impl fmt::Display for RoomPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Open => "open",
            Self::Divergent => "divergent",
            Self::Pitch => "pitch",
            Self::Debate => "debate",
            Self::Synthesis => "synthesis",
            Self::Consensus => "consensus",
            Self::Closed => "closed",
            Self::Archived => "archived",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TurnPolicy {
    FreeForm,
    RoundRobin,
    Moderated,
    #[default]
    PhaseGated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ConsensusStrategy {
    Unanimous,
    #[default]
    Majority,
    Quorum,
    Moderator,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsensusPolicy {
    pub strategy: ConsensusStrategy,
    pub quorum: u32,
    pub min_confidence: f32,
    pub max_rounds: u32,
}

impl Default for ConsensusPolicy {
    fn default() -> Self {
        Self {
            strategy: ConsensusStrategy::Majority,
            quorum: 2,
            min_confidence: 0.65,
            max_rounds: 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThoughtKind {
    Hypothesis,
    Observation,
    Critique,
    Plan,
    Reflection,
    Question,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    Statement,
    Proposal,
    Rebuttal,
    Synthesis,
    Question,
    Evidence,
    DecisionNotice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    Episodic,
    Semantic,
    Procedural,
    Decision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DecisionStatus {
    #[default]
    Proposed,
    Accepted,
    Rejected,
    Superseded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionOutcome {
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    RepliesTo,
    Supports,
    Contradicts,
    Refines,
    DependsOn,
    DerivedFrom,
    Supersedes,
    Mentions,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DerivationTransform {
    Promotion,
    Synthesis,
    Reflection,
    Consolidation,
    Revision,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoteStance {
    Support,
    Oppose,
    Abstain,
    Conditional,
}

/// Caller scope enforced on every store operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentContext {
    pub agent_id: AgentId,
    pub active_rooms: Vec<RoomId>,
    pub roles: Vec<String>,
}

impl AgentContext {
    #[must_use]
    pub fn new(agent_id: AgentId) -> Self {
        Self {
            agent_id,
            active_rooms: Vec::new(),
            roles: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_rooms(mut self, rooms: impl IntoIterator<Item = RoomId>) -> Self {
        self.active_rooms = rooms.into_iter().collect();
        self
    }
}

/// Stored metadata guard enforcing both `embed_model` and `embed_dim` compatibility.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaMeta {
    pub version: u32,
    pub embed_model: String,
    pub embed_dim: usize,
    pub applied_at: DateTime<Utc>,
}

impl SchemaMeta {
    pub fn verify_compatibility(
        &self,
        expected_version: u32,
        provider_model: &str,
        provider_dim: usize,
    ) -> Result<()> {
        if self.version != expected_version {
            return Err(UrielError::SchemaMismatch {
                database: self.version,
                expected: expected_version,
            });
        }
        if self.embed_model != provider_model || self.embed_dim != provider_dim {
            return Err(UrielError::EmbeddingMismatch {
                expected_model: self.embed_model.clone(),
                expected_dim: self.embed_dim,
                actual_model: provider_model.to_owned(),
                actual_dim: provider_dim,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAgent {
    pub id: Option<AgentId>,
    pub name: String,
    pub role: String,
    pub capabilities: Vec<String>,
    pub model_meta: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentRecord {
    pub id: AgentId,
    pub name: String,
    pub role: String,
    pub capabilities: Vec<String>,
    pub model_meta: Value,
    pub status: AgentStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewRoom {
    pub title: String,
    pub goal: String,
    pub visibility: Visibility,
    pub turn_policy: TurnPolicy,
    pub consensus_policy: ConsensusPolicy,
    pub moderator: Option<AgentId>,
    pub created_by: AgentId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomRecord {
    pub id: RoomId,
    pub title: String,
    pub goal: String,
    pub visibility: Visibility,
    pub phase: RoomPhase,
    pub turn_policy: TurnPolicy,
    pub consensus_policy: ConsensusPolicy,
    pub round: u32,
    pub next_seq: u64,
    pub active_speaker: Option<AgentId>,
    pub moderator: Option<AgentId>,
    pub created_by: AgentId,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewThought {
    pub author: AgentId,
    pub room: Option<RoomId>,
    pub kind: ThoughtKind,
    pub visibility: Visibility,
    pub content: String,
    pub parent: Option<ThoughtId>,
    pub confidence: f32,
    pub tags: Vec<String>,
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThoughtRecord {
    pub id: ThoughtId,
    pub author: AgentId,
    pub room: Option<RoomId>,
    pub kind: ThoughtKind,
    pub visibility: Visibility,
    pub content: String,
    pub parent: Option<ThoughtId>,
    pub confidence: f32,
    pub tags: Vec<String>,
    pub promoted_at: Option<DateTime<Utc>>,
    pub content_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMessage {
    pub room: RoomId,
    pub author: AgentId,
    pub round: u32,
    pub kind: MessageKind,
    pub content: String,
    pub thread_root: Option<MessageId>,
    pub confidence: f32,
    pub tags: Vec<String>,
    pub embedding: Option<Vec<f32>>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MessageRecord {
    pub id: MessageId,
    pub room: RoomId,
    pub author: AgentId,
    pub seq: u64,
    pub round: u32,
    pub kind: MessageKind,
    pub content: String,
    pub thread_root: Option<MessageId>,
    pub token_count: usize,
    pub confidence: f32,
    pub tags: Vec<String>,
    pub content_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMemory {
    pub kind: MemoryKind,
    pub scope: Visibility,
    pub owner: Option<AgentId>,
    pub room: Option<RoomId>,
    pub content: String,
    pub summary: Option<String>,
    pub importance: f32,
    pub confidence: f32,
    pub valid_until: Option<DateTime<Utc>>,
    pub tags: Vec<String>,
    pub metadata: Value,
    pub embedding: Option<Vec<f32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryRecord {
    pub id: MemoryId,
    pub kind: MemoryKind,
    pub scope: Visibility,
    pub owner: Option<AgentId>,
    pub room: Option<RoomId>,
    pub content: String,
    pub summary: Option<String>,
    pub importance: f32,
    pub confidence: f32,
    pub access_count: u64,
    pub last_accessed: Option<DateTime<Utc>>,
    pub valid_from: DateTime<Utc>,
    pub valid_until: Option<DateTime<Utc>>,
    pub superseded_by: Option<MemoryId>,
    pub tags: Vec<String>,
    pub metadata: Value,
    pub content_hash: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewDecision {
    pub room: RoomId,
    pub title: String,
    pub summary: String,
    pub rationale: String,
    pub confidence: f32,
    pub proposed_by: AgentId,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionRecord {
    pub id: DecisionId,
    pub room: RoomId,
    pub version: u32,
    pub title: String,
    pub summary: String,
    pub rationale: String,
    pub status: DecisionStatus,
    pub confidence: f32,
    pub consensus_score: Option<f32>,
    pub proposed_by: AgentId,
    pub superseded_by: Option<DecisionId>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewRelation {
    pub relation: RelationKind,
    pub from: NodeRef,
    pub to: NodeRef,
    pub author: Option<AgentId>,
    pub weight: Option<f32>,
    pub severity: Option<f32>,
    pub rationale: Option<String>,
    pub transform: Option<DerivationTransform>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewVote {
    pub agent: AgentId,
    pub target: NodeRef,
    pub stance: VoteStance,
    pub weight: f32,
    pub rationale: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contradiction {
    pub from: NodeRef,
    pub to: NodeRef,
    pub severity: f32,
    pub rationale: Option<String>,
    pub author: Option<AgentId>,
    pub resolved_by: Option<NodeRef>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GraphEdge {
    pub relation: RelationKind,
    pub from: NodeRef,
    pub to: NodeRef,
    pub weight: f32,
    pub rationale: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GraphSubgraph {
    pub nodes: Vec<NodeRef>,
    pub edges: Vec<GraphEdge>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_phase_state_machine() {
        assert!(RoomPhase::Open.can_transition_to(RoomPhase::Divergent));
        assert!(RoomPhase::Divergent.can_transition_to(RoomPhase::Pitch));
        assert!(RoomPhase::Pitch.can_transition_to(RoomPhase::Debate));
        assert!(RoomPhase::Debate.can_transition_to(RoomPhase::Debate));
        assert!(RoomPhase::Debate.can_transition_to(RoomPhase::Synthesis));
        assert!(RoomPhase::Synthesis.can_transition_to(RoomPhase::Consensus));
        assert!(RoomPhase::Consensus.can_transition_to(RoomPhase::Debate));
        assert!(RoomPhase::Consensus.can_transition_to(RoomPhase::Closed));
        assert!(RoomPhase::Closed.can_transition_to(RoomPhase::Archived));

        assert!(!RoomPhase::Open.can_transition_to(RoomPhase::Closed));
        assert!(!RoomPhase::Archived.can_transition_to(RoomPhase::Open));
        assert!(
            RoomPhase::Open
                .validate_transition(RoomPhase::Consensus)
                .is_err()
        );
    }

    #[test]
    fn schema_meta_checks_both_model_and_dim() {
        let meta = SchemaMeta {
            version: 1,
            embed_model: "mixedbread-ai/mxbai-embed-large-v1".into(),
            embed_dim: 1024,
            applied_at: Utc::now(),
        };
        assert!(
            meta.verify_compatibility(1, "mixedbread-ai/mxbai-embed-large-v1", 1024)
                .is_ok()
        );
        assert!(matches!(
            meta.verify_compatibility(1, "Qwen/Qwen3-Embedding-0.6B", 1024),
            Err(UrielError::EmbeddingMismatch { .. })
        ));
        assert!(matches!(
            meta.verify_compatibility(1, "mixedbread-ai/mxbai-embed-large-v1", 1536),
            Err(UrielError::EmbeddingMismatch { .. })
        ));
        assert!(matches!(
            meta.verify_compatibility(2, "mixedbread-ai/mxbai-embed-large-v1", 1024),
            Err(UrielError::SchemaMismatch { .. })
        ));
    }
}
