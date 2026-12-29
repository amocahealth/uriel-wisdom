//! LangGraph-inspired typed workflow execution for Uriel.
//!
//! Nodes receive and return JSON state, edges may fan out, and execution can be
//! resumed through serializable checkpoints.

mod builder;
mod checkpoint;
mod runtime;
mod types;

pub use builder::GraphBuilder;
pub use checkpoint::{CheckpointStore, InMemoryCheckpointStore};
pub use runtime::StateGraph;
pub use types::{GraphCheckpoint, GraphNode, GraphRoute, GraphRouter, GraphRun, GraphStatus};
