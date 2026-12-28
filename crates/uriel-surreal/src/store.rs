//! `SurrealStore` — SurrealDB 4.x implementation of [`uriel_core::MemoryStore`].

use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use chrono::Utc;
use surrealdb::Surreal;
use surrealdb::engine::any::{Any, connect};
use surrealdb::opt::auth::Root;
use surrealdb::types::RecordId;
use uriel_core::{
    AgentContext, AgentId, AgentRecord, Contradiction, DecisionId, DecisionOutcome, DecisionRecord,
    DecisionStatus, DerivationTransform, GraphEdge, GraphSubgraph, MemoryId, MemoryRecord,
    MemoryStore, MessageId, MessageKind, MessageRecord, NewAgent, NewDecision, NewMemory,
    NewMessage, NewRelation, NewRoom, NewThought, NewVote, NodeRef, ParticipantRole, RecallRequest,
    RecalledItem, RelationKind, Result, RoomId, RoomPhase, RoomRecord, SchemaMeta, ThoughtId,
    ThoughtRecord, UrielError, cognitive_score, content_hash, estimate_tokens, fuse_rrf,
};

use crate::convert::{
    AgentRow, DecisionRow, EdgeRow, IdRow, MemoryRow, MessageRow, RoomRow, SeqRow, ThoughtRow,
    consensus_policy_to_db, json_to_db, key_string, memory_kind_str, message_kind_str, node_to_rid,
    relation_table, rid, rid_to_node, role_str, thought_kind_str, turn_policy_str, visibility_str,
    vote_stance_str,
};
use crate::migrate::ensure_schema;

/// Optional root credentials for remote `ws://` SurrealDB servers.
#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub username: String,
    pub password: String,
}

/// Connection configuration supporting `mem://`, `surrealkv://path`, and `ws://host:port`.
#[derive(Debug, Clone)]
pub struct ConnectConfig {
    pub uri: String,
    pub namespace: String,
    pub database: String,
    pub auth: Option<AuthConfig>,
    pub embed_model: String,
    pub embed_dim: usize,
}

impl ConnectConfig {
    /// Quick configuration for ephemeral in-memory testing (`mem://`).
    #[must_use]
    pub fn memory(embed_model: impl Into<String>, embed_dim: usize) -> Self {
        Self {
            uri: "mem://".into(),
            namespace: "uriel".into(),
            database: "test".into(),
            auth: None,
            embed_model: embed_model.into(),
            embed_dim,
        }
    }
}

/// SurrealDB 4.x backing store for Uriel.
#[derive(Clone)]
pub struct SurrealStore {
    db: Surreal<Any>,
    schema_meta: SchemaMeta,
}

impl SurrealStore {
    /// Connect to SurrealDB, select namespace/database, run migrations, and verify `schema_meta`.
    pub async fn connect(cfg: ConnectConfig) -> Result<Self> {
        let db = connect(&cfg.uri)
            .await
            .map_err(|e| UrielError::Storage(format!("failed connecting to {}: {e}", cfg.uri)))?;

        if let Some(auth) = cfg.auth {
            db.signin(Root {
                username: auth.username,
                password: auth.password,
            })
            .await
            .map_err(|e| UrielError::Storage(format!("authentication failed: {e}")))?;
        }

        db.use_ns(&cfg.namespace)
            .use_db(&cfg.database)
            .await
            .map_err(|e| UrielError::Storage(format!("failed selecting ns/db: {e}")))?;

        let schema_meta = match ensure_schema(&db, &cfg.embed_model, cfg.embed_dim).await {
            Ok(meta) => meta,
            Err(err) => {
                let _ = db.shutdown().await;
                return Err(err);
            }
        };
        Ok(Self { db, schema_meta })
    }

    /// Borrow the underlying SurrealDB handle (used in M2 for `LIVE SELECT`).
    #[must_use]
    pub fn db(&self) -> &Surreal<Any> {
        &self.db
    }

    /// Active schema & embedding contract metadata.
    #[must_use]
    pub fn schema_meta(&self) -> &SchemaMeta {
        &self.schema_meta
    }

    /// Gracefully shut down the underlying SurrealDB connection / embedded engine,
    /// flushing SurrealKV writes and releasing the on-disk `LOCK` file.
    pub async fn shutdown(&self) -> Result<()> {
        self.db
            .shutdown()
            .await
            .map_err(|e| Self::map_err("shutdown", e))
    }

    fn map_err(ctx: &str, e: impl std::fmt::Display) -> UrielError {
        UrielError::Storage(format!("{ctx}: {e}"))
    }

    fn validate_embedding(&self, emb: &Option<Vec<f32>>) -> Result<()> {
        if let Some(v) = emb
            && v.len() != self.schema_meta.embed_dim
        {
            return Err(UrielError::EmbeddingMismatch {
                expected_model: self.schema_meta.embed_model.clone(),
                expected_dim: self.schema_meta.embed_dim,
                actual_model: "caller-provided-vector".into(),
                actual_dim: v.len(),
            });
        }
        Ok(())
    }

    async fn allocate_seq(&self, room_rid: &RecordId) -> Result<u64> {
        let mut resp = self
            .db
            .query("UPDATE $room SET next_seq += 1, updated_at = time::now() RETURN AFTER")
            .bind(("room", room_rid.clone()))
            .await
            .map_err(|e| Self::map_err("allocate_seq", e))?;
        let rows: Vec<SeqRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("allocate_seq take", e))?;
        rows.into_iter()
            .next()
            .map(|r| r.next_seq.max(1) as u64)
            .ok_or_else(|| UrielError::NotFound {
                entity: "room",
                id: key_string(&room_rid.key),
            })
    }

    async fn fetch_room_phase(&self, room: &RoomId) -> Result<RoomPhase> {
        let mut resp = self
            .db
            .query("SELECT * FROM $room")
            .bind(("room", rid(RoomId::TABLE, room.as_str())))
            .await
            .map_err(|e| Self::map_err("fetch_room_phase", e))?;
        let rows: Vec<RoomRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("fetch_room_phase take", e))?;
        let room_rec: RoomRecord = rows
            .into_iter()
            .next()
            .ok_or_else(|| UrielError::NotFound {
                entity: "room",
                id: room.to_string(),
            })?
            .try_into()?;
        Ok(room_rec.phase)
    }

    async fn count_support_and_contra(&self, node: &NodeRef) -> Result<(usize, f32)> {
        let target = node_to_rid(node);
        let mut sup_resp = self
            .db
            .query("SELECT in, out, weight, severity, rationale, author, resolved_by, created_at FROM supports WHERE out = $target")
            .bind(("target", target.clone()))
            .await
            .map_err(|e| Self::map_err("count_supports", e))?;
        let supports: Vec<EdgeRow> = sup_resp
            .take(0)
            .map_err(|e| Self::map_err("count_supports take", e))?;

        let mut con_resp = self
            .db
            .query("SELECT in, out, weight, severity, rationale, author, resolved_by, created_at FROM contradicts WHERE (out = $target OR in = $target) AND resolved_by IS NONE")
            .bind(("target", target))
            .await
            .map_err(|e| Self::map_err("count_contradicts", e))?;
        let contras: Vec<EdgeRow> = con_resp
            .take(0)
            .map_err(|e| Self::map_err("count_contradicts take", e))?;

        let max_severity = contras
            .into_iter()
            .filter_map(|e| e.severity.map(|s| s as f32))
            .fold(0.0f32, f32::max);

        Ok((supports.len(), max_severity))
    }

    async fn is_node_visible(&self, ctx: &AgentContext, node: &NodeRef) -> Result<bool> {
        let agent_rid = rid(AgentId::TABLE, ctx.agent_id.as_str());
        let room_rids: Vec<RecordId> = ctx
            .active_rooms
            .iter()
            .map(|r| rid(RoomId::TABLE, r.as_str()))
            .collect();
        let node_rid = node_to_rid(node);

        let query = match node {
            NodeRef::Thought(_) => {
                "SELECT id FROM $id WHERE visibility = 'shared' OR author = $agent OR (visibility = 'room' AND room IN $rooms) LIMIT 1"
            }
            NodeRef::Message(_) => "SELECT id FROM $id WHERE room IN $rooms LIMIT 1",
            NodeRef::Memory(_) => {
                "SELECT id FROM $id WHERE scope = 'shared' OR (scope = 'private' AND owner = $agent) OR (scope = 'room' AND room IN $rooms) LIMIT 1"
            }
            NodeRef::Decision(_) => "SELECT id FROM $id WHERE room IN $rooms LIMIT 1",
            NodeRef::Entity(_) => return Ok(true),
        };

        let mut resp = self
            .db
            .query(query)
            .bind(("id", node_rid))
            .bind(("agent", agent_rid))
            .bind(("rooms", room_rids))
            .await
            .map_err(|e| Self::map_err("is_node_visible", e))?;
        let found: Vec<IdRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("is_node_visible take", e))?;
        Ok(!found.is_empty())
    }
}

#[async_trait]
impl MemoryStore for SurrealStore {
    async fn register_agent(&self, agent: NewAgent) -> Result<AgentRecord> {
        let id = agent.id.unwrap_or_default();
        let agent_rid = rid(AgentId::TABLE, id.as_str());
        let mut resp = self
            .db
            .query(
                "UPSERT $id CONTENT { name: $name, role: $role, capabilities: $caps, model_meta: $meta, status: 'idle', created_at: time::now() }",
            )
            .bind(("id", agent_rid))
            .bind(("name", agent.name))
            .bind(("role", agent.role))
            .bind(("caps", agent.capabilities))
            .bind(("meta", json_to_db(agent.model_meta)))
            .await
            .map_err(|e| Self::map_err("register_agent", e))?;

        let rows: Vec<AgentRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("register_agent take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| UrielError::Storage("register_agent returned no record".into()))?
            .try_into()
    }

    async fn create_room(&self, room: NewRoom) -> Result<RoomRecord> {
        let room_id = RoomId::new();
        let room_rid = rid(RoomId::TABLE, room_id.as_str());
        let creator_rid = rid(AgentId::TABLE, room.created_by.as_str());
        let moderator_rid = room
            .moderator
            .as_ref()
            .map(|id| rid(AgentId::TABLE, id.as_str()));

        let resp = self
            .db
            .query(
                r#"
                BEGIN TRANSACTION;
                CREATE $room_id CONTENT {
                    title: $title,
                    goal: $goal,
                    visibility: $visibility,
                    phase: 'open',
                    turn_policy: $turn_policy,
                    consensus_policy: $consensus_policy,
                    round: 0,
                    next_seq: 0,
                    moderator: $moderator,
                    created_by: $creator,
                    created_at: time::now(),
                    updated_at: time::now()
                };
                RELATE $creator -> participates_in -> $room_id CONTENT {
                    role: $creator_role,
                    joined_at: time::now(),
                    last_read_seq: 0
                };
                COMMIT TRANSACTION;
                SELECT * FROM $room_id;
                "#,
            )
            .bind(("room_id", room_rid))
            .bind(("title", room.title))
            .bind(("goal", room.goal))
            .bind(("visibility", visibility_str(room.visibility)))
            .bind(("turn_policy", turn_policy_str(room.turn_policy)))
            .bind((
                "consensus_policy",
                consensus_policy_to_db(&room.consensus_policy),
            ))
            .bind(("moderator", moderator_rid))
            .bind(("creator", creator_rid))
            .bind((
                "creator_role",
                if room.moderator.as_ref() == Some(&room.created_by) {
                    role_str(ParticipantRole::Moderator)
                } else {
                    role_str(ParticipantRole::Contributor)
                },
            ))
            .await
            .map_err(|e| Self::map_err("create_room", e))?;

        let mut resp = resp
            .check()
            .map_err(|e| Self::map_err("create_room check", e))?;
        let rows: Vec<RoomRow> = resp
            .take(4)
            .map_err(|e| Self::map_err("create_room take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| UrielError::Storage("create_room returned no record".into()))?
            .try_into()
    }

    async fn join_room(&self, room: &RoomId, agent: &AgentId, role: ParticipantRole) -> Result<()> {
        let mut resp = self
            .db
            .query(
                "RELATE $agent -> participates_in -> $room CONTENT { role: $role, joined_at: time::now(), last_read_seq: 0 }",
            )
            .bind(("agent", rid(AgentId::TABLE, agent.as_str())))
            .bind(("room", rid(RoomId::TABLE, room.as_str())))
            .bind(("role", role_str(role)))
            .await
            .map_err(|e| Self::map_err("join_room", e))?;
        let _ = resp.take::<Option<IdRow>>(0);
        Ok(())
    }

    async fn record_thought(&self, thought: NewThought) -> Result<ThoughtRecord> {
        self.validate_embedding(&thought.embedding)?;
        let id = ThoughtId::new();
        let thought_rid = rid(ThoughtId::TABLE, id.as_str());
        let author_rid = rid(AgentId::TABLE, thought.author.as_str());
        let room_rid = thought
            .room
            .as_ref()
            .map(|r| rid(RoomId::TABLE, r.as_str()));
        let parent_rid = thought
            .parent
            .as_ref()
            .map(|p| rid(ThoughtId::TABLE, p.as_str()));
        let hash = content_hash(&thought.content);
        let confidence = f64::from(thought.confidence.clamp(0.0, 1.0));

        let resp = self
            .db
            .query(
                r#"
                BEGIN TRANSACTION;
                CREATE $id CONTENT {
                    author: $author,
                    room: $room,
                    kind: $kind,
                    visibility: $visibility,
                    content: $content,
                    parent: $parent,
                    confidence: $confidence,
                    tags: $tags,
                    content_hash: $hash,
                    embedding: $embedding,
                    created_at: time::now()
                };
                RELATE $author -> authored -> $id CONTENT { created_at: time::now() };
                COMMIT TRANSACTION;
                SELECT * FROM $id;
                "#,
            )
            .bind(("id", thought_rid))
            .bind(("author", author_rid))
            .bind(("room", room_rid))
            .bind(("kind", thought_kind_str(thought.kind)))
            .bind(("visibility", visibility_str(thought.visibility)))
            .bind(("content", thought.content))
            .bind(("parent", parent_rid))
            .bind(("confidence", confidence))
            .bind(("tags", thought.tags))
            .bind(("hash", hash))
            .bind(("embedding", thought.embedding))
            .await
            .map_err(|e| Self::map_err("record_thought", e))?;

        let mut resp = resp
            .check()
            .map_err(|e| Self::map_err("record_thought check", e))?;
        let rows: Vec<ThoughtRow> = resp
            .take(4)
            .map_err(|e| Self::map_err("record_thought take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| UrielError::Storage("record_thought returned no record".into()))?
            .try_into()
    }

    async fn promote_thought(
        &self,
        thought: &ThoughtId,
        room: &RoomId,
        kind: MessageKind,
    ) -> Result<MessageRecord> {
        let thought_rid = rid(ThoughtId::TABLE, thought.as_str());
        let mut t_resp = self
            .db
            .query("SELECT * FROM $id")
            .bind(("id", thought_rid.clone()))
            .await
            .map_err(|e| Self::map_err("promote_thought fetch", e))?;
        let t_rows: Vec<ThoughtRow> = t_resp
            .take(0)
            .map_err(|e| Self::map_err("promote_thought take", e))?;
        let thought_rec: ThoughtRecord = t_rows
            .into_iter()
            .next()
            .ok_or_else(|| UrielError::NotFound {
                entity: "thought",
                id: thought.to_string(),
            })?
            .try_into()?;

        let room_rid = rid(RoomId::TABLE, room.as_str());
        let seq = self.allocate_seq(&room_rid).await?;
        let msg_id = MessageId::new();
        let msg_rid = rid(MessageId::TABLE, msg_id.as_str());
        let token_count = estimate_tokens(&thought_rec.content) as i64;

        let resp = self
            .db
            .query(
                r#"
                BEGIN TRANSACTION;
                CREATE $msg_id CONTENT {
                    room: $room,
                    author: $author,
                    seq: $seq,
                    round: 0,
                    kind: $kind,
                    content: $content,
                    token_count: $tokens,
                    confidence: $confidence,
                    tags: $tags,
                    content_hash: $hash,
                    created_at: time::now()
                };
                RELATE $author -> authored -> $msg_id CONTENT { created_at: time::now() };
                RELATE $msg_id -> derived_from -> $thought_id CONTENT {
                    transform: 'promotion',
                    created_at: time::now()
                };
                UPDATE $thought_id SET promoted_at = time::now();
                COMMIT TRANSACTION;
                SELECT * FROM $msg_id;
                "#,
            )
            .bind(("msg_id", msg_rid))
            .bind(("room", room_rid))
            .bind(("author", rid(AgentId::TABLE, thought_rec.author.as_str())))
            .bind(("seq", seq as i64))
            .bind(("kind", message_kind_str(kind)))
            .bind(("content", thought_rec.content))
            .bind(("tokens", token_count))
            .bind(("confidence", f64::from(thought_rec.confidence)))
            .bind(("tags", thought_rec.tags))
            .bind(("hash", thought_rec.content_hash))
            .bind(("thought_id", thought_rid))
            .await
            .map_err(|e| Self::map_err("promote_thought tx", e))?;

        let mut resp = resp
            .check()
            .map_err(|e| Self::map_err("promote_thought check", e))?;
        let rows: Vec<MessageRow> = resp
            .take(6)
            .map_err(|e| Self::map_err("promote_thought msg take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| UrielError::Storage("promote_thought returned no message".into()))?
            .try_into()
    }

    async fn post_message(&self, msg: NewMessage) -> Result<MessageRecord> {
        self.validate_embedding(&msg.embedding)?;
        let room_rid = rid(RoomId::TABLE, msg.room.as_str());
        let seq = self.allocate_seq(&room_rid).await?;
        let id = MessageId::new();
        let msg_rid = rid(MessageId::TABLE, id.as_str());
        let author_rid = rid(AgentId::TABLE, msg.author.as_str());
        let thread_root = msg
            .thread_root
            .as_ref()
            .map(|r| rid(MessageId::TABLE, r.as_str()));
        let token_count = estimate_tokens(&msg.content) as i64;
        let hash = content_hash(&msg.content);

        let resp = self
            .db
            .query(
                r#"
                BEGIN TRANSACTION;
                CREATE $id CONTENT {
                    room: $room,
                    author: $author,
                    seq: $seq,
                    round: $round,
                    kind: $kind,
                    content: $content,
                    thread_root: $thread_root,
                    token_count: $tokens,
                    confidence: $confidence,
                    tags: $tags,
                    content_hash: $hash,
                    embedding: $embedding,
                    created_at: time::now()
                };
                RELATE $author -> authored -> $id CONTENT { created_at: time::now() };
                COMMIT TRANSACTION;
                SELECT * FROM $id;
                "#,
            )
            .bind(("id", msg_rid))
            .bind(("room", room_rid))
            .bind(("author", author_rid))
            .bind(("seq", seq as i64))
            .bind(("round", i64::from(msg.round)))
            .bind(("kind", message_kind_str(msg.kind)))
            .bind(("content", msg.content))
            .bind(("thread_root", thread_root))
            .bind(("tokens", token_count))
            .bind(("confidence", f64::from(msg.confidence.clamp(0.0, 1.0))))
            .bind(("tags", msg.tags))
            .bind(("hash", hash))
            .bind(("embedding", msg.embedding))
            .await
            .map_err(|e| Self::map_err("post_message", e))?;

        let mut resp = resp
            .check()
            .map_err(|e| Self::map_err("post_message check", e))?;
        let rows: Vec<MessageRow> = resp
            .take(4)
            .map_err(|e| Self::map_err("post_message take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| UrielError::Storage("post_message returned no record".into()))?
            .try_into()
    }

    async fn add_relation(&self, edge: NewRelation) -> Result<()> {
        let table = relation_table(edge.relation);
        let from_rid = node_to_rid(&edge.from);
        let to_rid = node_to_rid(&edge.to);
        let author_rid = edge
            .author
            .as_ref()
            .map(|a| rid(AgentId::TABLE, a.as_str()));

        let sql = match edge.relation {
            RelationKind::Supports => format!(
                "RELATE $from -> {table} -> $to CONTENT {{ weight: $weight, rationale: $rationale, author: $author, created_at: time::now() }}"
            ),
            RelationKind::Contradicts => format!(
                "RELATE $from -> {table} -> $to CONTENT {{ severity: $severity, rationale: $rationale, author: $author, created_at: time::now() }}"
            ),
            RelationKind::Refines => format!(
                "RELATE $from -> {table} -> $to CONTENT {{ rationale: $rationale, author: $author, created_at: time::now() }}"
            ),
            RelationKind::DerivedFrom => format!(
                "RELATE $from -> {table} -> $to CONTENT {{ transform: $transform, created_at: time::now() }}"
            ),
            RelationKind::Supersedes => format!(
                "RELATE $from -> {table} -> $to CONTENT {{ reason: $rationale, created_at: time::now() }}"
            ),
            RelationKind::RepliesTo => {
                format!("RELATE $from -> {table} -> $to CONTENT {{ kind: 'direct' }}")
            }
            RelationKind::DependsOn => {
                format!("RELATE $from -> {table} -> $to CONTENT {{ created_at: time::now() }}")
            }
            RelationKind::Mentions => format!("RELATE $from -> {table} -> $to"),
        };

        let transform = match edge.transform.unwrap_or(DerivationTransform::Synthesis) {
            DerivationTransform::Promotion => "promotion",
            DerivationTransform::Synthesis => "synthesis",
            DerivationTransform::Reflection => "reflection",
            DerivationTransform::Consolidation => "consolidation",
            DerivationTransform::Revision => "revision",
        };

        let resp = self
            .db
            .query(sql)
            .bind(("from", from_rid))
            .bind(("to", to_rid))
            .bind(("weight", f64::from(edge.weight.unwrap_or(1.0))))
            .bind((
                "severity",
                f64::from(edge.severity.unwrap_or(0.7).clamp(0.0, 1.0)),
            ))
            .bind(("rationale", edge.rationale))
            .bind(("author", author_rid))
            .bind(("transform", transform))
            .await
            .map_err(|e| Self::map_err("add_relation", e))?;
        resp.check()
            .map_err(|e| Self::map_err("add_relation check", e))?;
        Ok(())
    }

    async fn transition_phase(
        &self,
        room: &RoomId,
        expected: RoomPhase,
        next: RoomPhase,
    ) -> Result<RoomRecord> {
        expected.validate_transition(next)?;
        let room_rid = rid(RoomId::TABLE, room.as_str());
        let closed_at = (next == RoomPhase::Closed).then(Utc::now);

        let sql = if next == RoomPhase::Debate && expected == RoomPhase::Debate {
            "UPDATE $room SET phase = $next, round += 1, updated_at = time::now() WHERE phase = $expected RETURN AFTER"
        } else {
            "UPDATE $room SET phase = $next, updated_at = time::now(), closed_at = $closed_at WHERE phase = $expected RETURN AFTER"
        };

        let mut resp = self
            .db
            .query(sql)
            .bind(("room", room_rid))
            .bind(("expected", expected.to_string()))
            .bind(("next", next.to_string()))
            .bind(("closed_at", closed_at))
            .await
            .map_err(|e| Self::map_err("transition_phase", e))?;

        let rows: Vec<RoomRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("transition_phase take", e))?;
        if let Some(row) = rows.into_iter().next() {
            return row.try_into();
        }

        let current = self.fetch_room_phase(room).await?;
        Err(UrielError::Conflict(format!(
            "room {room} phase is {current}, expected {expected}"
        )))
    }

    async fn propose_decision(&self, decision: NewDecision) -> Result<DecisionRecord> {
        let id = DecisionId::new();
        let dec_rid = rid(DecisionId::TABLE, id.as_str());
        let mut resp = self
            .db
            .query(
                r#"
                CREATE $id CONTENT {
                    room: $room,
                    version: 1,
                    title: $title,
                    summary: $summary,
                    rationale: $rationale,
                    status: 'proposed',
                    confidence: $confidence,
                    proposed_by: $proposed_by,
                    created_at: time::now()
                }
                "#,
            )
            .bind(("id", dec_rid))
            .bind(("room", rid(RoomId::TABLE, decision.room.as_str())))
            .bind(("title", decision.title))
            .bind(("summary", decision.summary))
            .bind(("rationale", decision.rationale))
            .bind(("confidence", f64::from(decision.confidence.clamp(0.0, 1.0))))
            .bind((
                "proposed_by",
                rid(AgentId::TABLE, decision.proposed_by.as_str()),
            ))
            .await
            .map_err(|e| Self::map_err("propose_decision", e))?;

        let rows: Vec<DecisionRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("propose_decision take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| UrielError::Storage("propose_decision returned no record".into()))?
            .try_into()
    }

    async fn cast_vote(&self, vote: NewVote) -> Result<()> {
        let resp = self
            .db
            .query(
                "RELATE $agent -> voted_on -> $target CONTENT { stance: $stance, weight: $weight, rationale: $rationale, created_at: time::now() }",
            )
            .bind(("agent", rid(AgentId::TABLE, vote.agent.as_str())))
            .bind(("target", node_to_rid(&vote.target)))
            .bind(("stance", vote_stance_str(vote.stance)))
            .bind(("weight", f64::from(vote.weight.max(0.0))))
            .bind(("rationale", vote.rationale))
            .await
            .map_err(|e| Self::map_err("cast_vote", e))?;
        resp.check()
            .map_err(|e| Self::map_err("cast_vote check", e))?;
        Ok(())
    }

    async fn resolve_decision(
        &self,
        decision: &DecisionId,
        outcome: DecisionOutcome,
    ) -> Result<DecisionRecord> {
        let status = match outcome {
            DecisionOutcome::Accepted => "accepted",
            DecisionOutcome::Rejected => "rejected",
        };
        let dec_rid = rid(DecisionId::TABLE, decision.as_str());
        let mut resp = self
            .db
            .query(
                "UPDATE $id SET status = $status, resolved_at = time::now() WHERE status = 'proposed' RETURN AFTER",
            )
            .bind(("id", dec_rid))
            .bind(("status", status))
            .await
            .map_err(|e| Self::map_err("resolve_decision", e))?;

        let rows: Vec<DecisionRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("resolve_decision take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| {
                UrielError::Conflict(format!("decision {decision} is not in proposed state"))
            })?
            .try_into()
    }

    async fn upsert_memory(&self, memory: NewMemory) -> Result<MemoryRecord> {
        self.validate_embedding(&memory.embedding)?;
        let hash = content_hash(&memory.content);
        let owner_rid = memory
            .owner
            .as_ref()
            .map(|o| rid(AgentId::TABLE, o.as_str()));
        let room_rid = memory.room.as_ref().map(|r| rid(RoomId::TABLE, r.as_str()));
        let scope = visibility_str(memory.scope);

        // Deduplicate by (scope, owner, content_hash) to avoid echo-chamber duplication.
        let mut dup_resp = self
            .db
            .query(
                "SELECT * FROM memory WHERE scope = $scope AND owner = $owner AND content_hash = $hash AND superseded_by IS NONE LIMIT 1",
            )
            .bind(("scope", scope))
            .bind(("owner", owner_rid.clone()))
            .bind(("hash", hash.clone()))
            .await
            .map_err(|e| Self::map_err("upsert_memory dedupe", e))?;

        if let Some(existing) = dup_resp
            .take::<Vec<MemoryRow>>(0)
            .map_err(|e| Self::map_err("upsert_memory dedupe take", e))?
            .into_iter()
            .next()
        {
            let mut upd_resp = self
                .db
                .query(
                    "UPDATE $id SET importance = math::max([importance, $imp]), confidence = math::max([confidence, $conf]), access_count += 1, last_accessed = time::now() RETURN AFTER",
                )
                .bind(("id", existing.id))
                .bind(("imp", f64::from(memory.importance.clamp(0.0, 1.0))))
                .bind(("conf", f64::from(memory.confidence.clamp(0.0, 1.0))))
                .await
                .map_err(|e| Self::map_err("upsert_memory strengthen", e))?;
            let rows: Vec<MemoryRow> = upd_resp
                .take(0)
                .map_err(|e| Self::map_err("upsert_memory strengthen take", e))?;
            return rows
                .into_iter()
                .next()
                .ok_or_else(|| UrielError::Storage("upsert_memory strengthen empty".into()))?
                .try_into();
        }

        let id = MemoryId::new();
        let mem_rid = rid(MemoryId::TABLE, id.as_str());
        let mut resp = self
            .db
            .query(
                r#"
                CREATE $id CONTENT {
                    kind: $kind,
                    scope: $scope,
                    owner: $owner,
                    room: $room,
                    content: $content,
                    summary: $summary,
                    importance: $importance,
                    confidence: $confidence,
                    access_count: 0,
                    valid_from: time::now(),
                    valid_until: $valid_until,
                    tags: $tags,
                    metadata: $metadata,
                    content_hash: $hash,
                    embedding: $embedding,
                    created_at: time::now()
                }
                "#,
            )
            .bind(("id", mem_rid))
            .bind(("kind", memory_kind_str(memory.kind)))
            .bind(("scope", scope))
            .bind(("owner", owner_rid))
            .bind(("room", room_rid))
            .bind(("content", memory.content))
            .bind(("summary", memory.summary))
            .bind(("importance", f64::from(memory.importance.clamp(0.0, 1.0))))
            .bind(("confidence", f64::from(memory.confidence.clamp(0.0, 1.0))))
            .bind(("valid_until", memory.valid_until))
            .bind(("tags", memory.tags))
            .bind(("metadata", json_to_db(memory.metadata)))
            .bind(("hash", hash))
            .bind(("embedding", memory.embedding))
            .await
            .map_err(|e| Self::map_err("upsert_memory create", e))?;

        let rows: Vec<MemoryRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("upsert_memory create take", e))?;
        rows.into_iter()
            .next()
            .ok_or_else(|| UrielError::Storage("upsert_memory returned no record".into()))?
            .try_into()
    }

    async fn supersede_memory(
        &self,
        old: &MemoryId,
        new: NewMemory,
        reason: &str,
    ) -> Result<MemoryRecord> {
        let created = self.upsert_memory(new).await?;
        let old_rid = rid(MemoryId::TABLE, old.as_str());
        let new_rid = rid(MemoryId::TABLE, created.id.as_str());

        let resp = self
            .db
            .query(
                r#"
                BEGIN TRANSACTION;
                UPDATE $old SET superseded_by = $new, valid_until = time::now();
                RELATE $new -> supersedes -> $old CONTENT { reason: $reason, created_at: time::now() };
                COMMIT TRANSACTION;
                "#,
            )
            .bind(("old", old_rid))
            .bind(("new", new_rid))
            .bind(("reason", reason.to_owned()))
            .await
            .map_err(|e| Self::map_err("supersede_memory", e))?;
        resp.check()
            .map_err(|e| Self::map_err("supersede_memory check", e))?;
        Ok(created)
    }

    async fn recall(&self, req: RecallRequest) -> Result<Vec<RecalledItem>> {
        self.validate_embedding(&req.query_embedding)?;
        let limit = req.limit.max(1);
        let candidate_k = (limit * 4).max(20);
        let agent_rid = rid(AgentId::TABLE, req.ctx.agent_id.as_str());
        let room_rids: Vec<RecordId> = req
            .ctx
            .active_rooms
            .iter()
            .map(|r| rid(RoomId::TABLE, r.as_str()))
            .collect();
        let kind_filter: Vec<&'static str> = req
            .filters
            .kinds
            .iter()
            .copied()
            .map(memory_kind_str)
            .collect();

        let mut ranked_lists: Vec<Vec<NodeRef>> = Vec::new();

        // 2a. Vector ANN recall via HNSW (SurrealDB 4.x `<|K,EF|>`)
        if let Some(query_vec) = req.query_embedding {
            let sql = r#"
                SELECT id, vector::distance::knn() AS distance
                FROM memory
                WHERE embedding <|40, 128|> $query_vec
                  AND ($include_superseded OR superseded_by IS NONE)
                  AND ($include_expired OR valid_until IS NONE OR valid_until > time::now())
                  AND (array::len($kinds) = 0 OR kind IN $kinds)
                  AND (
                      scope = 'shared'
                      OR (scope = 'private' AND owner = $agent)
                      OR (scope = 'room' AND room IN $rooms)
                  )
                ORDER BY distance ASC
                LIMIT $k
            "#;
            let mut resp = self
                .db
                .query(sql)
                .bind(("query_vec", query_vec))
                .bind(("include_superseded", req.filters.include_superseded))
                .bind(("include_expired", req.filters.include_expired))
                .bind(("kinds", kind_filter.clone()))
                .bind(("agent", agent_rid.clone()))
                .bind(("rooms", room_rids.clone()))
                .bind(("k", candidate_k as i64))
                .await
                .map_err(|e| Self::map_err("recall hnsw", e))?;
            let rows: Vec<IdRow> = resp
                .take(0)
                .map_err(|e| Self::map_err("recall hnsw take", e))?;
            let list: Vec<NodeRef> = rows
                .into_iter()
                .filter_map(|r| rid_to_node(&r.id).ok())
                .collect();
            if !list.is_empty() {
                ranked_lists.push(list);
            }
        }

        // 2b. Full-text BM25 recall
        if !req.query_text.trim().is_empty() {
            let sql = r#"
                SELECT id, search::score(0) AS bm25
                FROM memory
                WHERE content @0@ $query_text
                  AND ($include_superseded OR superseded_by IS NONE)
                  AND ($include_expired OR valid_until IS NONE OR valid_until > time::now())
                  AND (array::len($kinds) = 0 OR kind IN $kinds)
                  AND (
                      scope = 'shared'
                      OR (scope = 'private' AND owner = $agent)
                      OR (scope = 'room' AND room IN $rooms)
                  )
                ORDER BY bm25 DESC
                LIMIT $k
            "#;
            let mut resp = self
                .db
                .query(sql)
                .bind(("query_text", req.query_text))
                .bind(("include_superseded", req.filters.include_superseded))
                .bind(("include_expired", req.filters.include_expired))
                .bind(("kinds", kind_filter))
                .bind(("agent", agent_rid))
                .bind(("rooms", room_rids))
                .bind(("k", candidate_k as i64))
                .await
                .map_err(|e| Self::map_err("recall bm25", e))?;
            let rows: Vec<IdRow> = resp
                .take(0)
                .map_err(|e| Self::map_err("recall bm25 take", e))?;
            let list: Vec<NodeRef> = rows
                .into_iter()
                .filter_map(|r| rid_to_node(&r.id).ok())
                .collect();
            if !list.is_empty() {
                ranked_lists.push(list);
            }
        }

        if ranked_lists.is_empty() {
            return Ok(Vec::new());
        }

        // 3. Reciprocal Rank Fusion
        let fused = fuse_rrf(&ranked_lists, req.scoring.rrf_k);
        let max_rrf = fused
            .first()
            .map(|(_, s)| *s)
            .unwrap_or(1.0)
            .max(f32::EPSILON);

        let now = Utc::now();
        let mut results: Vec<RecalledItem> = Vec::new();
        for (node, rrf_score) in fused.into_iter().take(candidate_k) {
            let NodeRef::Memory(mem_id) = node else {
                continue;
            };
            let mut resp = self
                .db
                .query("SELECT * FROM $id")
                .bind(("id", rid(MemoryId::TABLE, mem_id.as_str())))
                .await
                .map_err(|e| Self::map_err("recall hydrate", e))?;
            let rows: Vec<MemoryRow> = resp
                .take(0)
                .map_err(|e| Self::map_err("recall hydrate take", e))?;
            let Some(mem_row) = rows.into_iter().next() else {
                continue;
            };
            let memory: MemoryRecord = mem_row.try_into()?;

            if !req.filters.tags.is_empty()
                && !req
                    .filters
                    .tags
                    .iter()
                    .any(|t| memory.tags.iter().any(|mt| mt == t))
            {
                continue;
            }

            let mem_node = NodeRef::Memory(memory.id.clone());
            let (support_degree, contradiction_severity) =
                self.count_support_and_contra(&mem_node).await?;
            let age_hours = (now - memory.created_at).num_minutes().max(0) as f32 / 60.0;
            let final_score = cognitive_score(
                &req.scoring,
                rrf_score / max_rrf,
                age_hours,
                memory.importance,
                memory.confidence,
                support_degree,
                contradiction_severity,
            );

            results.push(RecalledItem {
                memory,
                rrf_score,
                final_score,
                support_degree,
                contradiction_severity,
            });
        }

        results.sort_by(|a, b| {
            b.final_score
                .total_cmp(&a.final_score)
                .then_with(|| a.memory.id.cmp(&b.memory.id))
        });
        results.truncate(limit);
        Ok(results)
    }

    async fn expand_graph(&self, seeds: &[NodeRef], hops: u8) -> Result<GraphSubgraph> {
        let mut visited: HashSet<NodeRef> = seeds.iter().cloned().collect();
        let mut frontier: Vec<NodeRef> = seeds.to_vec();
        let mut edges: Vec<GraphEdge> = Vec::new();
        let relation_tables = [
            (RelationKind::Supports, "supports"),
            (RelationKind::Contradicts, "contradicts"),
            (RelationKind::Refines, "refines"),
            (RelationKind::DependsOn, "depends_on"),
            (RelationKind::DerivedFrom, "derived_from"),
            (RelationKind::Supersedes, "supersedes"),
        ];

        for _ in 0..hops.min(2) {
            if frontier.is_empty() {
                break;
            }
            let rids: Vec<RecordId> = frontier.iter().map(node_to_rid).collect();
            let mut next_frontier = Vec::new();

            for (kind, table) in relation_tables {
                let sql = format!(
                    "SELECT in, out, weight, severity, rationale, author, resolved_by, created_at FROM {table} WHERE in IN $rids OR out IN $rids"
                );
                let mut resp = self
                    .db
                    .query(sql)
                    .bind(("rids", rids.clone()))
                    .await
                    .map_err(|e| Self::map_err("expand_graph", e))?;
                let rows: Vec<EdgeRow> = resp
                    .take(0)
                    .map_err(|e| Self::map_err("expand_graph take", e))?;

                for row in rows {
                    let (Ok(from), Ok(to)) =
                        (rid_to_node(&row.in_node), rid_to_node(&row.out_node))
                    else {
                        continue;
                    };
                    if visited.insert(from.clone()) {
                        next_frontier.push(from.clone());
                    }
                    if visited.insert(to.clone()) {
                        next_frontier.push(to.clone());
                    }
                    edges.push(GraphEdge {
                        relation: kind,
                        from,
                        to,
                        weight: row.weight.or(row.severity).unwrap_or(1.0) as f32,
                        rationale: row.rationale,
                    });
                }
            }
            frontier = next_frontier;
        }

        let mut nodes: Vec<NodeRef> = visited.into_iter().collect();
        nodes.sort();
        Ok(GraphSubgraph { nodes, edges })
    }

    async fn list_contradictions(
        &self,
        ctx: &AgentContext,
        nodes: &[NodeRef],
    ) -> Result<Vec<Contradiction>> {
        let mut resp = if nodes.is_empty() {
            self.db
                .query(
                    "SELECT in, out, weight, severity, rationale, author, resolved_by, created_at FROM contradicts WHERE resolved_by IS NONE",
                )
                .await
                .map_err(|e| Self::map_err("list_contradictions", e))?
        } else {
            let rids: Vec<RecordId> = nodes.iter().map(node_to_rid).collect();
            self.db
                .query(
                    "SELECT in, out, weight, severity, rationale, author, resolved_by, created_at FROM contradicts WHERE resolved_by IS NONE AND (in IN $rids OR out IN $rids)",
                )
                .bind(("rids", rids))
                .await
                .map_err(|e| Self::map_err("list_contradictions filtered", e))?
        };

        let rows: Vec<EdgeRow> = resp
            .take(0)
            .map_err(|e| Self::map_err("list_contradictions take", e))?;

        let mut vis_cache: HashMap<NodeRef, bool> = HashMap::new();
        let mut out = Vec::new();
        for row in rows {
            let (Ok(from), Ok(to)) = (rid_to_node(&row.in_node), rid_to_node(&row.out_node)) else {
                continue;
            };
            let from_vis = match vis_cache.get(&from) {
                Some(v) => *v,
                None => {
                    let v = self.is_node_visible(ctx, &from).await?;
                    vis_cache.insert(from.clone(), v);
                    v
                }
            };
            let to_vis = match vis_cache.get(&to) {
                Some(v) => *v,
                None => {
                    let v = self.is_node_visible(ctx, &to).await?;
                    vis_cache.insert(to.clone(), v);
                    v
                }
            };
            if !from_vis || !to_vis {
                continue;
            }
            out.push(Contradiction {
                from,
                to,
                severity: row.severity.unwrap_or(0.7) as f32,
                rationale: row.rationale,
                author: row.author.map(|a| AgentId::from_raw(key_string(&a.key))),
                resolved_by: row.resolved_by.and_then(|r| rid_to_node(&r).ok()),
                created_at: row.created_at.unwrap_or_else(Utc::now),
            });
        }
        Ok(out)
    }
}

// Keep unused imports clean across feature builds.
#[allow(dead_code)]
fn _assert_decision_status_ref(_s: DecisionStatus) {}
#[allow(dead_code)]
fn _assert_message_kind_ref(_k: MessageKind) {}
