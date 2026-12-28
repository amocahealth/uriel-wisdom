//! Shared discussion room coordinator wrapping `MemoryStore` + `EmbeddingProvider` + `EventBus`.

use std::sync::Arc;

use chrono::Utc;
use uriel_core::{
    AgentId, DecisionId, DecisionOutcome, DecisionRecord, EmbeddingProvider, EventBus, MemoryStore,
    MessageId, MessageKind, MessageRecord, NewDecision, NewMessage, NewRelation, NewVote, NodeRef,
    ParticipantRole, Result, RoomId, RoomPhase, RoomRecord, UrielEvent, VoteStance,
};

use crate::consensus::{VoteTally, evaluate_consensus};

/// Input payload for posting a room message (auto-embedded by [`DiscussionRoom`]).
#[derive(Debug, Clone)]
pub struct MessageDraft {
    pub author: AgentId,
    pub round: u32,
    pub kind: MessageKind,
    pub content: String,
    pub thread_root: Option<MessageId>,
    pub confidence: f32,
    pub tags: Vec<String>,
}

/// High-level handle for orchestrating a multi-agent deliberation room.
pub struct DiscussionRoom {
    room_id: RoomId,
    store: Arc<dyn MemoryStore>,
    embedder: Arc<dyn EmbeddingProvider>,
    events: Arc<dyn EventBus>,
}

impl DiscussionRoom {
    #[must_use]
    pub fn new(
        room_id: RoomId,
        store: Arc<dyn MemoryStore>,
        embedder: Arc<dyn EmbeddingProvider>,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            room_id,
            store,
            embedder,
            events,
        }
    }

    #[must_use]
    pub fn room_id(&self) -> &RoomId {
        &self.room_id
    }

    pub async fn join(&self, agent: &AgentId, role: ParticipantRole) -> Result<()> {
        self.store.join_room(&self.room_id, agent, role).await
    }

    /// Transition room phase with optimistic concurrency and emit `RoomPhaseChanged`.
    pub async fn advance_phase(&self, expected: RoomPhase, next: RoomPhase) -> Result<RoomRecord> {
        let updated = self
            .store
            .transition_phase(&self.room_id, expected, next)
            .await?;
        let _ = self
            .events
            .publish(UrielEvent::RoomPhaseChanged {
                room: self.room_id.clone(),
                from: expected,
                to: updated.phase,
                round: updated.round,
                at: Utc::now(),
            })
            .await;
        Ok(updated)
    }

    /// Post a message (auto-embedded) and publish `MessagePosted` strictly after commit.
    pub async fn post_message(&self, draft: MessageDraft) -> Result<MessageRecord> {
        let embedding = self
            .embedder
            .embed(std::slice::from_ref(&draft.content))
            .await?
            .into_iter()
            .next();

        let msg = self
            .store
            .post_message(NewMessage {
                room: self.room_id.clone(),
                author: draft.author,
                round: draft.round,
                kind: draft.kind,
                content: draft.content,
                thread_root: draft.thread_root,
                confidence: draft.confidence,
                tags: draft.tags,
                embedding,
                idempotency_key: None,
            })
            .await?;
        let _ = self
            .events
            .publish(UrielEvent::MessagePosted {
                room: self.room_id.clone(),
                message_id: msg.id.clone(),
                author: msg.author.clone(),
                seq: msg.seq,
                kind: msg.kind,
            })
            .await;
        Ok(msg)
    }

    /// Record an epistemic or lineage relation and emit `EdgeAdded`.
    pub async fn link_relation(&self, edge: NewRelation) -> Result<()> {
        let relation = edge.relation;
        let from = edge.from.clone();
        let to = edge.to.clone();
        let author = edge.author.clone();
        self.store.add_relation(edge).await?;
        let _ = self
            .events
            .publish(UrielEvent::EdgeAdded {
                relation,
                from,
                to,
                author,
            })
            .await;
        Ok(())
    }

    /// Propose a room decision and emit `DecisionProposed`.
    pub async fn propose_decision(
        &self,
        proposed_by: AgentId,
        title: impl Into<String>,
        summary: impl Into<String>,
        rationale: impl Into<String>,
        confidence: f32,
    ) -> Result<DecisionRecord> {
        let dec = self
            .store
            .propose_decision(NewDecision {
                room: self.room_id.clone(),
                title: title.into(),
                summary: summary.into(),
                rationale: rationale.into(),
                confidence,
                proposed_by,
            })
            .await?;
        let _ = self
            .events
            .publish(UrielEvent::DecisionProposed {
                room: self.room_id.clone(),
                decision_id: dec.id.clone(),
                version: dec.version,
            })
            .await;
        Ok(dec)
    }

    /// Cast a stance vote and emit `VoteCast`.
    pub async fn vote(
        &self,
        agent: AgentId,
        target: NodeRef,
        stance: VoteStance,
        weight: f32,
        rationale: Option<String>,
    ) -> Result<()> {
        self.store
            .cast_vote(NewVote {
                agent: agent.clone(),
                target: target.clone(),
                stance,
                weight,
                rationale,
            })
            .await?;
        let _ = self
            .events
            .publish(UrielEvent::VoteCast {
                room: self.room_id.clone(),
                target,
                agent,
                stance,
            })
            .await;
        Ok(())
    }

    /// Evaluate votes against `room.consensus_policy` and resolve if conclusive.
    pub async fn try_resolve_decision(
        &self,
        room: &RoomRecord,
        decision: &DecisionId,
        tally: &VoteTally,
    ) -> Result<Option<DecisionRecord>> {
        let Some((outcome, score)) = evaluate_consensus(&room.consensus_policy, tally) else {
            return Ok(None);
        };
        let resolved = self.resolve_decision(decision, outcome, score).await?;
        Ok(Some(resolved))
    }

    pub async fn resolve_decision(
        &self,
        decision: &DecisionId,
        outcome: DecisionOutcome,
        consensus_score: f32,
    ) -> Result<DecisionRecord> {
        let resolved = self.store.resolve_decision(decision, outcome).await?;
        let _ = self
            .events
            .publish(UrielEvent::DecisionResolved {
                room: self.room_id.clone(),
                decision_id: resolved.id.clone(),
                status: outcome,
                consensus_score,
            })
            .await;
        Ok(resolved)
    }
}
