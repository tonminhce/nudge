## Overview

Nudge uses a **three-tier environment-only configuration model**:

1. **Server-process configuration** — loaded from `std::env` into a single typed `Config` struct (`rust/crates/core/src/config.rs`) and shared via `AppState`.
2. **Secure-outbound HTTP client policy** — subsystem-scoped config in `rust/crates/server/src/secure_http/{client,policy}.rs`, driven by `OUTBOUND_HTTP_*` env vars, governing timeouts, redirect limits, DNS cache, proxy behavior, an allowlist of internal hosts plus a safe-mode flag.
3. **Client-side remote feature contract** — deserialized from JSON into `ClientConfig` in `front-core`, describing runtime capabilities published by the server at `<base_url>/client-config`; the wire also carries per-field display options such as `displayFormat` that drive frontend formatting (e.g. relative date rendering).
4. **Per-subsystem env-driven configs** — email (SMTP/logger), SSO providers, secure-outbound HTTP, API rate limiting, and standard-application catalogue each expose their own `from_env()` / `from_getter` constructors reading independent environment namespaces.
5. **Subsystem-scoped constants** — webhook scheduling, request timeouts, worker counts, record-export lifecycle caps, outbound HTTP defaults, page-size limits, throttler window sizes, workflow queue keys, per-group record limits, and public GraphQL root-field names are declared as `pub const`s inside the consuming module.
6. **Throttler subsystem** — shared `throttler` + API-rate-limiting modules implement per-endpoint quotas over Redis-backed token buckets, configured through the global `Config`.
7. **Standard Application Catalogue** — static-JSON bootstrap surface under `standard_application.rs` + `definitions.rs`, consuming `rust/baseline/standard-application-content-2.61.0.json`; table rows owned by workspace activation are deferred via `CATALOGUE_TABLES_OWNED_BY_WORKSPACE_ACTIVATION`.
8. **Workflow Trigger Pipeline** — process-wide dispatch loop installed unconditionally in `main()` via `install_workflow_trigger_dispatcher`; it matches database event triggers, creates durable workflow runs (deterministic IDs derived from version+event), queues them through Redis using the `WORKFLOW_RUN_QUEUE_PREFIX = "nudge:workflow:run:v1"` namespace, executes expression-driven condition filters and step filters, and persists record mutation snapshots alongside `created`/`upserted` events for ACL gating.
9. **GroupBy runner subsystem** — owns its own runner-scoped default limit `DEFAULT_RECORDS_PER_GROUP_LIMIT = 10` replacing the former inline `GROUP_BY_RECORDS_PER_GROUP_LIMIT` constant used by GraphQL's group-by output.
10. **Public metadata GraphQL mutations** — `signIn(email,password)` and `getAuthTokensFromLoginToken(loginToken,origin)` are now registered in the same public dispatcher that serves `getPublicWorkspaceDataByDomain`. Field name constants (`SIGN_IN_FIELD`, `GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD`) live in `metadata/api/handlers.rs`; the dispatcher removes the previous `OperationKind::Query` check so any public root field routes directly to `dispatch_public`, regardless of operation kind.

There is no `.env` file loader, no YAML/TOML/runtime-file parser, and no CLI argument parser. All settings come strictly from `std::env`.

## 1. Global `Config` (`rust/crates/core/src/config.rs`)

### Loading entry point

`main()` calls `nudge_core::Config::from_env()` on startup, builds `AppState`, installs the webhook dispatcher, then installs the workflow trigger dispatcher (`install_workflow_trigger_dispatcher`). Per-subsystem workers are set up through their own `init_from_env` helpers.

### Typed fields

| Area | Field(s) |
|---|---|
| Process mode | `node_env: NodeEnv` |
| Networking | `node_port`, `server_url`, `frontend_url`, cookie same-site & allowed origins |
| Postgres | `pg_database_url`, `pg_pool_max_connections` |
| Redis | `redis_url`, `redis_cache_prefix` |
| Secrets | `app_secret`, optional `encryption_key`, optional `fallback_encryption_key` |
| Token lifetimes | `access_token_expires_in_secs`, `refresh_token_expires_in_secs`, `login_token_expires_in_secs`, `workspace_agnostic_token_expires_in_secs`, `refresh_token_reuse_grace_period_secs`, **`file_token_expires_in_secs`** |
| Session lifetimes | `session_absolute_lifetime_secs`, `session_idle_timeout_secs` |
| Feature toggles | `is_cloudflare_geolocation_enabled`, `workspace_schema_ddl_locked`, `allow_requests_to_twenty_icons`, `search_ilike_fallback_timeout_ms` |
| Storage | `storage_local_path: PathBuf` defaulting to `.local-storage` |
| **API rate limiting** | `api_rate_limiting_short_ttl_in_ms`, `api_rate_limiting_short_limit`, `api_rate_limiting_long_ttl_in_ms`, `api_rate_limiting_long_limit`, `application_api_rate_limiting_ttl_in_ms`, `application_api_rate_limiting_limit` |

New field: `file_token_expires_in_secs` is parsed via `parse_duration_or("FILE_TOKEN_EXPIRES_IN", 24 * 60 * 60)`, giving File-field upload tokens a 24-hour default lifetime that can be overridden at environment-level.

Key derived values: `workspace_schema_ddl_locked` is read from `WORKSPACE_SCHEMA_DDL_LOCKED`; it gates workspace schema DDL mutations and is surfaced as `is_workspace_schema_ddl_locked` in `/client-config`.

Auth-layer boolean flags consumed locally (including by SSO): `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS`, alongside `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS`, `IS_EMAIL_VERIFICATION_REQUIRED`, `IS_MULTIWORKSPACE_ENABLED`.

### Helpers

- `require(key)` → `Error::MissingEnv(key)` when absent or empty.
- `parse_bool_or` accepts only `"true" | "1" | "false" | "0"`.
- `positive_u64_or` rejects zero.
- `parse_duration` / `parse_duration_or` accept `[digits][s|m|h|d]`; unitless integer and compound/unknown units return `None` (not failure).

### Required vs. optional

**Required at startup**: `PG_DATABASE_URL`, `REDIS_URL`, `APP_SECRET`. All other fields supply defaults (including `SERVER_URL = "http://localhost:3000"`).

### Integration with runtime state

`AppState::connect(config)` reads pool size, opens Redis, and builds `SigningKeyManager` from `app_secret` plus any encryption/fallback keys; fallback falls back to `app_secret`. The PostgreSQL pool applies `search_path TO core, public` on every new connection through an `after_connect` hook.

## 2. Subsystem-scoped configurations

### API rate-limiting (`rust/crates/server/src/api_rate_limit/mod.rs`)

The `ApiRateLimitSettings` maps directly onto six global `Config` fields and is built via `ApiRateLimitSettings::from_config(&Config)` (no `from_env`); parsed values go straight from `Config` fields rather than re-parsing env vars.

| Env var | Default | Purpose |
|---|---|---|
| `API_RATE_LIMITING_SHORT_TTL_IN_MS` | `1_000` | Per-workspace short-window TTL for API-key spenders. |
| `API_RATE_LIMITING_SHORT_LIMIT` | `100` | Allowed tokens per short window per API key. |
| `API_RATE_LIMITING_LONG_TTL_IN_MS` | `60_000` | Per-workspace long-window TTL for API-key spenders. |
| `API_RATE_LIMITING_LONG_LIMIT` | `100` | Allowed tokens per long window per API key. |
| `APPLICATION_API_RATE_LIMITING_TTL_IN_MS` | `60_000` | Cross-workspace TTL for application spenders. |
| `APPLICATION_API_RATE_LIMITING_LIMIT` | `500` | Allowed tokens for cross-workspace application bucket. |

Admission decisions use the shared `throttler` Redis Lua script; denied requests produce an `ExhaustedScope` carrying limit kind, spender type, retry-after, period unit (`second`), burst, remaining (always 0), and whether the bucket came from defaults.

### Secure-outbound HTTP policy (`rust/crates/server/src/secure_http/policy.rs` + `client.rs`)

The outbound HTTP layer owns its own configuration namespace:

| Env var | Purpose | Notes |
|---|---|---|
| `OUTBOUND_HTTP_TIMEOUT_MS` | Request timeout | Numeric duration in ms; numeric parser used. |
| `OUTBOUND_HTTP_MAX_REDIRECTS` | Redirect limit cap | Numeric, capped against `MAX_REDIRECTS = 5` during client construction. |
| `OUTBOUND_HTTP_MAX_PAYLOAD_SIZE_BYTES` | Max response body size | Numeric bytes. Defaults `50 * 1024 * 1024`. |
| `OUTBOUND_HTTP_DNS_CACHE_TTL_MS` | DNS resolution cache TTL | Numeric ms. |
| `OUTBOUND_HTTP_DNS_CACHE_CAPACITY` | DNS cache slot count | Numeric, min enforced at 1. |
| `OUTBOUND_HTTP_RESPECT_ENV_PROXY` | Honour system proxy (`https_proxy`/`http_proxy`/`no_proxy`) | `env_flag` default `true`. |
| `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` | Allow-list of trusted internal hostnames/IPs | `env_list`, comma-separated. |
| `OUTBOUND_HTTP_SAFE_MODE_ENABLED` | Safe-mode gate | `env_flag` default `true`; used by policy construction. |

Defaults live in `secure_http/client.rs` (`OUTBOUND_HTTP_DEFAULT_TIMEOUT_MS = 60_000`, `OUTBOUND_HTTP_DEFAULT_MAX_PAYLOAD_SIZE_BYTES = 50 MiB`, `MAX_REDIRECTS = 5`). Boolean parsing lives in `policy::env_flag(key, default)`, treating anything except `false`/`0` (lowercased) as truthy.

### Email (`rust/crates/server/src/email/config.rs`)

Defines `EmailSendConfig { driver, from_name, from_address, smtp }`, `SmtpTransportOptions`, `EmailDriver { Logger, Smtp }`, and `EmailConfigError`.

- Loaded via `EmailSendConfig::from_env()` → generic `from_getter(&|name| std::env::var(name).ok())`, enabling test swapping.
- Defaults: `driver = LOGGER`, `from_name = "Felix from Twenty"`, `from_address = "noreply@yourdomain.com"`, SMTP port `587`.
- SMTP host is required (`MissingHostAndPort`); user/password are paired and optional.
- Host name falls back to libc `gethostname` when `EMAIL_SMTP_NAME` is unset.
- `EMAIL_DRIVER` normalized to upper-case before matching; unknown variants return `InvalidDriver`.

### SSO (`rust/crates/server/src/auth/sso/config.rs`)

Each supported identity provider exposes its own config struct with `fn from_env() -> Option<Self>` so unsupported providers can be omitted entirely when their env vars are absent; `SsoService` consumes these optionals.

Auth-layer boolean flags are read via a local `env_flag` helper accepting only `true` / `1` for truthy: `AUTH_GOOGLE_ENABLED`, `AUTH_MICROSOFT_ENABLED`, `AUTH_SAML_ACCEPT_UNVERIFIED_ASSERTIONS`, `IS_EMAIL_VERIFICATION_REQUIRED`, `IS_MULTIWORKSPACE_ENABLED`, `IS_WORKSPACE_CREATION_LIMITED_TO_SERVER_ADMINS`.

## 3. Client-facing `ClientConfig` and field display settings (`rust/crates/front-core/src/client_config.rs`)

Describes runtime capabilities published by the server. Typed shape (serde `rename_all = "camelCase"`, `#[serde(default)]`):

| Field | Meaning |
|---|---|
| `app_version` | Server application version string |
| `auth_providers` | Arbitrary JSON describing available auth providers |
| `sign_in_prefilled` | Whether the sign-in form is pre-filled |
| `is_multi_workspace_enabled` | Multi-workspace toggle |
| `is_email_verification_required` | Enforce email verification |
| `default_subdomain`, `front_domain`, `server_url`, `public_function_domain` | Environment/tenant topology hints |
| `support`, `sentry`, `captcha`, `api`, `billing` | Provider-specific capability payloads (JSON) |
| `onboarding` | Optional capability payload |
| `is_attachment_preview_enabled` | Attachment preview toggle |
| `analytics_enabled` | Analytics toggle |
| `can_manage_feature_flags` | UI permission for flag management |
| `public_feature_flags` | Array of `Value` objects containing a `key` field; clients call `feature_enabled(&self, key)` |
| `is_cookie_session_enabled` | Cookie-based session toggle |
| `is_workspace_schema_ddl_locked` | Schema-lock hint forwarded from server `Config` |
| Calendar/messaging toggles | `is_google_calendar_enabled`, `is_google_messaging_enabled`, `is_microsoft_calendar_enabled`, `is_microsoft_messaging_enabled`, `is_imap_smtp_caldav_enabled` |
| `extra: Map<String, Value>` | Captures unknown keys for forward-compatibility |

Fetch path:
- Native (`reqwest`): `GET <base_url>/client-config`, response coerced via `error_for_status()`, bytes deserialized via `from_bytes`.
- WASM (`gloo_net`): identical URL; non-2xx status maps to `ClientError::Transport` with an `HTTP <status>` message.
- Unknown keys flatten into `extra` and do not break parsing.

Tests assert both that representative live-reference shapes parse and that an empty `{}` object yields fully defaulted values.

Field display settings are carried alongside records through the serialized `field.settings: Option<json!({...})>` wire shape (with the `RELATIVE` setting arriving as `{"displayFormat": "RELATIVE"}`), which consumers pass to date-formatting helpers to decide whether dates render as today/yesterday/timestamp-relative distances or absolute month/day/year strings.

Feature-flag usage in access context (`rust/crates/front-core/src/access_context.rs`) requires `SettingsAccessRule.required_feature` to be present and enabled in `config.public_feature_flags` for the rule to allow setting access.

## 4. GroupBy runner subsystem (runner-scoped defaults & view-filter merge)

Runner-scoped constants:

| Constant | Value | Scope |
|---|---|
| `DEFAULT_NUMBER_OF_GROUPS_LIMIT` | `50` | Hard cap on number of groups returned by groupBy queries. |
| `DEFAULT_RECORDS_PER_GROUP_LIMIT` | `10` | Replaces the old GraphQL-local `GROUP_BY_RECORDS_PER_GROUP_LIMIT`; now the canonical default applied by both GraphQL and REST groupBy output. |

Runner-scoped function `merge_group_by_view_filter(pool, schema, object_name, view_id, filter)` replaces the previous GraphQL `viewId` rejection. It queries `core.view`, validates visibility/ownership, loads `core.viewFilter` and `core.viewFilterGroup`, rebuilds nested OR/AND trees and relation-target filters (with `DOES_NOT_CONTAIN`/`IS_NOT` operand rewriting) plus any `anyFieldFilterValue` text search, and combines them with the caller-supplied filter.

GraphQL `group_by_root` now invokes this merger whenever `viewId` is passed, forwarding the merged value into `group_by_with_options`. The resolver also adds explicit `offsetForRecords` and `orderByForRecords` arguments (with default `0` offset) and passes `DEFAULT_RECORDS_PER_GROUP_LIMIT` instead of the removed inline constant.

REST groupBy in `query/entry/rest.rs` gains three new query params:
- `order_by_for_records` — parsed via `rest_parser::parse_group_order_by` and accepted through `RestError::invalid_order_by_query_param`.
- `offset_for_records` — parsed via `rest_parser::parse_limit` (defaults to `0`).
- `records_per_group` — currently left as the exported `DEFAULT_RECORDS_PER_GROUP_LIMIT` (10) in the `RestGroupByRequest` struct, with callers passing it through to the runner.

Currency aggregate names gain a sub-field suffix: `aggregate_from_name` now strips an `AmountMicros` suffix and records it as `sub_field_name = Some("amountMicros")`, producing wire shapes like `<Op><Field><SubField>` e.g. `minCurrencyAmountMicros`. GraphQL aggregate candidates emit these sub-field variants for Min/Max/Average/Sum, while total remains plain `totalCount`.

## 5. Record export subsystem constants and runtime limits

The record export subsystem declares its operational constants directly in `query/record_export.rs` rather than promoting them to global config:

| Constant | Value | Scope |
|---|---|
| `RECORD_EXPORT_PAGE_SIZE` | `1000` | Page size for bulk CSV streaming, bypassing `QUERY_MAX_RECORDS`. |
| `RECORD_EXPORT_MAX_DURATION` | `1 hour` | Hard timeout around `run_export`. |
| `RECORD_EXPORT_MAX_FILE_BYTES` | `1 GiB` | Export output cap. |
| `RECORD_EXPORT_CONNECTION_TTL_MS` | `30_000` ms | Redis lease TTL for the per-workspace active export mutex. |
| `RECORD_EXPORT_DOWNLOAD_TOKEN_TTL_SECONDS` | `60` s | Expiration window for one-time download tokens. |
| `CSV_BUFFER_BYTES` | `64 KiB` | In-memory CSV buffer before flush. |

Export concurrency is serialized per workspace via a Redis `SET ... NX PX RECORD_EXPORT_CONNECTION_TTL_MS` claim; concurrent attempts receive `GraphQlError::conflict("An export is already running in this workspace. Please wait for it to finish.")`. Active exports renew their lease every 5 seconds and drop the file on subscription teardown unless marked download-ready.

## 6. Throttler subsystem & token-bucket implementation

Shared in `throttler/mod.rs`:
- A Redis Lua script implements multi-bucket consumption atomically, supporting partial admission (controlled via `TOKEN_BUCKETS_ALLOW_PARTIAL_ARG`) and returning `{admitted_count, exhausted_bucket_position, retry_after_ms}`.
- Counter keys follow `{scope}:speed:{resource}:{operation}:{spender_type}:{spender_id_or_dash}:{window_seconds}` with `TOKEN_BUCKET_THROTTLE_KEY_PREFIX = "token-bucket"`.
- Supported counter scopes: `CounterScope::PerWorkspace` (scoped to workspace ID) and `CounterScope::CrossWorkspace` (scoped to server tag `server`).
- Window lengths must be positive (enforced by caller's `positive_u64_or` for env values); refill-per-window equals burst for simple fixed-rate speed buckets.

The API rate limiter combines two short-long windows for API-key spenders and one cross-workspace bucket for application spenders, consuming exactly one token with `allow_partial = false` (all-or-nothing across matched buckets).

## 7. Query pagination bypass convention

`FindManyArgs.should_bypass_query_max_records` is a subsystem-scoped override flag (default `false`). When true, `find_many.rs` line 385 computes `limit = args.first.or(args.last).or(DEFAULT_PAGE_SIZE)` instead of capping against `QUERY_MAX_RECORDS`, allowing record-export streams to use 1000-page batches regardless of the global query maximum.

## 8. Workflow trigger pipeline configuration

The workflow subsystem owns no top-level env vars and is installed unconditionally through the process-wide `OnceLock` dispatcher.

| Key | Value / Namespace |
|---|---|
| `WORKFLOW_RUN_QUEUE_PREFIX` | `"nudge:workflow:run:v1"` (constant in `workflow/queue.rs`) |
| Queue key patterns | `{prefix}:jobs`, `{prefix}:due`, `{prefix}:attempts`, `{prefix}:leases`, `{prefix}:receipt:{job_id}` |
| Dispatcher install gate | No env var — installed whenever Tokio handles are available; returns `bool` indicating success. |

The dispatcher loads active workflow triggers per workspace, constructs durable run IDs deterministically from workflow `version` + `event`, enqueues jobs via the Redis-backed queue with attempt/exponential-retry semantics, evaluates expression-driven conditions and step filters, and persists record-mutation snapshots (`MutationSnapshot`) through `publish_mutation_snapshots`, which translate each snapshot through `record_mutation_properties` into `RecordBroadcastEvent`s dispatched by `state.event_streams.publish_record_batch(workspace_id, object_metadata_id, action, object_name, events, schema, actor)`. Event-stream ACL evaluation applies the same role-based masking: webhooks without a resolved readable-role mask receive zero payloads; shared workloads still batch-dispatch once per subscription.

## 9. Public metadata GraphQL roots and parity tooling

`signIn` and `getAuthTokensFromLoginToken` are now listed among public metadata roots alongside `getPublicWorkspaceDataByDomain`. The dispatcher was changed from `OperationKind::Query && handlers::is_public_metadata_root_field(...)` to `handlers::is_public_metadata_root_field(...)`, removing the previous operation-kind restriction so these mutations route to the public handler just like the original query root.

Wire-capture tooling `tools/capture-reference-wire.mjs` now includes `/graphql` alongside `/metadata` and `/rest/`, so parity captures include `POST /graphql FindManyPeople` requests (previously captured by the separate `/metadata` branch, diverging from upstream's `GET /people`).

## 10. Development example env

`rust/.env.example` provides the canonical development template shipped with the crate. It documents the full required set (plus illustrative token/session/expiry values) and is intentionally not committed into production images; it supplements the source-of-truth definitions in `Config::from_env` and per-subsystem loaders.

## 11. Deployment wiring

- `rust/infra/docker-compose.yml` — development Postgres 16 and Redis 7 containers.
- `.env*` patterns are gitignored; no example `.env` is shipped (only `rust/.env.example`). Consumers export `NODE_ENV` plus the variables documented under `Config::from_env`, per-subsystem env vars, and `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6379/15` for metadata-specific tests.
- CI workflow `.github/workflows/ci.yml` sets `NGE_TEST_DATABASE_URL`, `E2E_DATABASE_URL`, and passes `PG_DATABASE_URL` / `REDIS_URL` to e2e server processes.

No YAML/TOML/env-file sources are opened at process start. All server runtime settings come strictly from `std::env`.

## Architecture and conventions

| Area | Convention |
|---|---|
| Single source of truth for cross-cutting server config | Settings shared across subsystems live in `nudge_core::Config`; they enter via `from_env()`. |
| Environment-only loading | No file I/O at config-load time; even per-subsystem configs use `from_getter` backed by `std::env::var`. |
| Fail-fast required settings | Database URL, Redis URL, application secret must be set; missing values surface `Error::MissingEnv`. |
| Typed validation at parse time | Invalid inputs become explicit error variants rather than panics. |
| Human-readable durations | Duration-like env vars accept `s/m/h/d` suffixes. |
| Encryption-key rotation | Primary `encryption_key` plus optional `fallback_encryption_key` enable zero-downtime rotation. |
| Remote client config as a capability contract | Clients never read env for product features; they deserialize `/client-config` JSON into `ClientConfig`. |
| Feature-flag discovery | Consumers call `ClientConfig::feature_enabled` against `public_feature_flags`. |
| Backward-compatible schema evolution | Unknown keys flatten into `extra`; unknown fields default false via serde `#[serde(default)]`. |
| Subsystem config isolation | Optional cross-cutting settings (email, SSO providers, secure-outbound HTTP, API rate limiting) live alongside their feature module and expose their own `from_env()` / `from_getter`. |
| Subsystem-scoped constants | Internal retry/backoff/policy/queue-duration/export-lifecycle/throttle-window/group-by record limits and workflow-queue keys are `pub const`s in the consuming crate, not promoted to global config. |
| Outbound HTTP policy namespace | All secure-outbound transport knobs are prefixed `OUTBOUND_HTTP_*`; unsafe hosts are rejected unless whitelisted through `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` and safe-mode gating via `OUTBOUND_HTTP_SAFE_MODE_ENABLED`. |
| API rate-limiting namespace | All per-endpoint rate-limiting knobs are prefixed `API_RATE_LIMITING_*` or `APPLICATION_API_RATE_LIMITING_*`; actual limits are applied through the shared Redis-backed throttler. |
| Outcome-neutral retries | Webhook delivery loops retry purely on attempt count (`WEBHOOK_MAX_ATTEMPTS`), not HTTP response success/failure. |
| Subsystem overrides over globals | `should_bypass_query_max_records` gives the export subsystem a deliberate escape hatch from `QUERY_MAX_RECORDS`. |
| Concurrency control via Redis leases | Per-workspace export lock, heartbeat renewal, expiration, and token-bucket counters all run inside Redis Lua scripts without in-process locks. |
| Tooling dual-token routing | Parity tests pass NODE_TOKEN per-reference-server and RUST_TOKEN per-Nudge server so both implementations are compared with identical identities. |
| Frontend static asset sourcing | The frontend directory is resolved from `NUDGE_FRONTEND_DIST` (default `crates/front-app/dist`) in the server router fallback handler. |
| Public-feature gated rules | Access rules may carry `required_feature: Some("...")` which consumers evaluate through `ClientConfig::feature_enabled` rather than local env. |
| Standard Application Catalogue seeding | Static JSON seed under `rust/baseline/standard-application-content-2.61.0.json` is consumed by the Standard Application bootstrapper; table rows owned by workspace activation are deferred via `CATALOGUE_TABLES_OWNED_BY_WORKSPACE_ACTIVATION`. |
| File-upload-token lifetime as a global config knob | `FILE_TOKEN_EXPIRES_IN` governs temporary Files-field upload tokens through `file_token_expires_in_secs`. |
| Workflow queue namespace convention | Workflow job queues share the `nudge:workflow:run:v1` prefix; individual collections use the `:jobs/:due/:attempts/:leases/receipt:{id}` suffix scheme. |
| Event-stream publish route | Background runners emit records through `events.rs`'s `publish_record_batch(route)` rather than callers building envelopes inline. |
| Workflow trigger installation is unconditional | Process-wide dispatcher install is called from `main` unconditionally; it succeeds when a Tokio runtime handle is available, otherwise returns `false` gracefully. |
| Webhook delivery respects readable roles | Events reach only subscribers whose resolved permissions include the record's role mask; roles lacking a readable-role assignment see zero payloads while shared workloads still batch once. |
| GroupBy defaults are runner-scoped | Both group-count default (`DEFAULT_NUMBER_OF_GROUPS_LIMIT`) and per-group record default (`DEFAULT_RECORDS_PER_GROUP_LIMIT`) live in `query/runner/group_by.rs` instead of the REST/GraphQL entry layers. |
| Currency aggregates expose an `amountMicros` sub-field | Wire shapes become `<Op><Field><SubField>` such as `minCurrencyAmountMicros` through either a sub-field suffix parsed by the REST aggregate decoder or pre-built candidate aggregates in the GraphQL entry. |
| View-filter integration moved into runner | GraphQL `group_by_root` delegates view merging to `merge_group_by_view_filter`, replacing the old direct rejection of `viewId`. |
| Date display format as a field-level setting | The `displayFormat: "RELATIVE"` field settings carried on record fields control whether date/time cells in grid views show "Today"/"Yesterday"/"X days ago"/relative distance strings or absolute `Mon DD, YYYY[ HH:mm]` strings, rendered through the shared `format_date` / `format_date_time` helpers. |
| Development example env | `rust/.env.example` mirrors the required `Config` fields and typical per-subsystem names for local setup. |
| Metadata DTO types for page layouts | Page layout responses (`getPageLayouts` / `findAllRecordPageLayouts` / `findAllRecordFormPageLayouts`) are shaped as nested `pageLayout` → `pageLayoutTab` → `pageLayoutWidget` DTOs, validated against the reference enum set in `metadata/api.rs`; this extends the wire contract but does not add configuration. |
| Public metadata root-name constants live in `metadata/api/handlers.rs` | `PUBLIC_WORKSPACE_DATA_FIELD`, `SIGN_IN_FIELD`, `GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD` — newly exposed mutations join the existing public root list. |
| Public metadata routing ignores operation kind | The dispatcher no longer restricts public roots to `OperationKind::Query`; any registered public root field is served unauthenticated. |
| Wire capture scope expanded to `/graphql` | `capture-reference-wire.mjs` filters URLs containing `/metadata`, `/rest/`, or `/graphql`, ensuring parity captures include GraphQL requests alongside the legacy metadata paths. |

## Rules enforced by code (not inferred)

1. **`NODE_ENV` must be `development`, `production`, or `test`.** Enforced by `NodeEnv::parse` returning `Error::InvalidValue` for other values.
2. **Boolean env vars accepted by `parse_bool_or` take only `"true" | "1" | "false" | "0"`.** Other values return `Error::InvalidValue`.
3. **`PG_DATABASE_URL`, `REDIS_URL`, and `APP_SECRET` are mandatory.** Enforced by `require()` → `Error::MissingEnv`.
4. **Duration env vars must parse as `[digits][s|m|h|d]`.** Unitless integers map to seconds; unknown/compound units return `None`, which surfaces as `Error::InvalidValue` through `parse_duration_or`.
5. **Unsigned integer env vars passed through `positive_u64_or` must be strictly positive.** Zero becomes `Error::InvalidValue`.
6. **`/client-config` must return HTTP 2xx.** Any other status maps to `ClientError::Transport` on both native and WASM targets.
7. **Unknown fields in `/client-config` cannot break parsing.** Guaranteed by the flattened `extra` map; all fields are `#[serde(default)]`.
8. **`EMAIL_DRIVER` must be `SMTP` or `LOGGER`.** Other values (case-insensitively matched after normalization to upper-case) return `EmailConfigError::InvalidDriver`.
9. **When `EMAIL_DRIVER=SMTP`, `EMAIL_SMTP_HOST` is required together with a non-zero port.** Error returned is `EmailConfigError::MissingHostAndPort`.
10. **Smtp authentication requires both user and password simultaneously.** If exactly one is supplied, the pairing fails because it is built from `user.zip(pass)`.
11. **Each SSO provider's `from_env()` returns `Option<ProviderConfig>`**, so the SSO service can omit unsupported providers entirely when their environment variables are absent.
12. **A queued webhook is discarded after reaching `WEBHOOK_MAX_ATTEMPTS` (currently 4).** Enforced by `claimed.job.attempts >= WEBHOOK_MAX_ATTEMPTS` in `webhook/service.rs`.
13. **Parity selftest token routing targets the correct base URL per server.** Enforced by `selftest()`: a `node` request goes to `pc.NODE_BASE` with `Bearer node-selftest-token`, while a `rust` request goes to `pc.RUST_BASE` with `Bearer rust-selftest-token`.
14. **Redis queue operations are atomic Lua scripts.** ENQUEUE_SCRIPT, CLAIM_SCRIPT, RELEASE_SCRIPT, FINISH_SCRIPT, and DISCARD_SCRIPT perform transitions atomically inside Redis without in-process locking.
15. **Safe-mode outbound connections require either an explicit allow-listed host or `OUTBOUND_HTTP_SAFE_MODE_ENABLED=false`.** Enforced in `secure_http/policy.rs` safe-mode check using `env_flag("OUTBOUND_HTTP_SAFE_MODE_ENABLED", true)` plus the comma-separated `OUTBOUND_HTTP_ALLOWED_INTERNAL_HOSTS` list.
16. **`OUTBOUND_HTTP_RESPECT_ENV_PROXY` default is `true`.** Enforced by the default arg in `FromEnv::from_env(&ClientConfig)`.
17. **Only one export may run concurrently per workspace.** Enforced by `SET <export_active_key> <uuid> NX PX 30000` in `begin_record_export`.
18. **Record export pages use 1000-row chunks regardless of `QUERY_MAX_RECORDS`.** Enforced through `FindManyArgs { should_bypass_query_max_records: true }` and the `page_size` helper's branch on that flag.
19. **Active export files are retained only until download or cleanup.** `keep_file` is flipped to `true` only after the 100%-progress update is sent successfully; otherwise `Drop` deletes the resource via `delete_export_file`.
20. **Frontend static assets are resolved from `NUDGE_FRONTEND_DIST`** (falling back to `crates/front-app/dist`); path traversal via `..` components is rejected by `safe_frontend_path` before file access.
21. **Access rules carrying a `required_feature` demand that feature appears in `ClientConfig.public_feature_flags`.** Enforced by the `allows` method chaining `.is_none_or(|feature| config.feature_enabled(feature))`.
22. **Redirect count is capped at `MAX_REDIRECTS = 5` at the secure HTTP client layer.** Enforced in `SecureHttpClient::with_lookup` where `max_redirects.min(MAX_REDIRECTS)` is applied before constructing the reqwest redirect policy.
23. **All API rate-limit env vars (`API_RATE_LIMITING_SHORT_*`, `API_RATE_LIMITING_LONG_*`, `APPLICATION_API_RATE_LIMITING_*`) must be positive integers.** Enforced by `positive_u64_or` wrappers around each field in `Config::from_env`; zero raises `Error::InvalidValue`.
24. **An unauthenticated request (no API key and no application identity) bypasses the API rate limiter.** `build_api_speed_buckets` produces an empty bucket set when `spenders_from_auth` returns no spenders; `try_consume_api_speed_limit` returns `Admission::Admitted` immediately.
25. **File-upload token expiry is configurable via `FILE_TOKEN_EXPIRES_IN`**, parsed through `parse_duration_or` and exposed as `file_token_expires_in_secs` in `Config`; temporary Files-field rows inherit this lifetime.
26. **Standard Application Catalogue content is statically versioned under `rust/baseline/standard-application-content-2.61.0.json`** and consumed via deterministic universal IDs; nested reference markers use the `@@nudge:<table>:<uuid>@@` syntax.
27. **Workflow run queue keys are namespaced by `WORKFLOW_RUN_QUEUE_PREFIX = "nudge:workflow:run:v1"`, split into `:jobs`, `:due`, `:attempts`, `:leases`, and `:receipt:{job_id}` collections.**
28. **Workflow trigger dispatch is installed unconditionally in `main()`**; it returns `true` when successful and `false` when no Tokio runtime handle is present, rather than depending on an env switch.
29. **Event publication goes through `events.rs`'s `publish_record_batch(route)` rather than callers building envelopes inline.** This centralizes ACL-gated broadcasting for `created`/`upserted` and mutation-snapshot events emitted after runner persistence.
30. **Webhook delivery grants no records when a subscription resolves with a zero readable-role mask**; shared workloads still receive one batched delivery per subscription but contain zero record entries.
31. **Development environment examples live in `rust/.env.example`**, documenting all required `Config` fields (`PG_DATABASE_URL`, `REDIS_URL`, `APP_SECRET`, `ACCESS_TOKEN_EXPIRES_IN`, `REFRESH_TOKEN_EXPIRES_IN`, `LOGIN_TOKEN_EXPIRES_IN`, `WORKSPACE_AGNOSTIC_TOKEN_EXPIRES_IN`, `SESSION_ABSOLUTE_LIFETIME`, `SESSION_IDLE_TIMEOUT`, plus the API rate-limit namespace); the file is a development aid only — real deployments still configure every value via `std::env`.
32. **REST groupBy order parameters accept composite dimension ordering** through `parse_group_order_by`; invalid composite dimensions (missing required sub-field) surface `INVALID_ORDER_BY_QUERY_PARAM`.
33. **Currency aggregate wire shapes end with `<Field>AmountMicros`** such as `minCurrencyAmountMicros`, with the `AmountMicros` suffix stripped and stored as `sub_field_name = "amountMicros"` in `Aggregate`.
34. **GraphQL `groupBy` no longer rejects `viewId`;** instead, valid UUID `viewId` values cause the server to fetch and merge the view's nested filter graph into the request's `filter` via `merge_group_by_view_filter`, including handling of `DOES_NOT_CONTAIN`/`IS_NOT` operands, relation target fields, and `anyFieldFilterValue` text search.
35. **Public metadata root registration has been refactored from a hardcoded match to a `matches!` macro over `PUBLIC_WORKSPACE_DATA_FIELD`, `SIGN_IN_FIELD`, and `GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD`**, with each arm delegating to its own handler through `dispatch_public`.
36. **Public-metadata routing no longer requires `OperationKind::Query`** — the dispatcher checks `handlers::is_public_metadata_root_field` on the selected field regardless of operation kind, so mutations like `signIn` and `getAuthTokensFromLoginToken` serve unauthenticated responses via the same public path.
37. **Date/time cell display is relative only when the field's `settings.displayFormat` value equals the string `"RELATIVE"**. Enforced by `is_relative(settings)` in `date_format.rs`, which walks the JSON tree and compares with `== Some("RELATIVE")`; any other value (including `None`) produces absolute formatted dates.