use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use serde_json::json;
use uriel_core::{
    Result, UrielError, WorldModelForecast, WorldModelOutcome, WorldModelProvider,
    WorldModelRequest,
};
use uriel_engine::WorldModelSession;

struct TestWorldModel {
    forecast: WorldModelForecast,
    calls: AtomicUsize,
    last_request: Mutex<Option<WorldModelRequest>>,
}

impl TestWorldModel {
    fn new(forecast: WorldModelForecast) -> Self {
        Self {
            forecast,
            calls: AtomicUsize::new(0),
            last_request: Mutex::new(None),
        }
    }
}

#[async_trait]
impl WorldModelProvider for TestWorldModel {
    fn model_id(&self) -> &str {
        "test/world-model"
    }

    async fn simulate(&self, request: WorldModelRequest) -> Result<WorldModelForecast> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        *self.last_request.lock().unwrap() = Some(request);
        Ok(self.forecast.clone())
    }
}

fn forecast(likelihood: Option<f32>) -> WorldModelForecast {
    WorldModelForecast {
        predicted_state: json!({"status": "changed"}),
        outcomes: vec![WorldModelOutcome {
            description: "The proposed action changes the state.".into(),
            likelihood,
        }],
        assumptions: vec!["The initial state is accurate.".into()],
        uncertainties: vec!["External conditions may change.".into()],
    }
}

fn request(horizon_steps: u32) -> WorldModelRequest {
    WorldModelRequest {
        current_state: json!({"status": "stable"}),
        action: "apply proposed action".into(),
        horizon_steps,
    }
}

#[tokio::test]
async fn world_model_session_returns_forecast_and_passes_request() {
    let provider = Arc::new(TestWorldModel::new(forecast(Some(0.7))));
    let session = WorldModelSession::new(provider.clone(), 4).unwrap();
    let input = request(3);

    let result = session.simulate(input.clone()).await.unwrap();

    assert_eq!(session.model_id(), "test/world-model");
    assert_eq!(result.predicted_state, json!({"status": "changed"}));
    assert_eq!(result.outcomes[0].likelihood, Some(0.7));
    assert_eq!(*provider.last_request.lock().unwrap(), Some(input));
}

#[tokio::test]
async fn world_model_session_rejects_invalid_horizon_before_provider_call() {
    let provider = Arc::new(TestWorldModel::new(forecast(None)));
    let session = WorldModelSession::new(provider.clone(), 4).unwrap();

    assert!(matches!(
        session.simulate(request(0)).await,
        Err(UrielError::Validation(_))
    ));
    assert!(matches!(
        session.simulate(request(5)).await,
        Err(UrielError::Validation(_))
    ));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 0);
    assert!(WorldModelSession::new(provider, 0).is_err());
}

#[tokio::test]
async fn world_model_session_rejects_invalid_forecast_likelihood() {
    for likelihood in [Some(f32::NAN), Some(-0.01), Some(1.01)] {
        let provider = Arc::new(TestWorldModel::new(forecast(likelihood)));
        let session = WorldModelSession::new(provider, 4).unwrap();

        assert!(matches!(
            session.simulate(request(1)).await,
            Err(UrielError::Provider { provider, .. }) if provider == "test/world-model"
        ));
    }
}

#[tokio::test]
async fn world_model_session_rejects_empty_action_and_outcomes() {
    let provider = Arc::new(TestWorldModel::new(WorldModelForecast {
        outcomes: Vec::new(),
        ..forecast(None)
    }));
    let session = WorldModelSession::new(provider.clone(), 4).unwrap();

    assert!(matches!(
        session
            .simulate(WorldModelRequest {
                action: "   ".into(),
                ..request(1)
            })
            .await,
        Err(UrielError::Validation(_))
    ));
    assert!(matches!(
        session.simulate(request(1)).await,
        Err(UrielError::Provider { .. })
    ));
    assert_eq!(provider.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn world_model_session_rejects_forecasts_without_explicit_uncertainty() {
    let provider = Arc::new(TestWorldModel::new(WorldModelForecast {
        uncertainties: Vec::new(),
        ..forecast(None)
    }));
    let session = WorldModelSession::new(provider, 4).unwrap();

    assert!(matches!(
        session.simulate(request(1)).await,
        Err(UrielError::Provider { .. })
    ));
}
