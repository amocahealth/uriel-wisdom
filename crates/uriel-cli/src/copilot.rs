use std::ffi::OsString;
use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use uriel_core::{
    CompletionRequest, CompletionResponse, LlmProvider, MemoryCandidate, MessageRecord, Result,
    UrielError,
};

pub struct CopilotCliProvider {
    model: Option<String>,
    timeout: Duration,
    executable: OsString,
}

impl CopilotCliProvider {
    pub fn new(model: Option<String>, timeout: Duration) -> Self {
        Self {
            model,
            timeout,
            executable: OsString::from("copilot"),
        }
    }

    fn prompt(&self, request: &CompletionRequest) -> String {
        let mut prompt = String::new();
        if let Some(system) = request.system.as_deref() {
            prompt.push_str("System instructions:\n");
            prompt.push_str(system);
            prompt.push_str("\n\n");
        }
        prompt.push_str("User request:\n");
        prompt.push_str(&request.prompt);
        if let Some(max_tokens) = request.max_output_tokens {
            prompt.push_str(&format!(
                "\n\nKeep the response near or below {max_tokens} tokens. This is a soft limit."
            ));
        }
        prompt
    }
}

#[async_trait]
impl LlmProvider for CopilotCliProvider {
    fn model_id(&self) -> &str {
        self.model.as_deref().unwrap_or("github-copilot-cli")
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        validate_request(&request)?;
        let mut command = Command::new(&self.executable);
        command
            .arg("--silent")
            .arg("--available-tools=view,grep,glob")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(model) = &self.model {
            command.arg(format!("--model={model}"));
        }

        let mut child = command.spawn().map_err(|error| UrielError::Provider {
            provider: "github-copilot-cli".into(),
            message: format!(
                "could not start '{}': {error}. Install GitHub Copilot CLI and authenticate with `copilot login`",
                self.executable.to_string_lossy()
            ),
        })?;
        let mut stdin = child.stdin.take().ok_or_else(|| UrielError::Provider {
            provider: "github-copilot-cli".into(),
            message: "Copilot CLI stdin was not available".into(),
        })?;
        stdin
            .write_all(self.prompt(&request).as_bytes())
            .await
            .map_err(|error| UrielError::Provider {
                provider: "github-copilot-cli".into(),
                message: format!("failed to send prompt to Copilot CLI: {error}"),
            })?;
        drop(stdin);

        let output = tokio::time::timeout(self.timeout, child.wait_with_output())
            .await
            .map_err(|_| UrielError::Provider {
                provider: "github-copilot-cli".into(),
                message: format!("request timed out after {} seconds", self.timeout.as_secs()),
            })?
            .map_err(|error| UrielError::Provider {
                provider: "github-copilot-cli".into(),
                message: format!("failed while waiting for Copilot CLI: {error}"),
            })?;
        if !output.status.success() {
            return Err(UrielError::Provider {
                provider: "github-copilot-cli".into(),
                message: format!(
                    "Copilot CLI exited with {}: {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
            });
        }

        Ok(CompletionResponse {
            text: response_text(&output.stdout)?,
            model: self.model_id().to_owned(),
        })
    }

    async fn extract_memories(
        &self,
        _transcript: &[MessageRecord],
    ) -> Result<Vec<MemoryCandidate>> {
        Err(UrielError::Validation(
            "Copilot CLI provider does not implement memory extraction".into(),
        ))
    }
}

fn validate_request(request: &CompletionRequest) -> Result<()> {
    if request.prompt.trim().is_empty() {
        return Err(UrielError::Validation("prompt cannot be empty".into()));
    }
    if request.json_schema.is_some() || request.temperature.is_some() {
        return Err(UrielError::Validation(
            "Copilot CLI does not support structured output or temperature through this adapter"
                .into(),
        ));
    }
    Ok(())
}

fn response_text(stdout: &[u8]) -> Result<String> {
    let text = String::from_utf8_lossy(stdout).trim().to_owned();
    if text.is_empty() {
        return Err(UrielError::Provider {
            provider: "github-copilot-cli".into(),
            message: "Copilot CLI returned an empty response".into(),
        });
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copilot_prompt_keeps_system_and_user_context_separate() {
        let provider = CopilotCliProvider::new(None, Duration::from_secs(60));
        let prompt = provider.prompt(&CompletionRequest {
            system: Some("Review carefully.".into()),
            prompt: "Do not run commands.".into(),
            json_schema: None,
            max_output_tokens: Some(128),
            temperature: None,
        });
        assert!(prompt.contains("System instructions:\nReview carefully."));
        assert!(prompt.contains("User request:\nDo not run commands."));
        assert!(prompt.contains("128 tokens. This is a soft limit."));
    }

    #[test]
    fn empty_copilot_output_is_a_provider_error() {
        assert!(response_text(b" \n").is_err());
        assert_eq!(response_text(b" answer \n").unwrap(), "answer");
    }

    #[test]
    fn copilot_rejects_unsupported_completion_options() {
        let request = CompletionRequest {
            system: None,
            prompt: "Answer".into(),
            json_schema: Some(serde_json::json!({"type": "object"})),
            max_output_tokens: None,
            temperature: None,
        };
        assert!(validate_request(&request).is_err());
    }
}
