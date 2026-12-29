# Uriel CLI

The `uriel` binary provides a small reasoning workflow over Uriel's bounded
conversation API. Its only generation backend currently invokes the separately
installed [GitHub Copilot CLI](https://docs.github.com/en/copilot/github-copilot-in-the-cli).
Uriel does not start or manage a general-purpose agent runtime.

## Setup and usage

Install and authenticate GitHub Copilot CLI using its official instructions,
then verify that `copilot` is available on `PATH` and run `copilot login`.
From the Uriel repository:

```bash
cargo run -p uriel-cli -- reason --depth quick "Explain this code path"
cargo run -p uriel-cli -- reason --show-reviews "Review this design"
printf '%s' "What are the risky assumptions here?" | cargo run -p uriel-cli -- reason
```

`reason` accepts a prompt argument or reads the prompt from standard input.
Deliberate mode is the default and makes three sequential requests: analyst,
skeptic, then synthesis. It prints only synthesis unless `--show-reviews` is
set. `--depth quick` makes one request. Both modes use a 512-token soft output
target; the CLI backend cannot enforce a hard model output-token limit.

Run `cargo run -p uriel-cli -- reason --help` for the supported options:

- `--depth quick|deliberate`
- `--model <MODEL>` to select a Copilot CLI model; otherwise its configured
  default is used
- `--timeout-seconds <SECONDS>` for a per-request timeout (default: 300)
- `--show-reviews` to print the deliberate-mode analysis and critique as well
  as the final synthesis

The prompt, selected model, and timeout are not credentials. Authentication is
handled by Copilot CLI; Uriel does not accept or store a Copilot token.

## Data handling and limits

- Uriel creates a `mem://` SurrealDB store for each invocation. The room and
  transcript are not persisted by Uriel after the process exits.
- Prompts are passed to Copilot CLI through stdin rather than command-line
  arguments. Copilot CLI may retain its own session data; its account, CLI, and
  service policies govern that retention.
- The backend makes Copilot's `view`, `grep`, and `glob` tools available for
  local repository context, and does not enable its shell or file-writing
  tools. Any prompt or repository content read by the model is sent to GitHub
  Copilot. Do not include sensitive content unless that handling is acceptable.
- Deliberate mode spends three provider requests; quick mode spends one.
  Copilot plan access and quotas vary and are controlled by GitHub, including
  for Copilot Free.
- The requested output-token budget is advisory because the Copilot CLI
  interface used here does not expose a hard generation cap.
- This CLI does not implement memory extraction, durable sessions, local model
  inference, tool execution, task scheduling, or general provider selection.

If `copilot` is missing or unauthenticated, Uriel returns the underlying
provider failure instead of substituting an offline answer.
