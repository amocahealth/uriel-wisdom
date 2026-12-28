//! Conversion helpers between SurrealDB 4.x `SurrealValue` rows and `uriel-core` types.

use chrono::{DateTime, Utc};
use serde_json::Value as JsonValue;
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue, Value as DbValue};
use uriel_core::{
    AgentId, AgentRecord, AgentStatus, ConsensusPolicy, ConsensusStrategy, DecisionId,
    DecisionRecord, DecisionStatus, EntityId, MemoryId, MemoryKind, MemoryRecord, MessageId,
    MessageKind, MessageRecord, NodeRef, ParticipantRole, RelationKind, Result, RoomId, RoomPhase,
    RoomRecord, SchemaMeta, ThoughtId, ThoughtKind, ThoughtRecord, TurnPolicy, UrielError,
    Visibility, VoteStance,
};

/// Build a typed SurrealDB `RecordId` from a table name and raw key.
#[must_use]
pub fn rid(table: &'static str, key: &str) -> RecordId {
    RecordId::new(table, key)
}

/// Build a `RecordId` from a polymorphic [`NodeRef`].
#[must_use]
pub fn node_to_rid(node: &NodeRef) -> RecordId {
    match node {
        NodeRef::Thought(id) => rid(ThoughtId::TABLE, id.as_str()),
        NodeRef::Message(id) => rid(MessageId::TABLE, id.as_str()),
        NodeRef::Memory(id) => rid(MemoryId::TABLE, id.as_str()),
        NodeRef::Decision(id) => rid(DecisionId::TABLE, id.as_str()),
        NodeRef::Entity(id) => rid(EntityId::TABLE, id.as_str()),
    }
}

/// Extract string representation of a `RecordIdKey`.
#[must_use]
pub fn key_string(key: &RecordIdKey) -> String {
    match key {
        RecordIdKey::String(s) => s.clone(),
        RecordIdKey::Number(n) => n.to_string(),
        RecordIdKey::Uuid(u) => u.to_string(),
        other => format!("{other:?}"),
    }
}

/// Convert a SurrealDB `RecordId` into a polymorphic [`NodeRef`].
pub fn rid_to_node(id: &RecordId) -> Result<NodeRef> {
    let key = key_string(&id.key);
    match id.table.as_str() {
        ThoughtId::TABLE => Ok(NodeRef::Thought(ThoughtId::from_raw(key))),
        MessageId::TABLE => Ok(NodeRef::Message(MessageId::from_raw(key))),
        MemoryId::TABLE => Ok(NodeRef::Memory(MemoryId::from_raw(key))),
        DecisionId::TABLE => Ok(NodeRef::Decision(DecisionId::from_raw(key))),
        EntityId::TABLE => Ok(NodeRef::Entity(EntityId::from_raw(key))),
        other => Err(UrielError::Storage(format!(
            "unexpected graph node table: {other}"
        ))),
    }
}

pub fn json_to_db(value: JsonValue) -> DbValue {
    match value {
        JsonValue::Null => DbValue::None,
        JsonValue::Bool(b) => DbValue::Bool(b),
        JsonValue::Number(n) => {
            if let Some(i) = n.as_i64() {
                DbValue::Number(surrealdb::types::Number::Int(i))
            } else if let Some(f) = n.as_f64() {
                DbValue::Number(surrealdb::types::Number::Float(f))
            } else {
                DbValue::None
            }
        }
        JsonValue::String(s) => DbValue::String(s),
        JsonValue::Array(items) => {
            DbValue::Array(items.into_iter().map(json_to_db).collect::<Vec<_>>().into())
        }
        JsonValue::Object(map) => {
            let mut obj = surrealdb::types::Object::new();
            for (k, v) in map {
                obj.insert(k, json_to_db(v));
            }
            DbValue::Object(obj)
        }
    }
}

pub fn db_to_json(value: DbValue) -> JsonValue {
    value.into_json_value()
}

pub const fn visibility_str(v: Visibility) -> &'static str {
    match v {
        Visibility::Private => "private",
        Visibility::Room => "room",
        Visibility::Shared => "shared",
    }
}

pub fn parse_visibility(s: &str) -> Result<Visibility> {
    match s {
        "private" => Ok(Visibility::Private),
        "room" => Ok(Visibility::Room),
        "shared" => Ok(Visibility::Shared),
        other => Err(UrielError::Storage(format!("invalid visibility: {other}"))),
    }
}

pub fn parse_agent_status(s: &str) -> Result<AgentStatus> {
    match s {
        "idle" => Ok(AgentStatus::Idle),
        "thinking" => Ok(AgentStatus::Thinking),
        "discussing" => Ok(AgentStatus::Discussing),
        "offline" => Ok(AgentStatus::Offline),
        other => Err(UrielError::Storage(format!(
            "invalid agent status: {other}"
        ))),
    }
}

pub const fn role_str(r: ParticipantRole) -> &'static str {
    match r {
        ParticipantRole::Contributor => "contributor",
        ParticipantRole::Critic => "critic",
        ParticipantRole::Moderator => "moderator",
        ParticipantRole::Observer => "observer",
    }
}

pub const fn turn_policy_str(p: TurnPolicy) -> &'static str {
    match p {
        TurnPolicy::FreeForm => "free_form",
        TurnPolicy::RoundRobin => "round_robin",
        TurnPolicy::Moderated => "moderated",
        TurnPolicy::PhaseGated => "phase_gated",
    }
}

pub fn parse_turn_policy(s: &str) -> Result<TurnPolicy> {
    match s {
        "free_form" => Ok(TurnPolicy::FreeForm),
        "round_robin" => Ok(TurnPolicy::RoundRobin),
        "moderated" => Ok(TurnPolicy::Moderated),
        "phase_gated" => Ok(TurnPolicy::PhaseGated),
        other => Err(UrielError::Storage(format!("invalid turn policy: {other}"))),
    }
}

pub fn parse_room_phase(s: &str) -> Result<RoomPhase> {
    match s {
        "open" => Ok(RoomPhase::Open),
        "divergent" => Ok(RoomPhase::Divergent),
        "pitch" => Ok(RoomPhase::Pitch),
        "debate" => Ok(RoomPhase::Debate),
        "synthesis" => Ok(RoomPhase::Synthesis),
        "consensus" => Ok(RoomPhase::Consensus),
        "closed" => Ok(RoomPhase::Closed),
        "archived" => Ok(RoomPhase::Archived),
        other => Err(UrielError::Storage(format!("invalid room phase: {other}"))),
    }
}

pub const fn thought_kind_str(k: ThoughtKind) -> &'static str {
    match k {
        ThoughtKind::Hypothesis => "hypothesis",
        ThoughtKind::Observation => "observation",
        ThoughtKind::Critique => "critique",
        ThoughtKind::Plan => "plan",
        ThoughtKind::Reflection => "reflection",
        ThoughtKind::Question => "question",
    }
}

pub fn parse_thought_kind(s: &str) -> Result<ThoughtKind> {
    match s {
        "hypothesis" => Ok(ThoughtKind::Hypothesis),
        "observation" => Ok(ThoughtKind::Observation),
        "critique" => Ok(ThoughtKind::Critique),
        "plan" => Ok(ThoughtKind::Plan),
        "reflection" => Ok(ThoughtKind::Reflection),
        "question" => Ok(ThoughtKind::Question),
        other => Err(UrielError::Storage(format!(
            "invalid thought kind: {other}"
        ))),
    }
}

pub const fn message_kind_str(k: MessageKind) -> &'static str {
    match k {
        MessageKind::Statement => "statement",
        MessageKind::Proposal => "proposal",
        MessageKind::Rebuttal => "rebuttal",
        MessageKind::Synthesis => "synthesis",
        MessageKind::Question => "question",
        MessageKind::Evidence => "evidence",
        MessageKind::DecisionNotice => "decision_notice",
    }
}

pub fn parse_message_kind(s: &str) -> Result<MessageKind> {
    match s {
        "statement" => Ok(MessageKind::Statement),
        "proposal" => Ok(MessageKind::Proposal),
        "rebuttal" => Ok(MessageKind::Rebuttal),
        "synthesis" => Ok(MessageKind::Synthesis),
        "question" => Ok(MessageKind::Question),
        "evidence" => Ok(MessageKind::Evidence),
        "decision_notice" => Ok(MessageKind::DecisionNotice),
        other => Err(UrielError::Storage(format!(
            "invalid message kind: {other}"
        ))),
    }
}

pub const fn memory_kind_str(k: MemoryKind) -> &'static str {
    match k {
        MemoryKind::Episodic => "episodic",
        MemoryKind::Semantic => "semantic",
        MemoryKind::Procedural => "procedural",
        MemoryKind::Decision => "decision",
    }
}

pub fn parse_memory_kind(s: &str) -> Result<MemoryKind> {
    match s {
        "episodic" => Ok(MemoryKind::Episodic),
        "semantic" => Ok(MemoryKind::Semantic),
        "procedural" => Ok(MemoryKind::Procedural),
        "decision" => Ok(MemoryKind::Decision),
        other => Err(UrielError::Storage(format!("invalid memory kind: {other}"))),
    }
}

pub fn parse_decision_status(s: &str) -> Result<DecisionStatus> {
    match s {
        "proposed" => Ok(DecisionStatus::Proposed),
        "accepted" => Ok(DecisionStatus::Accepted),
        "rejected" => Ok(DecisionStatus::Rejected),
        "superseded" => Ok(DecisionStatus::Superseded),
        other => Err(UrielError::Storage(format!(
            "invalid decision status: {other}"
        ))),
    }
}

pub const fn relation_table(r: RelationKind) -> &'static str {
    match r {
        RelationKind::RepliesTo => "replies_to",
        RelationKind::Supports => "supports",
        RelationKind::Contradicts => "contradicts",
        RelationKind::Refines => "refines",
        RelationKind::DependsOn => "depends_on",
        RelationKind::DerivedFrom => "derived_from",
        RelationKind::Supersedes => "supersedes",
        RelationKind::Mentions => "mentions",
    }
}

pub const fn vote_stance_str(s: VoteStance) -> &'static str {
    match s {
        VoteStance::Support => "support",
        VoteStance::Oppose => "oppose",
        VoteStance::Abstain => "abstain",
        VoteStance::Conditional => "conditional",
    }
}

pub fn consensus_policy_to_db(policy: &ConsensusPolicy) -> DbValue {
    let strategy = match policy.strategy {
        ConsensusStrategy::Unanimous => "unanimous",
        ConsensusStrategy::Majority => "majority",
        ConsensusStrategy::Quorum => "quorum",
        ConsensusStrategy::Moderator => "moderator",
    };
    json_to_db(serde_json::json!({
        "strategy": strategy,
        "quorum": policy.quorum,
        "min_confidence": policy.min_confidence,
        "max_rounds": policy.max_rounds,
    }))
}

pub fn consensus_policy_from_db(value: DbValue) -> ConsensusPolicy {
    let json = db_to_json(value);
    serde_json::from_value(json).unwrap_or_default()
}

// ── Row structs derived with SurrealValue ───────────────────────────────

#[derive(Debug, SurrealValue)]
pub struct SchemaMetaRow {
    pub version: i64,
    pub embed_model: String,
    pub embed_dim: i64,
    pub applied_at: DateTime<Utc>,
}

impl From<SchemaMetaRow> for SchemaMeta {
    fn from(r: SchemaMetaRow) -> Self {
        Self {
            version: r.version.max(0) as u32,
            embed_model: r.embed_model,
            embed_dim: r.embed_dim.max(0) as usize,
            applied_at: r.applied_at,
        }
    }
}

#[derive(Debug, SurrealValue)]
pub struct AgentRow {
    pub id: RecordId,
    pub name: String,
    pub role: String,
    pub capabilities: Vec<String>,
    pub model_meta: DbValue,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<AgentRow> for AgentRecord {
    type Error = UrielError;
    fn try_from(r: AgentRow) -> Result<Self> {
        Ok(Self {
            id: AgentId::from_raw(key_string(&r.id.key)),
            name: r.name,
            role: r.role,
            capabilities: r.capabilities,
            model_meta: db_to_json(r.model_meta),
            status: parse_agent_status(&r.status)?,
            created_at: r.created_at,
        })
    }
}

#[derive(Debug, SurrealValue)]
pub struct RoomRow {
    pub id: RecordId,
    pub title: String,
    pub goal: String,
    pub visibility: String,
    pub phase: String,
    pub turn_policy: String,
    pub consensus_policy: DbValue,
    pub round: i64,
    pub next_seq: i64,
    pub active_speaker: Option<RecordId>,
    pub moderator: Option<RecordId>,
    pub created_by: RecordId,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
}

impl TryFrom<RoomRow> for RoomRecord {
    type Error = UrielError;
    fn try_from(r: RoomRow) -> Result<Self> {
        Ok(Self {
            id: RoomId::from_raw(key_string(&r.id.key)),
            title: r.title,
            goal: r.goal,
            visibility: parse_visibility(&r.visibility)?,
            phase: parse_room_phase(&r.phase)?,
            turn_policy: parse_turn_policy(&r.turn_policy)?,
            consensus_policy: consensus_policy_from_db(r.consensus_policy),
            round: r.round.max(0) as u32,
            next_seq: r.next_seq.max(0) as u64,
            active_speaker: r
                .active_speaker
                .map(|id| AgentId::from_raw(key_string(&id.key))),
            moderator: r.moderator.map(|id| AgentId::from_raw(key_string(&id.key))),
            created_by: AgentId::from_raw(key_string(&r.created_by.key)),
            created_at: r.created_at,
            updated_at: r.updated_at,
            closed_at: r.closed_at,
        })
    }
}

#[derive(Debug, SurrealValue)]
pub struct ThoughtRow {
    pub id: RecordId,
    pub author: RecordId,
    pub room: Option<RecordId>,
    pub kind: String,
    pub visibility: String,
    pub content: String,
    pub parent: Option<RecordId>,
    pub confidence: f64,
    pub tags: Vec<String>,
    pub promoted_at: Option<DateTime<Utc>>,
    pub content_hash: String,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<ThoughtRow> for ThoughtRecord {
    type Error = UrielError;
    fn try_from(r: ThoughtRow) -> Result<Self> {
        Ok(Self {
            id: ThoughtId::from_raw(key_string(&r.id.key)),
            author: AgentId::from_raw(key_string(&r.author.key)),
            room: r.room.map(|id| RoomId::from_raw(key_string(&id.key))),
            kind: parse_thought_kind(&r.kind)?,
            visibility: parse_visibility(&r.visibility)?,
            content: r.content,
            parent: r.parent.map(|id| ThoughtId::from_raw(key_string(&id.key))),
            confidence: r.confidence as f32,
            tags: r.tags,
            promoted_at: r.promoted_at,
            content_hash: r.content_hash,
            created_at: r.created_at,
        })
    }
}

#[derive(Debug, SurrealValue)]
pub struct MessageRow {
    pub id: RecordId,
    pub room: RecordId,
    pub author: RecordId,
    pub seq: i64,
    pub round: i64,
    pub kind: String,
    pub content: String,
    pub thread_root: Option<RecordId>,
    pub token_count: i64,
    pub confidence: f64,
    pub tags: Vec<String>,
    pub content_hash: String,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<MessageRow> for MessageRecord {
    type Error = UrielError;
    fn try_from(r: MessageRow) -> Result<Self> {
        Ok(Self {
            id: MessageId::from_raw(key_string(&r.id.key)),
            room: RoomId::from_raw(key_string(&r.room.key)),
            author: AgentId::from_raw(key_string(&r.author.key)),
            seq: r.seq.max(0) as u64,
            round: r.round.max(0) as u32,
            kind: parse_message_kind(&r.kind)?,
            content: r.content,
            thread_root: r
                .thread_root
                .map(|id| MessageId::from_raw(key_string(&id.key))),
            token_count: r.token_count.max(0) as usize,
            confidence: r.confidence as f32,
            tags: r.tags,
            content_hash: r.content_hash,
            created_at: r.created_at,
        })
    }
}

#[derive(Debug, SurrealValue)]
pub struct MemoryRow {
    pub id: RecordId,
    pub kind: String,
    pub scope: String,
    pub owner: Option<RecordId>,
    pub room: Option<RecordId>,
    pub content: String,
    pub summary: Option<String>,
    pub importance: f64,
    pub confidence: f64,
    pub access_count: i64,
    pub last_accessed: Option<DateTime<Utc>>,
    pub valid_from: DateTime<Utc>,
    pub valid_until: Option<DateTime<Utc>>,
    pub superseded_by: Option<RecordId>,
    pub tags: Vec<String>,
    pub metadata: DbValue,
    pub content_hash: String,
    pub created_at: DateTime<Utc>,
}

impl TryFrom<MemoryRow> for MemoryRecord {
    type Error = UrielError;
    fn try_from(r: MemoryRow) -> Result<Self> {
        Ok(Self {
            id: MemoryId::from_raw(key_string(&r.id.key)),
            kind: parse_memory_kind(&r.kind)?,
            scope: parse_visibility(&r.scope)?,
            owner: r.owner.map(|id| AgentId::from_raw(key_string(&id.key))),
            room: r.room.map(|id| RoomId::from_raw(key_string(&id.key))),
            content: r.content,
            summary: r.summary,
            importance: r.importance as f32,
            confidence: r.confidence as f32,
            access_count: r.access_count.max(0) as u64,
            last_accessed: r.last_accessed,
            valid_from: r.valid_from,
            valid_until: r.valid_until,
            superseded_by: r
                .superseded_by
                .map(|id| MemoryId::from_raw(key_string(&id.key))),
            tags: r.tags,
            metadata: db_to_json(r.metadata),
            content_hash: r.content_hash,
            created_at: r.created_at,
        })
    }
}

#[derive(Debug, SurrealValue)]
pub struct DecisionRow {
    pub id: RecordId,
    pub room: RecordId,
    pub version: i64,
    pub title: String,
    pub summary: String,
    pub rationale: String,
    pub status: String,
    pub confidence: f64,
    pub consensus_score: Option<f64>,
    pub proposed_by: RecordId,
    pub superseded_by: Option<RecordId>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

impl TryFrom<DecisionRow> for DecisionRecord {
    type Error = UrielError;
    fn try_from(r: DecisionRow) -> Result<Self> {
        Ok(Self {
            id: DecisionId::from_raw(key_string(&r.id.key)),
            room: RoomId::from_raw(key_string(&r.room.key)),
            version: r.version.max(1) as u32,
            title: r.title,
            summary: r.summary,
            rationale: r.rationale,
            status: parse_decision_status(&r.status)?,
            confidence: r.confidence as f32,
            consensus_score: r.consensus_score.map(|v| v as f32),
            proposed_by: AgentId::from_raw(key_string(&r.proposed_by.key)),
            superseded_by: r
                .superseded_by
                .map(|id| DecisionId::from_raw(key_string(&id.key))),
            created_at: r.created_at,
            resolved_at: r.resolved_at,
        })
    }
}

#[derive(Debug, SurrealValue)]
pub struct IdRow {
    pub id: RecordId,
}

#[derive(Debug, SurrealValue)]
pub struct EdgeRow {
    #[surreal(rename = "in")]
    pub in_node: RecordId,
    #[surreal(rename = "out")]
    pub out_node: RecordId,
    pub weight: Option<f64>,
    pub severity: Option<f64>,
    pub rationale: Option<String>,
    pub author: Option<RecordId>,
    pub resolved_by: Option<RecordId>,
    pub created_at: Option<DateTime<Utc>>,
}

#[derive(Debug, SurrealValue)]
pub struct SeqRow {
    pub next_seq: i64,
}
