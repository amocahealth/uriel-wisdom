# Agent Instructions

These instructions apply to AI coding agents working in this repository.

## Mandatory behavior

- Work autonomously only within the stated repository task.
- Read the relevant source and tests before editing.
- Make surgical changes and preserve existing behavior.
- Add focused tests for behavior that is introduced or fixed.
- Run the smallest relevant test first, then the workspace suite.
- Report validation and known limitations explicitly.
- Do not invent results, citations, benchmarks, or repository history.

## Approval boundaries

The agent must not perform these actions without explicit human approval:

- destructive git operations;
- commits, pushes, releases, or remote publication;
- credential changes or secret creation;
- database migrations or destructive data operations;
- network service deployment;
- dependency changes unrelated to a required fix;
- changes affecting authorization or privacy policy.

## Safety and privacy

- Minimize personal data and credentials in prompts, code, tests, and logs.
- Keep private thoughts private until a trusted user promotes them.
- Use scoped room and memory operations.
- Never place secrets in graph state or markdown examples.
- Stop and report rather than fabricate missing environment access.

## Documentation

Use repository-relative Markdown links for maintained docs. Keep
`README.md`, architecture, integration, and status sections consistent.

For complete contribution behavior, follow
[CONTRIBUTING.md](./CONTRIBUTING.md) and
[the contributor skill](./.github/skills/uriel-contributor/SKILL.md).
For tool-specific discovery and invocation, see
[the AI agent setup guide](./docs/ai-agent-setup.md).
