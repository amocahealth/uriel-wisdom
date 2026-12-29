//! Pluggable embedding, LLM, and calibrated decision providers for Uriel.
//!
//! Always compiled (zero downloads, zero API keys):
//! - [`DeterministicEmbedder`] — Blake3 feature-hashed 1024-dim L2-normalized vectors.
//! - [`RuleBasedReasoner`] — extractive fallback for offline consolidation & smoke tests.
//! - [`HeuristicDecisionProvider`] — lexical/negation conflict heuristic.
//!
//! Feature-gated:
//! - `local-fastembed`: [`FastEmbedProvider`] defaulting to `mixedbread-ai/mxbai-embed-large-v1`
//!   (1024-dim ONNX CPU, 6 intra-op threads tuned for Ryzen 5 7530U AVX2).
//! - `hosted-apis`: [`AnthropicProvider`], [`GeminiProvider`], and [`VertexAiProvider`].

pub mod fallback;
#[cfg(feature = "hosted-apis")]
pub mod hosted;

#[cfg(feature = "local-fastembed")]
pub mod local_fastembed;

pub use fallback::{
    DEFAULT_LOCAL_DIM, DeterministicEmbedder, HeuristicDecisionProvider, RuleBasedReasoner,
};

#[cfg(feature = "local-fastembed")]
pub use local_fastembed::{DEFAULT_INTRA_THREADS, FastEmbedProvider};

#[cfg(feature = "hosted-apis")]
pub use hosted::{AnthropicProvider, GeminiProvider, VertexAiProvider};
