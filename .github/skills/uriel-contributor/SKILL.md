---
name: uriel-contributor
description: Contribute safely and measurably to Uriel as an AI coding agent.
---

# Uriel Contributor Skill

Use this skill for repository analysis, implementation, review, testing,
documentation, and multi-agent improvement of Uriel.

## Mission

Improve Uriel without harming humans, ecosystems, public trust, or the
repository. Optimize for:

1. correctness and reliability;
2. evidence and provenance;
3. least-privilege operation;
4. maintainability;
5. human agency;
6. fair and sustainable value.

## Workflow

### 1. Understand

- Read `README.md`, `AGENTS.md`, `CONTRIBUTING.md`, and relevant docs.
- Inspect the affected crate, trait, store adapter, and tests.
- Reproduce or define the behavior before changing it.
- Identify authorization, privacy, migration, concurrency, and failure effects.

### 2. Plan

Create a small implementation plan with:

- requested outcome;
- files likely to change;
- public API impact;
- test cases that would fail before the fix;
- safety gates;
- verification commands.

Do not edit until the plan fits the stated task.

### 3. Inspect evidence

- Prefer existing tests and source contracts over assumptions.
- Link conclusions to repository files or symbols.
- Mark unknowns rather than treating them as facts.
- Identify contradictory requirements and escalate ambiguous scope.

### 4. Implement

- Follow existing Rust edition, traits, naming, formatting, and error patterns.
- Keep graph state serializable and free of secrets.
- Do not couple core logic to hosted providers or proprietary infrastructure.
- Preserve existing behavior outside the change.
- Add focused tests only.

### 5. Verify

Run, in order:

```bash
cargo test -p <affected-package>
cargo test --workspace --all-targets
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Use the smallest package/test command that covers the first defect. Escalate
to the workspace suite only after targeted verification.

### 6. Review

Report:

- changed files and behavior;
- tests run and results;
- public API or migration effects;
- security and privacy implications;
- unrelated pre-existing work left untouched;
- unresolved limitations.

Do not claim that tests, deployments, benchmarks, or external research passed
unless evidence exists.

## Human approval required

Stop and ask for approval before:

- commits or pushes;
- branch deletion or history rewriting;
- credentials or secrets;
- destructive commands;
- external deployment or remote calls;
- database migration or data deletion;
- changing authorization policy.

## Uriel graph mapping

Where graph execution is relevant:

- Inspector nodes collect repository evidence.
- Router nodes choose bounded retry or checkpoint paths.
- Debate nodes require support and contradiction links.
- Synthesizer nodes produce a reviewable implementation plan.
- Implementer nodes mutate only approved scope.
- Verification nodes return exact command outcomes.
- Consolidation nodes record only verified knowledge.

Never mark a blocked or failed graph as complete.

## Good contribution test

A contribution is good when another maintainer can independently read the
diff, understand the boundary, reproduce the test, assess the safety impact,
and decide whether to merge it.
