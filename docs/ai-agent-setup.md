# AI Agent Setup Guide

This guide helps Claude Code, Codex CLI, and compatible coding agents work
efficiently in the Uriel repository. It describes repository-local guidance;
install the agent product separately using its official instructions.

## 1. Start at the repository root

```bash
cd /path/to/uriel-wisdom
git status --short
rustc --version
cargo test -p uriel-engine --test graph
```

Starting at the root helps tools discover `AGENTS.md`, Claude project guidance,
and the repository-local skills. Do not remove or overwrite existing worktree
changes.

The project is Rust edition 2024 and uses the toolchain pinned in
[`rust-toolchain.toml`](../rust-toolchain.toml). The first Cargo command may
download the configured toolchain if it is not installed.

## 2. Claude Code

Claude Code discovers project skills from `.claude/skills/<skill-name>/SKILL.md`.
This repository includes:

- `CLAUDE.md` for short always-on project guidance;
- `.claude/skills/uriel-contributor/SKILL.md` for the detailed task workflow.

From a Claude Code session in the repository:

```text
/uriel-contributor
```

Or ask for a task in ordinary language and explicitly reference the skill if
needed. Verify visibility with Claude Code's skill picker or `/skills` where
available. Project instructions and permissions remain subject to the
developer's Claude Code configuration.

Official references:

- [Claude Code skills](https://code.claude.com/docs/en/skills)
- [Claude Code memory and project instructions](https://code.claude.com/docs/en/memory)

## 3. Codex CLI

Codex scans repository-local skills under `.agents/skills/`. This repository
includes:

- `AGENTS.md` for repository-wide coding instructions;
- `.agents/skills/uriel-contributor/SKILL.md` for the task workflow;
- `agents/openai.yaml` for optional UI display metadata.

From Codex CLI in the repository:

```text
/skills
$uriel-contributor
```

Codex CLI versions from 0.176.0 may omit skill descriptions from the model's
initial skill list by default. Explicitly invoking `$uriel-contributor` avoids
relying on description-based discovery. If a changed skill does not appear,
restart Codex.

Official references:

- [Codex skills](https://developers.openai.com/codex/skills/)
- [AGENTS.md guidance](https://developers.openai.com/codex/guides/agents-md/)
- [Agent Skills standard](https://agentskills.io/specification)

## 4. Use Uriel's current capabilities

| Need | Current code/API | Notes |
|---|---|---|
| Private work | `ThinkingSession` | Thoughts are private until promoted |
| Shared deliberation | `DiscussionRoom` | Messages, relations, decisions, votes, phase changes |
| Decision evaluation | `VoteTally`, `evaluate_consensus` | Policies include majority, unanimous, quorum, moderator |
| Workflow graph | `GraphBuilder`, `GraphNode`, `GraphRouter`, `StateGraph` | Fixed/conditional edges, fan-out, cycle limits, checkpoints |
| Local checkpoints | `InMemoryCheckpointStore` | Process memory only; not persistent across restarts |
| Offline provider | `DeterministicEmbedder` | Useful for tests and experiments, not a semantic-quality claim |
| Storage | `MemoryStore`, `SurrealStore` | `mem://` is easiest for tests; SurrealKV/WebSocket are feature-gated |

Use source, tests, and current API definitions as the authority. The roadmap
may describe future work, including MCP, a context builder, persistent graph
checkpoints, durable events, or hosted model adapters; verify before relying
on any item.

## 5. Fast repository workflow

### Map a task

1. Read `AGENTS.md`, `CONTRIBUTING.md`, and the relevant guide.
2. Search for the symbol or behavior in source and tests.
3. Identify existing patterns and the smallest affected crate.
4. Decide how to reproduce the bug or prove the feature.

### Implement

- Keep changes surgical and compatible with existing traits.
- Add behavior tests that fail before the change.
- Avoid credentials, private prompts, personal data, and network dependencies.
- Keep graph state small, serializable, and secret-free.
- Respect host-owned authentication and authorization.

### Validate

```bash
# Example: graph runtime work
cargo test -p uriel-engine --test graph

# Broader verification
cargo test --workspace --all-targets
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Run the narrow test first. If a command fails because a package is unavailable,
report that explicitly instead of claiming success. Do not install or add
dependencies unless the task needs them.

### Report

Summarize the behavior changed, files affected, exact commands and outcomes,
API or migration impacts, and remaining limitations. Never claim a test,
benchmark, security review, or deployment ran without evidence.

## 6. Human approval and repository safety

Agents can inspect, plan, edit, and test within the user's task. Ask before:

- commits, pushes, releases, or publication;
- destructive commands or git history changes;
- database migrations or data deletion;
- credentials or secret handling;
- deployment or unrequested network actions;
- authorization-policy changes.

Do not reset, clean, or revert unrelated work. If the task conflicts with
existing changes, inspect and preserve them; ask if safe integration is unclear.

## 7. Offline first

Most source and test work requires no model API key. Start with the workspace's
deterministic provider and in-memory database tests. Optional FastEmbed may
download model files. Remote SurrealDB requires the relevant Cargo feature,
server access, and credentials; do not enable or use it without a concrete need
and appropriate approval.
