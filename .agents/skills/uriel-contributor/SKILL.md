---
name: uriel-contributor
description: Work safely and efficiently in Uriel's Rust codebase using the current graph, deliberation, memory, and provider APIs.
---

# Uriel contributor workflow for Codex

Use this skill for repository implementation, tests, documentation, review,
and architecture work.

## Load the repository guidance

- Read `AGENTS.md`, `CONTRIBUTING.md`, and `docs/ai-agent-setup.md`.
- Read relevant source and tests before editing.
- Use `docs/architecture.md` and `docs/integration-guide.md` for context.
- Follow `docs/ethics-and-stewardship.md` and the canonical
  `.github/skills/uriel-contributor/SKILL.md`.

## Current codebase map

- `uriel-core`: typed domain, async traits, scoring, context-budget primitives.
- `uriel-engine`: private thinking, discussion rooms, consensus, and
  `GraphBuilder` / `StateGraph`.
- `uriel-providers`: deterministic offline providers and optional FastEmbed.
- `uriel-surreal`: SurrealDB store, migrations, recall, and embedded events.
- `crates/uriel-engine/tests/graph.rs`: current conditional, cycle, fan-out,
  and in-memory checkpoint/resume examples.
- `docs/self-upgrade-workflow.md`: a guarded design, not permission to mutate.

## Work sequence

1. Define the exact behavior and smallest coherent scope.
2. Find the existing API pattern and affected callers/tests.
3. Identify compatibility, authorization, privacy, and failure risks.
4. Implement the change and a focused regression test.
5. Run:

   ```bash
   cargo test -p <affected-package>
   cargo test --workspace --all-targets
   cargo fmt --all -- --check
   ```

6. Review the diff and summarize tests, limitations, and changed files.

Do not treat roadmap items as implemented. Keep graph state serializable and
secret-free. Authentication and tenant/room authorization belong to the host.
Checkpoints/events are only durable if a durable adapter is implemented.

Ask before destructive git operations, commits, pushes, credentials, database
migrations, deployment, or publication. Preserve unrelated work.
