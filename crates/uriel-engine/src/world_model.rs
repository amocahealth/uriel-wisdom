//! Bounded orchestration for provider-backed action simulation.

use std::sync::Arc;

use uriel_core::{Result, UrielError, WorldModelForecast, WorldModelProvider, WorldModelRequest};

/// Runs simulations with a caller-configured maximum forecast horizon.
pub struct WorldModelSession {
    provider: Arc<dyn WorldModelProvider>,
    max_horizon_steps: u32,
}

impl WorldModelSession {
    /// Create a session with a finite, non-zero simulation horizon limit.
    pub fn new(provider: Arc<dyn WorldModelProvider>, max_horizon_steps: u32) -> Result<Self> {
        if max_horizon_steps == 0 {
            return Err(UrielError::Validation(
                "world-model maximum horizon must be greater than zero".into(),
            ));
        }
        Ok(Self {
            provider,
            max_horizon_steps,
        })
    }

    /// Return the configured provider identifier for forecast provenance.
    #[must_use]
    pub fn model_id(&self) -> &str {
        self.provider.model_id()
    }

    /// Return the configured maximum forecast horizon.
    #[must_use]
    pub const fn max_horizon_steps(&self) -> u32 {
        self.max_horizon_steps
    }

    /// Simulate one proposed action without executing it.
    pub async fn simulate(&self, request: WorldModelRequest) -> Result<WorldModelForecast> {
        if request.action.trim().is_empty() {
            return Err(UrielError::Validation(
                "world-model action cannot be empty".into(),
            ));
        }
        if request.horizon_steps == 0 || request.horizon_steps > self.max_horizon_steps {
            return Err(UrielError::Validation(format!(
                "world-model horizon must be between 1 and {} steps",
                self.max_horizon_steps
            )));
        }

        let forecast = self.provider.simulate(request).await?;
        self.validate_forecast(&forecast)?;
        Ok(forecast)
    }

    fn validate_forecast(&self, forecast: &WorldModelForecast) -> Result<()> {
        let invalid = forecast.outcomes.is_empty()
            || forecast
                .outcomes
                .iter()
                .any(|outcome| outcome.description.trim().is_empty())
            || forecast.assumptions.is_empty()
            || forecast
                .assumptions
                .iter()
                .any(|assumption| assumption.trim().is_empty())
            || forecast.uncertainties.is_empty()
            || forecast
                .uncertainties
                .iter()
                .any(|uncertainty| uncertainty.trim().is_empty())
            || forecast.outcomes.iter().any(|outcome| {
                outcome
                    .likelihood
                    .is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
            });

        if invalid {
            return Err(UrielError::Provider {
                provider: self.provider.model_id().to_owned(),
                message: "world-model forecast must contain described outcomes, assumptions, and uncertainties, with valid optional likelihoods".into(),
            });
        }
        Ok(())
    }
}
