//! Strongly-typed record identifiers mapped cleanly to SurrealDB record keys.

use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

macro_rules! define_id {
    ($name:ident, $table:literal) => {
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub const TABLE: &'static str = $table;

            /// Generate a new time-ordered UUIDv7 record key.
            #[must_use]
            pub fn new() -> Self {
                Self(Uuid::now_v7().to_string())
            }

            /// Wrap an existing raw key (strips an optional `<table>:` prefix).
            #[must_use]
            pub fn from_raw(raw: impl AsRef<str>) -> Self {
                let s = raw.as_ref();
                let prefix = concat!($table, ":");
                let key = s.strip_prefix(prefix).unwrap_or(s);
                Self(key.to_owned())
            }

            /// Raw key component without table prefix.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Full SurrealDB record ID string (`<table>:<key>`).
            #[must_use]
            pub fn record_id(&self) -> String {
                format!("{}:{}", Self::TABLE, self.0)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::new()
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

define_id!(AgentId, "agent");
define_id!(RoomId, "room");
define_id!(ThoughtId, "thought");
define_id!(MessageId, "message");
define_id!(MemoryId, "memory");
define_id!(DecisionId, "decision");
define_id!(EntityId, "entity");

/// Polymorphic reference to any graph node that participates in epistemic/lineage edges.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "table", content = "id", rename_all = "snake_case")]
pub enum NodeRef {
    Thought(ThoughtId),
    Message(MessageId),
    Memory(MemoryId),
    Decision(DecisionId),
    Entity(EntityId),
}

impl NodeRef {
    #[must_use]
    pub fn table(&self) -> &'static str {
        match self {
            Self::Thought(_) => ThoughtId::TABLE,
            Self::Message(_) => MessageId::TABLE,
            Self::Memory(_) => MemoryId::TABLE,
            Self::Decision(_) => DecisionId::TABLE,
            Self::Entity(_) => EntityId::TABLE,
        }
    }

    #[must_use]
    pub fn record_id(&self) -> String {
        match self {
            Self::Thought(id) => id.record_id(),
            Self::Message(id) => id.record_id(),
            Self::Memory(id) => id.record_id(),
            Self::Decision(id) => id.record_id(),
            Self::Entity(id) => id.record_id(),
        }
    }
}

impl fmt::Display for NodeRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.record_id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_table_prefix() {
        let id = AgentId::from_raw("agent:planner-1");
        assert_eq!(id.as_str(), "planner-1");
        assert_eq!(id.record_id(), "agent:planner-1");
    }

    #[test]
    fn node_ref_formats_surreal_id() {
        let node = NodeRef::Memory(MemoryId::from_raw("memory:abc"));
        assert_eq!(node.table(), "memory");
        assert_eq!(node.record_id(), "memory:abc");
    }
}
