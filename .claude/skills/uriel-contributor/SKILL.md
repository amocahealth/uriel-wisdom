---
name: uriel-contributor
description: Work safely and efficiently in the Uriel Rust codebase, using its current graph, deliberation, memory, and provider APIs.
---

# Uriel contributor workflow for Claude Code

Use this skill for code, tests, documentation, architecture questions, and
repository maintenance in Uriel.

## Read project policy

1. Read `AGENTS.md`, `CONTRIBUTING.md`, and `docs/ai-agent-setup.md`.
2. Read the relevant crate and tests before suggesting or editing.
3. Use `docs/architecture.md` and `docs/integration-guide.md` for design context.
4. Follow `docs/ethics-and-stewardship.md` for privacy, agency, and safety.
5. Treat the canonical `uriel-contributor` skill in
   `.github/skills/uriel-contributor/SKILL.md` as the shared detailed workflow.

## Current feature map

- `uriel-core`: typed domain models, storage/provider traits, scoring, and
  context budget primitives.
- `uriel-engine`: `ThinkingSession`, `DiscussionRoom`, consensus, and the
  LangGraph-inspired `GraphBuilder` / `StateGraph`.
- `uriel-providers`: deterministic offline providers and optional FastEmbed.
- `uriel-surreal`: SurrealDB storage, schema migration, hybrid recall, and
  embedded broadcast events.
- `docs/self-upgrade-workflow.md`: guarded, graph-based proposal for Uriel
  repository changes. It is a design/workflow guide, not an autonomous
  mutation permission.

## Efficient task loop

1. Restate the requested behavior and define the smallest change.
2. Search for current APIs and prior art; do not assume planned roadmap items
   already exist.
3. Identify affected crate boundaries, tests, public API changes, and safety
   implications.
4. Implement one coherent change and add only focused regression tests.
5. Run the smallest relevant test, then workspace verification:

   ```bash
   cargo test -p <affected-package>
   cargo test --workspace --all-targets
   cargo fmt --all -- --check
   ```

6. Review the diff and report exact outcomes, limitations, and files changed.

## Boundaries

- Do not place credentials, private prompts, or identity tokens in graph JSON.
- Host applications must authenticate callers and enforce room/tenant policy.
- In-memory checkpoints and broadcast events are not durable storage.
- Do not claim a context builder, MCP server, persistent checkpoint adapter,
  or hosted provider exists unless verified in the current code.
- Ask for human approval before commits, pushes, destructive operations,
  migrations, deployments, credentials, or remote publication.
- Never overwrite unrelated work or silently turn a failed workflow into a
  completed one.
