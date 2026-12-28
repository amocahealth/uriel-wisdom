//! Uriel orchestration layer: [`ThinkingSession`], [`DiscussionRoom`], and consensus evaluation.

pub mod consensus;
pub mod discussion;
pub mod thinking;

pub use consensus::{VoteTally, evaluate_consensus};
pub use discussion::{DiscussionRoom, MessageDraft};
pub use thinking::ThinkingSession;
