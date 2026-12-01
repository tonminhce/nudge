# Nudge Server Logging System

## What system/approach is used

The server crate (`rust/crates/server`) uses **`tracing`** as the sole logging API, backed at runtime by **`tracing-subscriber`**. The subscriber is a console `fmt` sink initialized once in `main::init_tracing()`, with verbosity controlled via the standard `TRACING_LEVEL` filter parsed through `tracing_subscriber::EnvFilter` (falling back to `"info"`).

No other Rust crate in this workspace initializes a global logger or formatter; the client crates (`front-app`, `front-core`, `front-ui`, `core`) do not reference `tracing`. All log output therefore comes from the single Axum server process.

## Key files and packages

Core setup remains unchanged:

- `rust/crates/server/src/main.rs` — defines `init_tracing()` that builds an `EnvFilter` from `TRACING_LEVEL` (defaulting to `"info"`) and registers a plain-formatted `tracing_subscriber::fmt` subscriber.

There are exactly **24 files** in `rust/crates/server/src/` that currently call `tracing::(info|warn|error|debug)!`; no file outside the server crate imports tracing. Callers are concentrated across the same subsystems as before, plus recent additions under auth, metadata/events, and workflow/condition handling.

Representative high-signal callers include:

- `workflow/dispatcher.rs` — `warn!` when trigger filters fail to evaluate, `debug!` for filter error messages with `error = %error_message`, `info!` on successful dispatch passes (`jobs_requeued`, `runs_stale`, `triggers_listening` KVs), and `error!` on persistent dispatch failures.
- `workflow/condition_service.rs` — warns when expression evaluation returns `false`, and warns on evaluator panics.
- `webhook/dispatch.rs` — warns when a webhook subscription lacks a resolved role mask.
- `metadata/api/events.rs` — event-stream related trace points (in addition to the handlers under `metadata/api.rs`, which build nested DTOs for page layout fields but do not emit tracing events themselves).
- Auth/session, account-tokens, workspace_lifecycle, api_rate_limit/middleware, email service/worker/sender, secure_http/client, routes/health, standard_application, workspace_migrations/*, and auth/error all follow the established pattern of tracing request boundaries, operation outcomes, and infra failure paths.

### New logging activity around public auth mutations

The public GraphQL mutations `signIn(email,password)` and `getAuthTokensFromLoginToken(loginToken,origin)` (exposed via the public dispatch alongside `getPublicWorkspaceDataByDomain`) introduce a new endpoint path for parity tooling. The parity harness captures these flows exclusively through wire artifacts — there is no corresponding `tracing` emission in the mutation handlers or dispatch code identified in the change set. The existing `/metadata` / `/rest/` capture filter was extended to also include `/graphql` so that `FindManyPeople` requests sent to `/graphql` (rather than `/metadata`) are recorded alongside the sign-in sequence.

## Architecture and conventions

### Initialization

`init_tracing()` builds an `EnvFilter` from `TRACING_LEVEL` (via `try_from_default_env()`) and falls back to `"info"`. The entire initialization runs during process startup before the HTTP server and worker loops are started. There are no multiple subscriber branches, JSON formatting layers, file sinks, or enrichment layers visible — just a plain-formatted console subscriber.

### Structured fields

Log records use tracing's key-value field API (`tracing::info!(key = value, ...)`). Values that should be redacted or formatted specially propagate error values via the `%error` directive rather than printing them directly. Conventions observed across the codebase include named KV pairs such as `to`, `subject`, `code`, `error_kind`, `delivery_id`, `endpoint_path`, `request_id`, `workspace_id`, `workflow_id`, `workflow_run_id`, `application_id`, `event`, `runs_stale`, `jobs_requeued`, and `triggers_listening`. Error values are consistently propagated with the `%error` directive in infrastructure-level paths.

The workflow dispatcher notably uses a dedicated constant field name `WORKFLOW_DISPATCH_EVENT` as a structured tag alongside its KVs in several trace lines, serving as a grouping key in the otherwise flat text output.

### Log levels observed in the codebase

| Level | Typical use | Representative locations |
|-------|-------------|--------------------------|
| `trace!` | not seen | — |
| `debug!` | internal diagnostics, filter-error detail | `metadata/cache.rs`, `query/runner/rls.rs`, `workflow/dispatcher.rs` (filter eval error messages) |
| `info!` | lifecycle/success indicators | server start/listen, worker installed, request/response outcomes, outbound HTTP results, Standard App catalogue seeding, file cleanup removal counts, workflow pass completion (`jobs_requeued`, `runs_stale`), event batching (`triggers_listening`) |
| `warn!` | recoverable failures / unexpected-but-handled inputs | email sender warnings, webhook retries, stale-file-cleanup errors, deferred migration pass failures, blocked outbound HTTP requests, email worker claim/delivery/prune failures (with `error_kind`), `webhook/service` dispatch path warnings, record mutation filtering to shared-only metadata, unbound webhook roles, workflow trigger filter evaluation failure |
| `error!` | unrecoverable/infrastructure failures | DB health-check, Redis failure, SMTP send failures, unexpected branch in `auth/error.rs`, signal-handler install failures, webhook dispatch/send failures, API rate-limit bucket unavailability/failure, workflow run creation/persistence failures, event-stream persistence errors |

### Outbound observability

The `secure_http/client` module logs outbound HTTP calls using dedicated message prefixes: `"Outbound HTTP request:"` followed by concatenated attributes, and `"Outbound HTTP outcome: {line}"` at either `warn!` or `info!` depending on response success so the outcome line itself is always present but the level distinguishes it.

## Conventions and constraints

- **Single entrypoint**: The tracing subscriber is configured once in `main::init_tracing()` and there is no re-initialization path elsewhere in the code.
- **Console-only sink**: The subscriber is `tracing_subscriber::fmt().with_env_filter(filter).init()` — no layered subscribers (e.g., JSON formatters, file sinks, OTLP exporters) are configured.
- **Verbosity via environment**: Log severity is tuned exclusively through the `TRACING_LEVEL` environment variable (consumed by `EnvFilter::try_from_default_env()`); the default is `info`.
- **Fields over formatted strings for machine-readable data**: Record identifiers (`workspace_id`, `workflow_id`, `workflow_run_id`), endpoint/request identity (`endpoint_path`, `request_id`), domain classification (`error_kind`, `rate_limit_code`, `event`), and outcome counters (`runs_stale`, `jobs_requeued`, `triggers_listening`) are attached as named key-value pairs using tracing macro syntax rather than interpolated into the message string alone.
- **Error values are propagated with `%error`**: Infrastructure and service-layer trace points consistently propagate the first KV pair as `%error` / `error = %message` so downstream tooling can match on structured error fields.
- **Levels are chosen descriptively**, not programmatically: the mapping of `info` vs `warn` vs `error` reflects human-written judgment about recoverability; there is no central enum or utility that derives a level automatically.

There is no cross-cutting logging middleware in the server crate, no per-module log-level selection, no automatic correlation/request ID injection, and no file/remote sinks — all logs are emitted to stderr/stdout as plain text.