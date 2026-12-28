//! Private working thought session with confidence calibration and room promotion.

use std::sync::Arc;

use uriel_core::{
    AgentId, EmbeddingProvider, EventBus, MemoryStore, MessageKind, MessageRecord, NewThought,
    Result, RoomId, ThoughtId, ThoughtKind, ThoughtRecord, UrielEvent, Visibility,
};

/// Epistemic hygiene cap for uncorroborated private thoughts.
pub const MAX_UNCORROBORATED_CONFIDENCE: f32 = 0.8;

/// Agent-scoped private scratchpad for recording and promoting thoughts.
pub struct ThinkingSession {
    agent_id: AgentId,
    store: Arc<dyn MemoryStore>,
    embedder: Arc<dyn EmbeddingProvider>,
    events: Arc<dyn EventBus>,
}

impl ThinkingSession {
    #[must_use]
    pub fn new(
        agent_id: AgentId,
        store: Arc<dyn MemoryStore>,
        embedder: Arc<dyn EmbeddingProvider>,
        events: Arc<dyn EventBus>,
    ) -> Self {
        Self {
            agent_id,
            store,
            embedder,
            events,
        }
    }

    /// Record a private (or explicitly scoped) thought with auto-embedding and confidence cap.
    pub async fn think(
        &self,
        room: Option<RoomId>,
        kind: ThoughtKind,
        content: impl Into<String>,
        parent: Option<ThoughtId>,
        confidence: f32,
        tags: Vec<String>,
    ) -> Result<ThoughtRecord> {
        let content = content.into();
        let embedding = self
            .embedder
            .embed(std::slice::from_ref(&content))
            .await?
            .into_iter()
            .next();
        let calibrated = confidence.clamp(0.0, MAX_UNCORROBORATED_CONFIDENCE);

        self.store
            .record_thought(NewThought {
                author: self.agent_id.clone(),
                room,
                kind,
                visibility: Visibility::Private,
                content,
                parent,
                confidence: calibrated,
                tags,
                embedding,
            })
            .await
    }

    /// Promote a private thought into a shared discussion room and emit `MessagePosted`.
    pub async fn promote_to_room(
        &self,
        thought: &ThoughtId,
        room: &RoomId,
        kind: MessageKind,
    ) -> Result<MessageRecord> {
        let msg = self.store.promote_thought(thought, room, kind).await?;
        let _ = self
            .events
            .publish(UrielEvent::MessagePosted {
                room: room.clone(),
                message_id: msg.id.clone(),
                author: msg.author.clone(),
                seq: msg.seq,
                kind: msg.kind,
            })
            .await;
        Ok(msg)
    }
}
