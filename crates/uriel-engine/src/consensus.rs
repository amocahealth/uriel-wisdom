//! Pure consensus policy evaluation across agent votes.

use uriel_core::{ConsensusPolicy, ConsensusStrategy, DecisionOutcome, VoteStance};

/// Weighted tally of votes cast on a proposed decision.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VoteTally {
    pub support_weight: f32,
    pub oppose_weight: f32,
    pub abstain_weight: f32,
    pub conditional_weight: f32,
    pub voter_count: u32,
    pub moderator_stance: Option<VoteStance>,
}

impl VoteTally {
    pub fn record(&mut self, stance: VoteStance, weight: f32, is_moderator: bool) {
        let w = weight.max(0.0);
        self.voter_count += 1;
        match stance {
            VoteStance::Support => self.support_weight += w,
            VoteStance::Oppose => self.oppose_weight += w,
            VoteStance::Abstain => self.abstain_weight += w,
            VoteStance::Conditional => self.conditional_weight += w,
        }
        if is_moderator {
            self.moderator_stance = Some(stance);
        }
    }

    /// Fraction of non-abstaining weight in favor (`0.0..=1.0`).
    #[must_use]
    pub fn approval_ratio(&self) -> f32 {
        let active = self.support_weight + self.oppose_weight + self.conditional_weight;
        if active <= f32::EPSILON {
            0.0
        } else {
            self.support_weight / active
        }
    }
}

/// Evaluate whether a vote tally satisfies the room's [`ConsensusPolicy`].
///
/// Returns `None` when quorum has not been reached yet (or moderator hasn't voted).
#[must_use]
pub fn evaluate_consensus(
    policy: &ConsensusPolicy,
    tally: &VoteTally,
) -> Option<(DecisionOutcome, f32)> {
    let ratio = tally.approval_ratio();
    match policy.strategy {
        ConsensusStrategy::Unanimous => {
            if tally.voter_count < policy.quorum {
                return None;
            }
            if tally.oppose_weight > 0.0 || tally.conditional_weight > 0.0 {
                Some((DecisionOutcome::Rejected, ratio))
            } else if tally.support_weight > 0.0 {
                Some((DecisionOutcome::Accepted, 1.0))
            } else {
                None
            }
        }
        ConsensusStrategy::Majority => {
            if tally.voter_count < policy.quorum {
                return None;
            }
            if tally.support_weight > tally.oppose_weight + tally.conditional_weight {
                Some((DecisionOutcome::Accepted, ratio))
            } else {
                Some((DecisionOutcome::Rejected, ratio))
            }
        }
        ConsensusStrategy::Quorum => {
            if tally.voter_count < policy.quorum {
                return None;
            }
            if ratio >= policy.min_confidence {
                Some((DecisionOutcome::Accepted, ratio))
            } else {
                Some((DecisionOutcome::Rejected, ratio))
            }
        }
        ConsensusStrategy::Moderator => match tally.moderator_stance {
            Some(VoteStance::Support) => Some((DecisionOutcome::Accepted, ratio.max(1.0))),
            Some(VoteStance::Oppose) => Some((DecisionOutcome::Rejected, ratio)),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn majority_and_unanimous_policies() {
        let mut tally = VoteTally::default();
        tally.record(VoteStance::Support, 1.0, false);
        tally.record(VoteStance::Support, 1.0, false);
        tally.record(VoteStance::Oppose, 1.0, false);

        let majority = ConsensusPolicy::default();
        assert_eq!(
            evaluate_consensus(&majority, &tally).map(|(o, _)| o),
            Some(DecisionOutcome::Accepted)
        );

        let unanimous = ConsensusPolicy {
            strategy: ConsensusStrategy::Unanimous,
            quorum: 2,
            ..Default::default()
        };
        assert_eq!(
            evaluate_consensus(&unanimous, &tally).map(|(o, _)| o),
            Some(DecisionOutcome::Rejected)
        );
    }

    #[test]
    fn moderator_strategy_waits_for_moderator() {
        let policy = ConsensusPolicy {
            strategy: ConsensusStrategy::Moderator,
            ..Default::default()
        };
        let mut tally = VoteTally::default();
        tally.record(VoteStance::Support, 1.0, false);
        assert!(evaluate_consensus(&policy, &tally).is_none());

        tally.record(VoteStance::Oppose, 1.0, true);
        assert_eq!(
            evaluate_consensus(&policy, &tally).map(|(o, _)| o),
            Some(DecisionOutcome::Rejected)
        );
    }
}
