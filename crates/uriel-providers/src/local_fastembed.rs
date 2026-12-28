//! High-quality local CPU embeddings via `fastembed` v8 (ONNX Runtime).
//!
//! Default configuration is tuned for the detected host:
//! - Model: `mixedbread-ai/mxbai-embed-large-v1` (1024-dim)
//! - Intra-op threads: `6` (matching AMD Ryzen 5 7530U physical Zen 3 cores)

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use fastembed::{EmbeddingModel, TextEmbedding, TextInitOptions};
use uriel_core::{EmbeddingProvider, Result, UrielError};

/// Physical core count of the target host (AMD Ryzen 5 7530U: 6 cores / 12 threads).
pub const DEFAULT_INTRA_THREADS: usize = 6;

/// Local ONNX embedding provider backed by `fastembed`.
#[derive(Clone)]
pub struct FastEmbedProvider {
    model: Arc<Mutex<TextEmbedding>>,
    model_id: String,
    dim: usize,
}

impl FastEmbedProvider {
    /// Initialize the default `mixedbread-ai/mxbai-embed-large-v1` (1024-dim) provider.
    pub fn mxbai_large_default() -> Result<Self> {
        Self::new(
            EmbeddingModel::MxbaiEmbedLargeV1,
            "mixedbread-ai/mxbai-embed-large-v1",
            1024,
            DEFAULT_INTRA_THREADS,
            512,
        )
    }

    /// Initialize any supported `fastembed` text embedding model.
    pub fn new(
        model: EmbeddingModel,
        model_id: impl Into<String>,
        dim: usize,
        intra_threads: usize,
        max_length: usize,
    ) -> Result<Self> {
        let options = TextInitOptions::new(model)
            .with_intra_threads(intra_threads.max(1))
            .with_max_length(max_length)
            .with_show_download_progress(false);

        let engine = TextEmbedding::try_new(options).map_err(|e| UrielError::Provider {
            provider: "fastembed".into(),
            message: e.to_string(),
        })?;

        Ok(Self {
            model: Arc::new(Mutex::new(engine)),
            model_id: model_id.into(),
            dim,
        })
    }
}

#[async_trait]
impl EmbeddingProvider for FastEmbedProvider {
    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn dimension(&self) -> usize {
        self.dim
    }

    async fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let owned = texts.to_vec();
        let model = Arc::clone(&self.model);
        tokio::task::spawn_blocking(move || {
            let mut guard = model.lock().map_err(|_| UrielError::Provider {
                provider: "fastembed".into(),
                message: "embedding model mutex poisoned".into(),
            })?;
            guard.embed(owned, None).map_err(|e| UrielError::Provider {
                provider: "fastembed".into(),
                message: e.to_string(),
            })
        })
        .await
        .map_err(|e| UrielError::Provider {
            provider: "fastembed".into(),
            message: format!("blocking embedding task failed: {e}"),
        })?
    }
}
