//! Commit-ordered event bus (`broadcast`/`mpsc` for embedded modes, `LIVE SELECT` SQL helpers for `ws://`).

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};

use async_trait::async_trait;
use futures_core::Stream;
use tokio::sync::{broadcast, mpsc};
use uriel_core::{EventBus, EventStream, Result, RoomId, UrielEvent};

/// Default ring buffer capacity per bus instance.
pub const DEFAULT_EVENT_CAPACITY: usize = 256;

/// Helper returning whether an event belongs to a given room.
#[must_use]
pub fn event_matches_room(event: &UrielEvent, room: &RoomId) -> bool {
    match event {
        UrielEvent::RoomPhaseChanged { room: r, .. }
        | UrielEvent::MessagePosted { room: r, .. }
        | UrielEvent::DecisionProposed { room: r, .. }
        | UrielEvent::VoteCast { room: r, .. }
        | UrielEvent::DecisionResolved { room: r, .. }
        | UrielEvent::TaskAssigned { room: r, .. }
        | UrielEvent::TaskCompleted { room: r, .. } => r == room,
        UrielEvent::MemoryConsolidated { room: r, .. } => r.as_ref() == Some(room),
        UrielEvent::EdgeAdded { .. } => true,
    }
}

/// Zero-spin async `Stream` adapter over `tokio::sync::mpsc::Receiver`.
struct RoomMpscStream {
    rx: mpsc::Receiver<UrielEvent>,
}

impl Stream for RoomMpscStream {
    type Item = Result<UrielEvent>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.rx.poll_recv(cx).map(|opt| opt.map(Ok))
    }
}

type RoomSubList = Arc<Mutex<Vec<(RoomId, mpsc::Sender<UrielEvent>)>>>;

/// Commit-ordered in-process event bus.
///
/// Embedded modes (`mem://`, `surrealkv://`) publish strictly *after* SurrealDB commits.
#[derive(Clone)]
pub struct BroadcastEventBus {
    capacity: usize,
    raw_tx: broadcast::Sender<UrielEvent>,
    room_subs: RoomSubList,
}

impl Default for BroadcastEventBus {
    fn default() -> Self {
        Self::new(DEFAULT_EVENT_CAPACITY)
    }
}

impl BroadcastEventBus {
    #[must_use]
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(16);
        let (raw_tx, _) = broadcast::channel(cap);
        Self {
            capacity: cap,
            raw_tx,
            room_subs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Subscribe directly to a typed broadcast receiver (ideal for `tokio::select!` loops).
    #[must_use]
    pub fn subscribe_raw(&self) -> broadcast::Receiver<UrielEvent> {
        self.raw_tx.subscribe()
    }

    fn room_subscriptions(
        &self,
    ) -> std::sync::MutexGuard<'_, Vec<(RoomId, mpsc::Sender<UrielEvent>)>> {
        self.room_subs
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[async_trait]
impl EventBus for BroadcastEventBus {
    async fn subscribe_room(&self, room: &RoomId) -> Result<EventStream> {
        let (tx, rx) = mpsc::channel(self.capacity);
        let mut subs = self.room_subscriptions();
        subs.retain(|(_, sender)| !sender.is_closed());
        subs.push((room.clone(), tx));
        Ok(Box::pin(RoomMpscStream { rx }))
    }

    async fn publish(&self, event: UrielEvent) -> Result<()> {
        let _ = self.raw_tx.send(event.clone());
        let mut subs = self.room_subscriptions();
        subs.retain(|(room, sender)| {
            if sender.is_closed() {
                return false;
            }
            if event_matches_room(&event, room) {
                let _ = sender.try_send(event.clone());
            }
            true
        });
        Ok(())
    }
}

/// Remote SurrealDB `LIVE SELECT` statement builders (used over `protocol-ws`).
///
/// Note SurrealDB 4.x constraints:
/// - `LIVE SELECT` must target a table directly (no graph traversals).
/// - Notifications fire strictly on transaction commit.
/// - Call [`kill_live_query_sql`] on shutdown to release server subscriptions.
pub mod live {
    use uriel_core::RoomId;

    #[must_use]
    pub fn room_messages_live_sql(room: &RoomId) -> String {
        format!(
            "LIVE SELECT * FROM message WHERE room = room:`{}`",
            room.as_str()
        )
    }

    #[must_use]
    pub fn room_decisions_live_sql(room: &RoomId) -> String {
        format!(
            "LIVE SELECT * FROM decision WHERE room = room:`{}`",
            room.as_str()
        )
    }

    #[must_use]
    pub fn kill_live_query_sql(query_id: &str) -> String {
        format!("KILL u'{query_id}'")
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use uriel_core::{AgentId, MessageId, MessageKind, ParticipantRole, RoomPhase};

    use super::*;

    #[tokio::test]
    async fn room_stream_receives_only_matching_events() {
        let bus = BroadcastEventBus::default();
        let room_a = RoomId::new();
        let room_b = RoomId::new();
        let mut rx_raw = bus.subscribe_raw();
        let mut stream_a = bus.subscribe_room(&room_a).await.unwrap();

        let ev_b = UrielEvent::RoomPhaseChanged {
            room: room_b,
            from: RoomPhase::Open,
            to: RoomPhase::Divergent,
            round: 0,
            at: Utc::now(),
        };
        let ev_a = UrielEvent::MessagePosted {
            room: room_a.clone(),
            message_id: MessageId::new(),
            author: AgentId::new(),
            seq: 1,
            kind: MessageKind::Proposal,
        };

        bus.publish(ev_b).await.unwrap();
        bus.publish(ev_a).await.unwrap();

        // Raw receives both
        assert!(rx_raw.recv().await.is_ok());
        assert!(rx_raw.recv().await.is_ok());

        // Filtered room stream receives only room_a's event (zero busy-wait)
        let got = std::future::poll_fn(|cx| stream_a.as_mut().poll_next(cx))
            .await
            .unwrap()
            .unwrap();
        assert!(event_matches_room(&got, &room_a));
    }

    #[test]
    fn task_events_are_filtered_by_room() {
        let room_a = RoomId::new();
        let room_b = RoomId::new();
        let assigned = UrielEvent::TaskAssigned {
            room: room_a.clone(),
            task_id: "task-1".into(),
            description: "Review the patch".into(),
            required_role: ParticipantRole::Critic,
            required_capabilities: vec!["review".into()],
            assigned_by: AgentId::new(),
            assigned_to: AgentId::new(),
            previous_assignee: None,
            at: Utc::now(),
        };
        let completed = UrielEvent::TaskCompleted {
            room: room_a.clone(),
            task_id: "task-1".into(),
            completed_by: AgentId::new(),
            result: "No blockers found".into(),
            at: Utc::now(),
        };

        assert!(event_matches_room(&assigned, &room_a));
        assert!(event_matches_room(&completed, &room_a));
        assert!(!event_matches_room(&assigned, &room_b));
        assert!(!event_matches_room(&completed, &room_b));
    }
}
