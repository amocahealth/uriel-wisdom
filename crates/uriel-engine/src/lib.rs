//! Uriel orchestration layer: [`ThinkingSession`], [`DiscussionRoom`], and consensus evaluation.

pub mod consensus;
pub mod conversation;
pub mod discussion;
pub mod graph;
pub mod thinking;

pub use consensus::{VoteTally, evaluate_consensus};
pub use conversation::{ConversationConfig, ConversationalAgent, ConversationalSession};
pub use discussion::{DiscussionRoom, MessageDraft};
pub use graph::{
    CheckpointStore, GraphBuilder, GraphCheckpoint, GraphNode, GraphRoute, GraphRouter, GraphRun,
    GraphStatus, InMemoryCheckpointStore, StateGraph,
};
pub use thinking::ThinkingSession;
