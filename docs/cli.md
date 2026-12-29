# Uriel CLI

The `uriel` binary provides a small reasoning workflow over Uriel's bounded
conversation API. Choose a hosted model API or an installed provider CLI with
`--provider`. Uriel does not start or manage a general-purpose agent runtime.

## Setup and usage

The default provider remains the installed
[GitHub Copilot CLI](https://docs.github.com/en/copilot/github-copilot-in-the-cli).
Install and authenticate the CLI with `copilot login`. Examples:

```bash
cargo run -p uriel-cli -- reason --depth quick "Explain this code path"
cargo run -p uriel-cli -- reason --provider claude-api --model "$CLAUDE_MODEL" "Review this design"
cargo run -p uriel-cli -- reason --provider gemini-api --model "$GEMINI_MODEL" "Review this design"
cargo run -p uriel-cli -- reason --provider vertex-ai --model "$VERTEX_MODEL" "Review this design"
cargo run -p uriel-cli -- reason --provider codex-cli --depth quick "Summarize this repository"
```

`reason` accepts a prompt argument or reads the prompt from standard input.
Deliberate mode is the default and makes three sequential requests: analyst,
skeptic, then synthesis. It prints only synthesis unless `--show-reviews` is
set. `--depth quick` makes one request.

Run `cargo run -p uriel-cli -- reason --help` for the supported options:

- `--provider copilot-cli|claude-api|claude-code|gemini-api|gemini-cli|vertex-ai|codex-cli`
- `--depth quick|deliberate`
- `--model <MODEL>` is required for direct APIs; CLI providers use their
  configured default if omitted
- `--timeout-seconds <SECONDS>` for a per-request timeout (default: 300)
- `--show-reviews` to print the deliberate-mode analysis and critique as well
  as the final synthesis

## Authentication

- **Claude API:** set `ANTHROPIC_API_KEY`; create the key through Anthropic's
  [Claude Console](https://console.anthropic.com/). Select a supported model
  from the [Messages API](https://docs.anthropic.com/en/api/messages) with
  `--model`.
- **Claude Code CLI:** install and authenticate the
  [Claude Code CLI](https://code.claude.com/docs/en/headless). Uriel invokes it
  in bare plan mode with only `Read`, `Glob`, and `Grep` tools.
- **Gemini API:** set `GEMINI_API_KEY` from
  [Google AI Studio](https://aistudio.google.com/), then select a supported
  model from the [Gemini API](https://ai.google.dev/api/generate-content).
- **Gemini CLI:** install and authenticate
  [Gemini CLI](https://github.com/google-gemini/gemini-cli). Uriel requests
  plan mode, sandboxing, and text output.
- **Vertex AI:** select a supported model from the
  [Google Cloud Gemini model API](https://docs.cloud.google.com/gemini-enterprise-agent-platform/reference/models/inference),
  configure Google
  [Application Default Credentials](https://cloud.google.com/docs/authentication/application-default-credentials),
  set `GOOGLE_CLOUD_PROJECT`, optionally set `GOOGLE_CLOUD_LOCATION` (defaults
  to `global`), and select a model. ADC may use local `gcloud` user credentials,
  workload identity, or a credential file configured outside the repository.
- **Codex CLI:** install and authenticate
  [Codex CLI](https://developers.openai.com/codex/cli/). Uriel uses
  `codex exec --ephemeral --sandbox read-only`.
- **Copilot CLI:** authenticate with `copilot login`; model selection is
  optional and uses the CLI's configured default when omitted.

API keys are read from environment variables, never from CLI arguments or
repository configuration. Uriel does not persist them. Do not paste credentials
into prompts or commit credential files.

## Data handling and limits

- Uriel creates a `mem://` SurrealDB store for each invocation. The room and
  transcript are not persisted by Uriel after the process exits.
- Prompts are sent to the selected external provider. Repository content may
  also be read by provider CLIs from the current working directory. Consider
  each provider's data-use, account, and retention policies before sending
  private code or prompts.
- The Claude Code adapter uses `--bare` so project hooks and MCP servers are
  not loaded, plus a read-only tool allowlist. The Codex adapter requests an
  ephemeral session and a read-only sandbox; review trusted-project MCP
  configuration because Codex documents that those servers can run outside
  the sandbox. Gemini CLI is run in plan mode and its sandbox, but its own
  user/project extensions and CLI configuration remain provider-managed;
  audit those settings before use.
- Copilot's allowlist contains `view`, `grep`, and `glob`; it does not request
  shell or file-writing tools.
- The prompt is written to provider stdin rather than included in process
  arguments. The CLI tools may retain their own sessions according to their
  own policies; Uriel does not control that retention.
- Deliberate mode makes three provider requests; quick mode makes one.
  Quotas, billing, and model availability are controlled by each provider.
- Direct API backends apply supported token limits and structured-output
  options. CLI backends reject unsupported temperature and schema requests
  explicitly; output limits are a soft prompt instruction for those adapters.
- This CLI does not implement durable Uriel sessions, memory extraction, local
  model inference, or scheduling. The installed provider CLIs retain their
  own behavior and configuration.

Antigravity is not invoked by Uriel. Its managed endpoint is an autonomous
agent that can execute code and use web tools in a Google-hosted sandbox;
integrate it as a separately governed agent runtime rather than silently
substituting it for a text-generation provider. See the
[Antigravity agent documentation](https://ai.google.dev/gemini-api/docs/antigravity-agent).

If a selected CLI is missing or unauthenticated, Uriel returns the provider
failure instead of substituting an offline answer.
