use std::ffi::OsString;
use std::process::{Output, Stdio};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};
use uriel_core::{
    CompletionRequest, CompletionResponse, LlmProvider, MemoryCandidate, MessageRecord, Result,
    UrielError,
};

#[derive(Debug, Clone, Copy)]
pub enum AgentCliBackend {
    ClaudeCode,
    GeminiCli,
    CodexCli,
}

impl AgentCliBackend {
    fn executable(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude",
            Self::GeminiCli => "gemini",
            Self::CodexCli => "codex",
        }
    }

    fn provider_id(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code-cli",
            Self::GeminiCli => "gemini-cli",
            Self::CodexCli => "codex-cli",
        }
    }

    fn default_model_id(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code-configured-model",
            Self::GeminiCli => "gemini-cli-configured-model",
            Self::CodexCli => "codex-cli-configured-model",
        }
    }
}

pub struct AgentCliProvider {
    backend: AgentCliBackend,
    model: Option<String>,
    timeout: Duration,
}

impl AgentCliProvider {
    pub fn new(backend: AgentCliBackend, model: Option<String>, timeout: Duration) -> Result<Self> {
        if model.as_ref().is_some_and(|model| model.trim().is_empty()) {
            return Err(UrielError::Validation(
                "CLI model name cannot be empty".into(),
            ));
        }
        Ok(Self {
            backend,
            model,
            timeout,
        })
    }

    fn arguments(&self) -> Vec<OsString> {
        let mut args: Vec<OsString> = match self.backend {
            AgentCliBackend::ClaudeCode => [
                "--bare",
                "--permission-mode",
                "plan",
                "--tools",
                "Read,Glob,Grep",
                "--output-format",
                "text",
                "--print",
                "Answer the request supplied on standard input. Do not modify files.",
            ]
            .into_iter()
            .map(OsString::from)
            .collect(),
            AgentCliBackend::GeminiCli => [
                "--prompt",
                "Answer the request supplied on standard input. Do not modify files.",
                "--approval-mode",
                "plan",
                "--sandbox",
                "--output-format",
                "text",
            ]
            .into_iter()
            .map(OsString::from)
            .collect(),
            AgentCliBackend::CodexCli => [
                "exec",
                "--ephemeral",
                "--sandbox",
                "read-only",
                "--json",
                "Answer the request supplied on standard input. Do not modify files.",
            ]
            .into_iter()
            .map(OsString::from)
            .collect(),
        };
        if let Some(model) = &self.model {
            args.push(OsString::from("--model"));
            args.push(OsString::from(model));
        }
        args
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
impl LlmProvider for AgentCliProvider {
    fn model_id(&self) -> &str {
        self.model
            .as_deref()
            .unwrap_or_else(|| self.backend.default_model_id())
    }

    async fn complete(&self, request: CompletionRequest) -> Result<CompletionResponse> {
        if request.prompt.trim().is_empty() {
            return Err(UrielError::Validation("prompt cannot be empty".into()));
        }
        if request.json_schema.is_some() || request.temperature.is_some() {
            return Err(UrielError::Validation(format!(
                "{} does not support structured output or temperature through this adapter",
                self.backend.provider_id()
            )));
        }

        let mut command = Command::new(self.backend.executable());
        command
            .args(self.arguments())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let child = command.spawn().map_err(|error| UrielError::Provider {
            provider: self.backend.provider_id().into(),
            message: format!(
                "could not start '{}': {error}. Install and authenticate that provider's CLI",
                self.backend.executable()
            ),
        })?;
        let output =
            wait_for_output(child, self.prompt(&request), self.timeout, self.backend).await?;
        if !output.status.success() {
            return Err(provider_error(
                self.backend,
                format!(
                    "CLI exited with {}: {}",
                    output.status,
                    String::from_utf8_lossy(&output.stderr).trim()
                ),
            ));
        }
        let text = match self.backend {
            AgentCliBackend::CodexCli => codex_response(&output.stdout)?,
            AgentCliBackend::ClaudeCode | AgentCliBackend::GeminiCli => {
                nonempty_response(&String::from_utf8_lossy(&output.stdout), self.backend)?
            }
        };
        Ok(CompletionResponse {
            text,
            model: self.model_id().to_owned(),
        })
    }

    async fn extract_memories(
        &self,
        _transcript: &[MessageRecord],
    ) -> Result<Vec<MemoryCandidate>> {
        Err(UrielError::Validation(format!(
            "{} does not implement memory extraction",
            self.backend.provider_id()
        )))
    }
}

async fn wait_for_output(
    mut child: Child,
    prompt: String,
    timeout: Duration,
    backend: AgentCliBackend,
) -> Result<Output> {
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| provider_error(backend, "provider CLI stdin was not available"))?;
    let output = tokio::time::timeout(timeout, async move {
        stdin.write_all(prompt.as_bytes()).await?;
        drop(stdin);
        child.wait_with_output().await
    })
    .await
    .map_err(|_| {
        provider_error(
            backend,
            format!("request timed out after {} seconds", timeout.as_secs()),
        )
    })?
    .map_err(|error| provider_error(backend, error.to_string()))?;
    Ok(output)
}

fn codex_response(stdout: &[u8]) -> Result<String> {
    let mut final_message = None;
    for line in stdout.split(|byte| *byte == b'\n') {
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let event: Value = serde_json::from_slice(line)
            .map_err(|error| provider_error(AgentCliBackend::CodexCli, error.to_string()))?;
        if event.get("type").and_then(Value::as_str) == Some("item.completed")
            && event
                .get("item")
                .and_then(|item| item.get("type"))
                .and_then(Value::as_str)
                == Some("agent_message")
        {
            final_message = event
                .get("item")
                .and_then(|item| item.get("text"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
        }
        if event.get("type").and_then(Value::as_str) == Some("turn.failed") {
            let detail = event
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
                .unwrap_or("Codex turn failed");
            return Err(provider_error(AgentCliBackend::CodexCli, detail));
        }
    }
    nonempty_response(
        final_message.as_deref().unwrap_or_default(),
        AgentCliBackend::CodexCli,
    )
}

fn nonempty_response(text: &str, backend: AgentCliBackend) -> Result<String> {
    let text = text.trim().to_owned();
    if text.is_empty() {
        return Err(provider_error(backend, "CLI returned an empty response"));
    }
    Ok(text)
}

fn provider_error(backend: AgentCliBackend, message: impl Into<String>) -> UrielError {
    UrielError::Provider {
        provider: backend.provider_id().into(),
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args_for(backend: AgentCliBackend) -> Vec<String> {
        AgentCliProvider::new(backend, None, Duration::from_secs(30))
            .unwrap()
            .arguments()
            .into_iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn cli_profiles_request_read_only_execution() {
        let claude = args_for(AgentCliBackend::ClaudeCode);
        assert!(claude.contains(&"--bare".into()));
        assert!(claude.contains(&"Read,Glob,Grep".into()));
        assert!(!claude.iter().any(|arg| arg == "Bash" || arg == "Edit"));

        let gemini = args_for(AgentCliBackend::GeminiCli);
        assert!(gemini.contains(&"--approval-mode".into()));
        assert!(gemini.contains(&"plan".into()));
        assert!(gemini.contains(&"--sandbox".into()));

        let codex = args_for(AgentCliBackend::CodexCli);
        assert!(codex.contains(&"--ephemeral".into()));
        assert!(codex.contains(&"--sandbox".into()));
        assert!(codex.contains(&"read-only".into()));
    }

    #[test]
    fn codex_jsonl_returns_last_agent_message_and_surfaces_failures() {
        let output = b"{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"First\"}}\n{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"Final\"}}\n";
        assert_eq!(codex_response(output).unwrap(), "Final");

        let failed = b"{\"type\":\"turn.failed\",\"error\":{\"message\":\"sandbox failed\"}}\n";
        assert!(codex_response(failed).is_err());
    }
}
