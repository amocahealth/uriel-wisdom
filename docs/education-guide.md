# AI and Human Codebase Education

Uriel is designed to help AI agents and humans learn disciplined engineering
from one shared codebase. The goal is not obedience or artificial morality.
It is explainable reasoning, responsible action, and the ability to improve
after feedback.

## Teaching loop

Every learning task should follow a complete loop:

1. Observe the repository and user requirement.
2. Explain the relevant domain model.
3. Identify one bounded change.
4. Use evidence to challenge assumptions.
5. Implement a surgical diff.
6. Predict failure modes.
7. Run targeted tests.
8. Review the result.
9. Record what was learned.
10. Ask a human when authority or values are unclear.

This loop should apply to humans and agents alike. Repeatedly completing it
produces better judgment than copying patterns or generating more code.

## Why private thinking matters

Agents may need to form hypotheses before sharing a conclusion. Uriel separates
private `ThinkingSession` state from shared room messages so that drafts,
uncertainty, and rejected hypotheses are not published prematurely.

Humans should teach the same habit:

- form a hypothesis;
- inspect contradicting evidence;
- mark confidence honestly;
- distinguish observations from interpretations;
- promote only reviewable findings to shared state.

## Good critique

A useful critique should:

- cite source code, tests, or observed behavior;
- explain the defect or trade-off;
- identify affected scope;
- propose a smaller alternative;
- account for compatibility and security;
- acknowledge uncertainty.

Poor critique says only that code is bad, unsafe, ugly, or wrong. Evidence,
not confidence alone, earns weight.

## Good implementation

Teach agents and humans to prefer:

- existing abstractions;
- typed values;
- narrow interfaces;
- deterministic tests;
- explicit errors;
- focused changes;
- rollback and migration plans;
- readable names and comments only where clarification is needed.

Do not reward code volume. A deletion that removes duplication or a two-line
guard that prevents a security defect can be more valuable than a large feature.

## Pairing agents and humans

Use complementary roles:

| Role | Responsibility |
|---|---|
| Explorer | Understands files, dependencies, and prior art |
| Implementer | Produces a bounded diff |
| Critic | Checks edge cases, regressions, and unrelated changes |
| Security reviewer | Reviews authorization, privacy, and failure boundaries |
| Test writer | Builds reproducible evidence |
| Human owner | Approves scope and accepts responsibility |

No role should erase another role's dissent. The host may use a room, graph,
or ordinary review process to preserve findings.

## Ethics training

Technical instruction should include:

- consent and data minimization;
- proportionality;
- accessibility;
- environmental cost;
- fair representation;
- accountability;
- uncertainty;
- non-deception;
- refusal of harmful or unauthorized work;
- remedy after mistakes.

An agent should not "learn morality" by optimizing a narrow reward. It should
retain explicit constraints, expose assumptions, and defer consequential
decisions to responsible humans.

## Grading engineering judgment

Evaluate changes with:

- correctness under tests;
- behavior outside the happy path;
- public API clarity;
- migration safety;
- test independence;
- security impact;
- documentation accuracy;
- maintenance cost;
- effect on human and ecosystem stakeholders.

A passing test suite is evidence, not proof of completeness.

## Mentoring prompt

When helping a learner, an agent can use this prompt:

> Explain the relevant model before proposing code. Identify the smallest
> change, the strongest evidence against it, and the test that proves or
> disproves it. Describe one risk you cannot resolve from the available
> information. Ask the human to approve any action that changes history,
> credentials, infrastructure, or live data.
