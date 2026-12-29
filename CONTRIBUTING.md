# Contributing to Uriel

Uriel welcomes contributions from humans and AI agents. Contributions must
preserve human control, evidence, safety, licensing, and the reproducibility
of the Rust workspace.

## Before editing

1. Read the [README](./README.md), [architecture guide](./docs/architecture.md),
   and [integration guide](./docs/integration-guide.md).
2. Search the existing code and tests for an established pattern.
3. State the problem, scope, affected crates, and verification plan.
4. Use the smallest coherent change that addresses the problem.
5. Ask for human approval before destructive operations, credentials,
   migrations, deployments, or remote publishing.

## Repository setup

```bash
git status --short
rustc --version
cargo test --workspace --all-targets
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

Use an isolated branch or worktree. Do not reset, clean, or revert unrelated
changes. The repository may be shared; preserve pre-existing work.

## Contribution priorities

The highest-value contributions are:

- bug fixes with a focused regression test;
- graph-runtime correctness, resume safety, and checkpoint portability;
- context budgets and memory consolidation;
- authorization and tenant-isolation tests;
- durable event delivery and recovery;
- MCP identity, scope, and mutation boundaries;
- retrieval quality benchmarks and reproducible datasets;
- documentation that makes an offline example easier to run;
- planetary-impact applications that demonstrate evidence and safety.

Avoid broad rewrites when a targeted fix is sufficient. Do not add hosted
services, proprietary providers, or dependencies unless the use case and
operational impact are documented.

## Change workflow

1. Create or update an issue describing the intended behavior.
2. Implement coherent changes in the smallest set of files.
3. Add or update focused tests.
4. Run the targeted test first.
5. Run workspace tests and formatting.
6. Review the diff for unrelated changes and generated artifacts.
7. Submit the change with evidence and explicit known limitations.

For graph-based or multi-agent work, follow the
[self-upgrade workflow](./docs/self-upgrade-workflow.md).

## Pull request checklist

Include:

- the problem and user value;
- the public API or behavior change;
- affected crates and test commands;
- compatibility or migration impact;
- privacy, authorization, and failure-mode considerations;
- remaining limitations;
- a copy of the exact validation commands.

Do not include generated credentials, database dumps, private prompts, personal
data, or unrelated artifacts.

## Agent contributions

External coding agents should use
[the Uriel contributor skill](./.github/skills/uriel-contributor/SKILL.md).
An agent may inspect, propose, test, and summarize changes, but a host must
approve repository mutation, git history changes, credentials, external
services, and publication.

No agent gets credit for work it did not perform or evidence it did not
produce. Preserve attribution for maintainers and contributors.
