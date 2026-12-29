//! Pure cognitive scoring, Reciprocal Rank Fusion, and token-budget allocation.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::ids::NodeRef;

/// Weights controlling composite reranking after HNSW + BM25 RRF fusion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoringConfig {
    pub rrf_k: f32,
    pub w_rrf: f32,
    pub w_recency: f32,
    pub w_importance: f32,
    pub w_confidence: f32,
    pub w_graph: f32,
    pub w_contradiction_penalty: f32,
    /// Exponential decay constant per hour (`0.002` ≈ 14.4-day half-life).
    pub lambda_decay_per_hour: f32,
}

impl Default for ScoringConfig {
    fn default() -> Self {
        Self {
            rrf_k: 60.0,
            w_rrf: 0.40,
            w_recency: 0.15,
            w_importance: 0.15,
            w_confidence: 0.15,
            w_graph: 0.15,
            w_contradiction_penalty: 0.10,
            lambda_decay_per_hour: 0.002,
        }
    }
}

/// Fuse multiple ranked candidate lists using Reciprocal Rank Fusion (descending score).
#[must_use]
pub fn fuse_rrf(ranked_lists: &[Vec<NodeRef>], k: f32) -> Vec<(NodeRef, f32)> {
    let mut scores: HashMap<NodeRef, f32> = HashMap::new();
    for list in ranked_lists {
        for (rank, node) in list.iter().enumerate() {
            let entry = scores.entry(node.clone()).or_insert(0.0);
            *entry += 1.0 / (k + (rank as f32) + 1.0);
        }
    }
    let mut fused: Vec<(NodeRef, f32)> = scores.into_iter().collect();
    fused.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    fused
}

/// Compute composite cognitive score for a candidate memory item.
#[must_use]
pub fn cognitive_score(
    cfg: &ScoringConfig,
    rrf_norm: f32,
    age_hours: f32,
    importance: f32,
    confidence: f32,
    support_degree: usize,
    unresolved_contra_severity: f32,
) -> f32 {
    let recency = (-cfg.lambda_decay_per_hour * age_hours.max(0.0)).exp();
    let graph_boost = (support_degree as f32 / 5.0).clamp(0.0, 1.0);
    let penalty = unresolved_contra_severity.clamp(0.0, 1.0);

    cfg.w_rrf * rrf_norm.clamp(0.0, 1.0)
        + cfg.w_recency * recency
        + cfg.w_importance * importance.clamp(0.0, 1.0)
        + cfg.w_confidence * confidence.clamp(0.0, 1.0)
        + cfg.w_graph * graph_boost
        - cfg.w_contradiction_penalty * penalty
}

/// Proportional token budget shares for `ContextPacket` assembly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextBudget {
    pub max_tokens: usize,
    pub room_window_pct: u8,
    pub decisions_pct: u8,
    pub memories_pct: u8,
    pub conflicts_pct: u8,
    pub scratchpad_pct: u8,
}

impl Default for ContextBudget {
    fn default() -> Self {
        Self::new(4096)
    }
}

impl ContextBudget {
    #[must_use]
    pub const fn new(max_tokens: usize) -> Self {
        Self {
            max_tokens,
            room_window_pct: 35,
            decisions_pct: 15,
            memories_pct: 30,
            conflicts_pct: 10,
            scratchpad_pct: 10,
        }
    }

    /// Allocate tokens across slots, greedily reallocating unused tokens to slots still short.
    #[must_use]
    pub fn allocate(&self, demand: &SlotDemand) -> SlotAllocation {
        let demands = [
            demand.room_window,
            demand.decisions,
            demand.memories,
            demand.conflicts,
            demand.scratchpad,
        ];
        let pcts = [
            self.room_window_pct as usize,
            self.decisions_pct as usize,
            self.memories_pct as usize,
            self.conflicts_pct as usize,
            self.scratchpad_pct as usize,
        ];
        let pct_sum: usize = pcts.iter().sum::<usize>().max(1);

        let mut alloc = [0usize; 5];
        let mut remaining = self.max_tokens;
        for i in 0..5 {
            let budget_quotient = self.max_tokens / pct_sum;
            let budget_remainder = self.max_tokens % pct_sum;
            let target = budget_quotient * pcts[i] + budget_remainder * pcts[i] / pct_sum;
            let take = target.min(demands[i]).min(remaining);
            alloc[i] = take;
            remaining -= take;
        }

        // Second pass: redistribute leftover budget to slots with unmet demand (priority order).
        for i in [0, 2, 1, 3, 4] {
            if remaining == 0 {
                break;
            }
            let shortfall = demands[i].saturating_sub(alloc[i]);
            let extra = shortfall.min(remaining);
            alloc[i] += extra;
            remaining -= extra;
        }

        SlotAllocation {
            room_window: alloc[0],
            decisions: alloc[1],
            memories: alloc[2],
            conflicts: alloc[3],
            scratchpad: alloc[4],
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotDemand {
    pub room_window: usize,
    pub decisions: usize,
    pub memories: usize,
    pub conflicts: usize,
    pub scratchpad: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlotAllocation {
    pub room_window: usize,
    pub decisions: usize,
    pub memories: usize,
    pub conflicts: usize,
    pub scratchpad: usize,
}

impl SlotAllocation {
    #[must_use]
    pub const fn total(&self) -> usize {
        self.room_window + self.decisions + self.memories + self.conflicts + self.scratchpad
    }
}

/// Fast model-agnostic token estimate (~4 UTF-8 bytes per token).
#[must_use]
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        0
    } else {
        text.len().div_ceil(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::MemoryId;

    #[test]
    fn rrf_rewards_consensus_across_lists() {
        let a = NodeRef::Memory(MemoryId::from_raw("a"));
        let b = NodeRef::Memory(MemoryId::from_raw("b"));
        let c = NodeRef::Memory(MemoryId::from_raw("c"));

        let fused = fuse_rrf(
            &[vec![a.clone(), b.clone()], vec![b.clone(), c.clone()]],
            60.0,
        );
        assert_eq!(fused[0].0, b);
        assert!(fused[0].1 > fused[1].1);
    }

    #[test]
    fn cognitive_score_penalizes_contradictions_and_age() {
        let cfg = ScoringConfig::default();
        let fresh_clean = cognitive_score(&cfg, 1.0, 1.0, 0.8, 0.9, 3, 0.0);
        let stale_disputed = cognitive_score(&cfg, 1.0, 24.0 * 90.0, 0.8, 0.9, 0, 0.9);
        assert!(fresh_clean > stale_disputed);
    }

    #[test]
    fn context_budget_reallocates_unused_tokens() {
        let budget = ContextBudget::new(1000);
        let demand = SlotDemand {
            room_window: 100,
            decisions: 50,
            memories: 900,
            conflicts: 0,
            scratchpad: 50,
        };
        let alloc = budget.allocate(&demand);
        assert_eq!(alloc.room_window, 100);
        assert_eq!(alloc.decisions, 50);
        assert_eq!(alloc.memories, 800);
        assert_eq!(alloc.conflicts, 0);
        assert_eq!(alloc.scratchpad, 50);
        assert_eq!(alloc.total(), 1000);
    }

    #[test]
    fn context_budget_handles_large_budgets_without_overflowing_shares() {
        let budget = ContextBudget {
            max_tokens: usize::MAX,
            room_window_pct: u8::MAX,
            decisions_pct: u8::MAX,
            memories_pct: 0,
            conflicts_pct: 0,
            scratchpad_pct: 0,
        };
        let demand = SlotDemand {
            room_window: usize::MAX,
            decisions: usize::MAX,
            memories: 0,
            conflicts: 0,
            scratchpad: 0,
        };

        let alloc = budget.allocate(&demand);

        assert_eq!(alloc.total(), usize::MAX);
        assert!(alloc.room_window >= usize::MAX / 3);
        assert!(alloc.decisions >= usize::MAX / 3);
    }
}
