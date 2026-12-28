//! SurrealDB 4.x adapter implementing [`uriel_core::MemoryStore`] and commit-ordered event bus.

pub mod convert;
pub mod events;
pub mod migrate;
pub mod store;

pub use events::{BroadcastEventBus, DEFAULT_EVENT_CAPACITY, event_matches_room};
pub use migrate::SCHEMA_VERSION;
pub use store::{AuthConfig, ConnectConfig, SurrealStore};
