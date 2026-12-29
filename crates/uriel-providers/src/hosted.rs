use std::time::Duration;

use async_trait::async_trait;
use google_cloud_auth::credentials::{
    Builder as CredentialsBuilder, CacheableResource, Credentials,
};
use http::Extensions;
use reqwest::{Client, Response};
use serde_json::{Map, Value, json};
use uriel_core::{
    CompletionRequest, CompletionResponse, LlmProvider, MemoryCandidate, MessageRecord, Result,
    UrielError,
};

const ANTHROPIC_URL: &str = "https://api.anthropic.com/v1/messages";
const GEMINI_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";
const GOOGLE_CLOUD_SCOPE: &str = "https://www.googleapis.com/auth/cloud-platform";

pub struct AnthropicProvider {
    api_key: String,
    model: String,
    client: Client,
}

impl AnthropicProvider {
    pub fn from_env(model: String, timeout: Duration) -> Result<Self> {
        let api_key = std::env::var("ANTHROPIC_API_KEY")
            .map_err(|_| missing_environment("ANTHROPIC_API_KEY"))?;
        Self::new(api_key, model, timeout)
    }

    pub fn new(api_key: String, model: String, timeout: Duration) -> Result<Self> {
        validate_secret_and_model(&api_key, &model, "Anthropic")?;
        Ok(Self {
            api_key,
            model,
            client: build_client(timeout)?,
        })
    }
}

#[async_trait]
impl LlmProvider for AnthropicProvider {
    fn model_id(&self) -> &str {
        &self.model
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        validate_prompt(&request)?;
        let response = self
            .client
            .post(ANTHROPIC_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&anthropic_request(&self.model, &request))
            .send()
            .await
            .map_err(|error| provider_error("anthropic", error.to_string()))?;
        let body = response_json(response, "anthropic").await?;
        Ok(CompletionResponse {
            text: anthropic_text(&body)?,
            model: body
                .get("model")
                .and_then(Value::as_str)
                .unwrap_or(&self.model)
                .to_owned(),
        })
    }

    async fn extract_memories(
        &self,
        _transcript: &[MessageRecord],
    ) -> Result<Vec<MemoryCandidate>> {
        Err(memory_extraction_unsupported("anthropic"))
    }
}

pub struct GeminiProvider {
    api_key: String,
    model: String,
    client: Client,
}

impl GeminiProvider {
    pub fn from_env(model: String, timeout: Duration) -> Result<Self> {
        let api_key =
            std::env::var("GEMINI_API_KEY").map_err(|_| missing_environment("GEMINI_API_KEY"))?;
        Self::new(api_key, model, timeout)
    }

    pub fn new(api_key: String, model: String, timeout: Duration) -> Result<Self> {
        validate_secret_and_model(&api_key, &model, "Gemini")?;
        Ok(Self {
            api_key,
            model,
            client: build_client(timeout)?,
        })
    }
}

#[async_trait]
impl LlmProvider for GeminiProvider {
    fn model_id(&self) -> &str {
        &self.model
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        validate_prompt(&request)?;
        let url = format!("{GEMINI_URL}/{}:generateContent", self.model);
        let response = self
            .client
            .post(url)
            .header("x-goog-api-key", &self.api_key)
            .json(&gemini_request(&request))
            .send()
            .await
            .map_err(|error| provider_error("gemini", error.to_string()))?;
        let body = response_json(response, "gemini").await?;
        Ok(CompletionResponse {
            text: gemini_text(&body, "gemini")?,
            model: body
                .get("modelVersion")
                .and_then(Value::as_str)
                .unwrap_or(&self.model)
                .to_owned(),
        })
    }

    async fn extract_memories(
        &self,
        _transcript: &[MessageRecord],
    ) -> Result<Vec<MemoryCandidate>> {
        Err(memory_extraction_unsupported("gemini"))
    }
}

pub struct VertexAiProvider {
    project: String,
    location: String,
    model: String,
    credentials: Credentials,
    client: Client,
}

impl VertexAiProvider {
    pub fn from_env(model: String, timeout: Duration) -> Result<Self> {
        let project = std::env::var("GOOGLE_CLOUD_PROJECT")
            .map_err(|_| missing_environment("GOOGLE_CLOUD_PROJECT"))?;
        let location =
            std::env::var("GOOGLE_CLOUD_LOCATION").unwrap_or_else(|_| "global".to_owned());
        Self::new(project, location, model, timeout)
    }

    pub fn new(
        project: String,
        location: String,
        model: String,
        timeout: Duration,
    ) -> Result<Self> {
        validate_path_segment(&project, "Google Cloud project")?;
        validate_path_segment(&location, "Google Cloud location")?;
        validate_model(&model, "Vertex AI")?;
        let credentials = CredentialsBuilder::default()
            .with_scopes([GOOGLE_CLOUD_SCOPE])
            .build()
            .map_err(|error| provider_error("vertex-ai", error.to_string()))?;
        Ok(Self {
            project,
            location,
            model,
            credentials,
            client: build_client(timeout)?,
        })
    }

    fn endpoint(&self) -> String {
        let host = if self.location == "global" {
            "https://aiplatform.googleapis.com".to_owned()
        } else {
            format!("https://{}-aiplatform.googleapis.com", self.location)
        };
        format!(
            "{host}/v1/projects/{}/locations/{}/publishers/google/models/{}:generateContent",
            self.project, self.location, self.model
        )
    }
}

#[async_trait]
impl LlmProvider for VertexAiProvider {
    fn model_id(&self) -> &str {
        &self.model
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        validate_prompt(&request)?;
        let headers = self
            .credentials
            .headers(Extensions::new())
            .await
            .map_err(|error| provider_error("vertex-ai", error.to_string()))?;
        let authorization = match headers {
            CacheableResource::New { data, .. } => data
                .get("authorization")
                .ok_or_else(|| provider_error("vertex-ai", "ADC returned no authorization header"))?
                .to_str()
                .map_err(|error| provider_error("vertex-ai", error.to_string()))?
                .to_owned(),
            CacheableResource::NotModified => {
                return Err(provider_error(
                    "vertex-ai",
                    "ADC returned an unexpected unchanged credential",
                ));
            }
        };
        let response = self
            .client
            .post(self.endpoint())
            .header("authorization", authorization)
            .json(&gemini_request(&request))
            .send()
            .await
            .map_err(|error| provider_error("vertex-ai", error.to_string()))?;
        let body = response_json(response, "vertex-ai").await?;
        Ok(CompletionResponse {
            text: gemini_text(&body, "vertex-ai")?,
            model: body
                .get("modelVersion")
                .and_then(Value::as_str)
                .unwrap_or(&self.model)
                .to_owned(),
        })
    }

    async fn extract_memories(
        &self,
        _transcript: &[MessageRecord],
    ) -> Result<Vec<MemoryCandidate>> {
        Err(memory_extraction_unsupported("vertex-ai"))
    }
}

fn anthropic_request(model: &str, request: &CompletionRequest) -> Value {
    let mut body = json!({
        "model": model,
        "max_tokens": request.max_output_tokens.unwrap_or(512),
        "messages": [{"role": "user", "content": request.prompt}]
    });
    if let Some(system) = request.system.as_deref() {
        body["system"] = Value::String(system.to_owned());
    }
    if let Some(temperature) = request.temperature {
        body["temperature"] = json!(temperature);
    }
    if let Some(schema) = request.json_schema.as_ref() {
        body["output_config"] = json!({
            "format": {
                "type": "json_schema",
                "schema": schema
            }
        });
    }
    body
}

fn gemini_request(request: &CompletionRequest) -> Value {
    let mut generation_config = Map::new();
    if let Some(max_output_tokens) = request.max_output_tokens {
        generation_config.insert("maxOutputTokens".into(), json!(max_output_tokens));
    }
    if let Some(temperature) = request.temperature {
        generation_config.insert("temperature".into(), json!(temperature));
    }
    if let Some(schema) = request.json_schema.as_ref() {
        generation_config.insert("responseMimeType".into(), json!("application/json"));
        generation_config.insert("responseJsonSchema".into(), schema.clone());
    }
    let mut body = json!({
        "contents": [{
            "role": "user",
            "parts": [{"text": request.prompt}]
        }]
    });
    if let Some(system) = request.system.as_deref() {
        body["systemInstruction"] = json!({"parts": [{"text": system}]});
    }
    if !generation_config.is_empty() {
        body["generationConfig"] = Value::Object(generation_config);
    }
    body
}

async fn response_json(response: Response, provider: &str) -> Result<Value> {
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| provider_error(provider, error.to_string()))?;
    if !status.is_success() {
        let detail: String = body.chars().take(2000).collect();
        return Err(provider_error(provider, format!("HTTP {status}: {detail}")));
    }
    serde_json::from_str(&body).map_err(|error| provider_error(provider, error.to_string()))
}

fn anthropic_text(body: &Value) -> Result<String> {
    let text = body
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("");
    nonempty_text(text, "anthropic")
}

fn gemini_text(body: &Value, provider: &str) -> Result<String> {
    if let Some(reason) = body
        .get("promptFeedback")
        .and_then(|feedback| feedback.get("blockReason"))
        .and_then(Value::as_str)
    {
        return Err(provider_error(
            provider,
            format!("prompt blocked: {reason}"),
        ));
    }
    let text = body
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|candidates| candidates.first())
        .and_then(|candidate| candidate.get("content"))
        .and_then(|content| content.get("parts"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("");
    nonempty_text(text, provider)
}

fn nonempty_text(text: String, provider: &str) -> Result<String> {
    let text = text.trim().to_owned();
    if text.is_empty() {
        return Err(provider_error(provider, "provider returned no text"));
    }
    Ok(text)
}

fn build_client(timeout: Duration) -> Result<Client> {
    Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|error| provider_error("http-client", error.to_string()))
}

fn validate_secret_and_model(secret: &str, model: &str, provider: &str) -> Result<()> {
    if secret.trim().is_empty() {
        return Err(provider_error(provider, "API key cannot be empty"));
    }
    validate_model(model, provider)
}

fn validate_model(model: &str, provider: &str) -> Result<()> {
    if model.trim().is_empty()
        || !model
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return Err(provider_error(
            provider,
            "model must be a non-empty model ID",
        ));
    }
    Ok(())
}

fn validate_path_segment(value: &str, label: &str) -> Result<()> {
    if value.is_empty()
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
    {
        return Err(UrielError::Validation(format!(
            "{label} must contain only ASCII letters, digits, or hyphens"
        )));
    }
    Ok(())
}

fn validate_prompt(request: &CompletionRequest) -> Result<()> {
    if request.prompt.trim().is_empty() {
        return Err(UrielError::Validation("prompt cannot be empty".into()));
    }
    if request.temperature.is_some_and(|value| !value.is_finite()) {
        return Err(UrielError::Validation(
            "temperature must be a finite number".into(),
        ));
    }
    Ok(())
}

fn missing_environment(name: &str) -> UrielError {
    provider_error(
        "configuration",
        format!("required environment variable {name} is not set"),
    )
}

fn memory_extraction_unsupported(provider: &str) -> UrielError {
    UrielError::Validation(format!(
        "{provider} provider does not implement memory extraction"
    ))
}

fn provider_error(provider: &str, message: impl Into<String>) -> UrielError {
    UrielError::Provider {
        provider: provider.to_owned(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anthropic_request_keeps_system_and_json_schema_separate() {
        let request = CompletionRequest {
            system: Some("Be precise".into()),
            prompt: "Return a label".into(),
            json_schema: Some(json!({"type": "object"})),
            max_output_tokens: Some(64),
            temperature: Some(0.2),
        };

        let body = anthropic_request("claude-model", &request);
        assert_eq!(body["system"], "Be precise");
        assert_eq!(body["messages"][0]["content"], "Return a label");
        assert_eq!(body["max_tokens"], 64);
        assert_eq!(body["output_config"]["format"]["schema"]["type"], "object");
    }

    #[test]
    fn gemini_request_maps_generation_options_and_system_prompt() {
        let request = CompletionRequest {
            system: Some("Be precise".into()),
            prompt: "Return JSON".into(),
            json_schema: Some(json!({"type": "OBJECT"})),
            max_output_tokens: Some(64),
            temperature: None,
        };

        let body = gemini_request(&request);
        assert_eq!(body["systemInstruction"]["parts"][0]["text"], "Be precise");
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 64);
        assert_eq!(
            body["generationConfig"]["responseMimeType"],
            "application/json"
        );
        assert_eq!(
            body["generationConfig"]["responseJsonSchema"]["type"],
            "OBJECT"
        );
    }

    #[test]
    fn hosted_responses_reject_blocked_or_empty_output() {
        assert!(
            gemini_text(
                &json!({"promptFeedback": {"blockReason": "SAFETY"}}),
                "gemini"
            )
            .is_err()
        );
        assert!(anthropic_text(&json!({"content": []})).is_err());
        assert_eq!(
            gemini_text(
                &json!({"candidates": [{"content": {"parts": [{"text": " answer "}]}}]}),
                "gemini"
            )
            .unwrap(),
            "answer"
        );
    }

    #[test]
    fn google_cloud_path_segments_reject_slash_injection() {
        assert!(validate_path_segment("my-project", "project").is_ok());
        assert!(validate_path_segment("my/project", "project").is_err());
        assert!(validate_model("my-model?key=leak", "gemini").is_err());
    }
}
