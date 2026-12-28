//! Error types for Uriel.

use thiserror::Error;

/// Canonical result alias for Uriel operations.
pub type Result<T> = std::result::Result<T, UrielError>;

/// Errors returned across Uriel core, storage, provider, and engine layers.
#[derive(Debug, Error)]
pub enum UrielError {
    #[error("not found: {entity} ({id})")]
    NotFound { entity: &'static str, id: String },

    #[error("conflict: {0}")]
    Conflict(String),

    #[error("permission denied: {0}")]
    PermissionDenied(String),

    #[error("invalid room phase transition from {from} to {to}")]
    InvalidTransition { from: String, to: String },

    #[error(
        "embedding space mismatch: database uses model={expected_model} (dim={expected_dim}), \
         provider uses model={actual_model} (dim={actual_dim}); use a separate database/namespace \
         or run an explicit re-embed migration"
    )]
    EmbeddingMismatch {
        expected_model: String,
        expected_dim: usize,
        actual_model: String,
        actual_dim: usize,
    },

    #[error("schema version mismatch: database={database}, expected={expected}")]
    SchemaMismatch { database: u32, expected: u32 },

    #[error("validation error: {0}")]
    Validation(String),

    #[error("provider error ({provider}): {message}")]
    Provider { provider: String, message: String },

    #[error("storage error: {0}")]
    Storage(String),

    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}
