//! Uriel orchestration layer: [`ThinkingSession`], [`DiscussionRoom`], and consensus evaluation.

pub mod consensus;
pub mod conversation;
pub mod crew;
pub mod discussion;
pub mod graph;
pub mod planning;
pub mod rag;
pub mod thinking;
pub mod world_model;

pub use consensus::{VoteTally, evaluate_consensus};
pub use conversation::{ConversationConfig, ConversationalAgent, ConversationalSession};
pub use crew::{Crew, CrewMember, CrewTask, CrewTaskRecord, CrewTaskStatus, TaskAssignment};
pub use discussion::{DiscussionRoom, MessageDraft};
pub use graph::{
    CheckpointStore, GraphBuilder, GraphCheckpoint, GraphNode, GraphRoute, GraphRouter, GraphRun,
    GraphStatus, InMemoryCheckpointStore, StateGraph,
};
pub use planning::{ModelBasedPlanningConfig, ModelBasedPlanningGraph};
pub use rag::{
    MultiQueryRecall, MultiQueryRetriever, QueryExpander, QueryFusedItem, RagConfig,
    RerankDocument, RerankProvider, RerankScore,
};
pub use thinking::ThinkingSession;
pub use world_model::WorldModelSession;
