# Deployment and Security Guide

Uriel can use SurrealDB in embedded or remote mode. This guide covers the current connection options and the security boundaries an application must provide around them.

## Choose a storage mode

| Mode | URI | Cargo feature | Suitable for |
|---|---|---|---|
| In-memory | `mem://` | `kv-mem` (default) | Tests, CI, short-lived experiments |
| Persistent embedded | `surrealkv://<path>` | `kv-surrealkv` | A single process owning a local database |
| Remote server | `ws://<host>:<port>` | `protocol-ws` | Multiple application processes connecting to a SurrealDB server |

The connection configuration and feature-gated support are defined in the [`uriel-surreal` manifest](../crates/uriel-surreal/Cargo.toml) and [`store.rs`](../crates/uriel-surreal/src/store.rs).

For local development, the repository includes a [Docker Compose service](../deploy/docker-compose.yml). Start and stop it from the repository root:

```bash
docker compose -f deploy/docker-compose.yml up -d
docker compose -f deploy/docker-compose.yml ps
docker compose -f deploy/docker-compose.yml logs surrealdb
docker compose -f deploy/docker-compose.yml down
```

The Compose file persists database data in the `uriel-surreal-data` volume. Stopping the service does not remove that volume. The repository does not currently provide automated backup or restore tooling.

## Protect remote deployments

The included Compose configuration is for local development, not a production security baseline:

- It publishes the database port and binds SurrealDB to the container network.
- Its default credentials are `root` / `secret`; replace them before any use beyond a trusted local environment.
- It uses the floating `latest` image tag; pin and validate a specific SurrealDB 4.x image version for repeatable deployments.
- It does not configure TLS, network policy, backups, or application-level user authorization.

Before making a remote service reachable, use strong credentials, restrict network access with firewall or private-network controls, configure an appropriate TLS boundary, and follow SurrealDB's deployment guidance for production. Do not expose the development service directly to an untrusted network.

`AuthConfig` currently supplies root credentials for the WebSocket connection. It is not a per-agent identity or authorization system. The `AgentContext` passed to Uriel APIs is caller-provided data, not proof of identity. A host application must authenticate callers, derive agent identity and room membership from trusted state, authorize every operation, and avoid sharing root credentials with agents.

## Embedded database ownership

Treat a `surrealkv://` database path as owned by one running process. Do not point multiple independent processes at the same embedded database path; use a SurrealDB server for multi-process access. Call `SurrealStore::shutdown` during orderly shutdown so embedded writes are flushed and locks are released.

## Embedding compatibility

On connection, Uriel checks the stored schema metadata against the configured embedding model ID and dimension. A mismatch fails rather than silently mixing incompatible vectors.

- Use the same embedder configuration when reopening an existing database.
- Use a separate database/namespace when experimenting with a different embedding space.
- Plan a deliberate migration and re-embedding procedure before changing models for data you need to preserve; no re-embedding utility is included yet.

See the [consolidated schema migration](../schema/0002_core_schema.surql), [`ensure_schema`](../crates/uriel-surreal/src/migrate.rs), and [`ConnectConfig`](../crates/uriel-surreal/src/store.rs).

## Operational limits to account for

- The embedded `BroadcastEventBus` is bounded and transient. It is not a durable event log, and disconnected consumers cannot replay events.
- WebSocket support enables a remote database connection. The current crate exposes `LIVE SELECT` SQL helpers but does not provide a remote live-query event stream.
- `MemoryStore` and room APIs do not replace authentication, authorization, backups, monitoring, rate limits, or deployment hardening.
- The local deterministic embedder is useful for tests and lexical feature hashing; it is not a substitute for evaluating semantic retrieval quality on the target workload.

For integration patterns, see the [integration guide](./integration-guide.md). For crate features and tests, see [Build and test](../README.md#build-and-test).
