# Security Policy

## Supported scope

The repository's Rust crates, schema, Docker example, and maintained
documentation are in scope. The local development Compose service is not a
production security baseline.

## Reporting vulnerabilities

Do not publish secrets or exploit details in public issues. Report suspected
vulnerabilities privately to the repository maintainers through the project's
designated private security contact. Include:

- affected crate, file, or deployment mode;
- minimal reproduction;
- expected and actual behavior;
- data or privilege exposure;
- suggested mitigation if known;
- whether the report is time-sensitive.

The maintainer team should acknowledge the report, assess severity, prepare a
fix and test, coordinate disclosure timing, and publish a clear advisory when
appropriate. A report may be declined if it is outside project scope or lacks
adequate evidence.

## Current security boundaries

- `AgentContext` is caller-provided and does not prove identity.
- `AuthConfig` is database authentication, not per-agent authorization.
- `Visibility` and room membership need host-enforced authorization.
- The embedded event bus is transient and not a durable audit log.
- Development credentials must not be reused for remote deployments.
- Graph state must not contain credentials or private data.
- Source, database, and deployment mutations require human approval.

## Hardening checklist

Before exposing Uriel beyond a trusted process:

- authenticate callers;
- derive room membership and agent identity from trusted state;
- authorize every read and mutation;
- restrict SurrealDB network access;
- use strong secrets and TLS;
- pin dependency and container versions;
- add rate limits and operational metrics;
- test cross-room and cross-tenant isolation;
- define backup, restore, and incident procedures;
- test migrations and embedding model changes.

Do not claim production readiness until these controls are implemented and
verified for the intended deployment.
