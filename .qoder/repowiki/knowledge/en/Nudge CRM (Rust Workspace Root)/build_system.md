# Build System

Nudge is a Cargo workspace (resolver v2) orchestrating the Axum/Tokio server crate and four client crates (`core`, `front-core`, `front-ui`, `front-app`). The Leptos/WASM frontend in `front-app` is compiled by **Trunk**, not Cargo; the only Rust binary artifact is `nudge-server`. Deployment is containerized via a two-stage Dockerfile, browser animation parity is validated through DevTools-Protocol-driven Playwright, and CI runs through `.github/workflows/ci.yml` with Postgres 16 and Redis 7 services.

## Toolchain & Workspace

- Root manifest `rust/Cargo.toml` declares `[workspace] members = ["crates/core", "crates/server", "crates/front-ui", "crates/front-core", "crates/front-app"]`. A comment reserves future membership for `crates/ui` (Leptos/wasm32) and `crates/desktop` (Tauri), contingent on trunk / cargo-tauri toolchains being installed — they are NOT workspace members today.
- Shared metadata lives under `[workspace.package]`: edition `2021`, license `AGPL-3.0`, rust-version `1.94`; each member's `Cargo.toml` opts in via `rust-version.workspace = true`.
- `[workspace.dependencies]` centralizes all third-party versions so member manifests declare dependency names only. Notable pinned variants include `oxixml-c14n/dom = "=0.1.2"`, `quick-xml = 0.41`, `reqwest = 0.12` with `default-features = false` + `rustls-tls, json`, `sqlx = 0.9` with a narrow feature set (`runtime-tokio, tls-rustls, postgres, uuid, chrono, json, migrate, macros`), and `redis = 0.27` with `tokio-comp, connection-manager`.
- Release profile base sets size-priority options (`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`) and overrides them to `opt-level = 3` for both `nudge-server` and `nudge-core` via per-package profiles.
- Toolchain pinning goes through `dtolnay/rust-toolchain@stable` in CI; there is no repository-top-level `.rust-toolchain.toml`, so the channel resolves at checkout time rather than against a fixed minor release.
- All CI jobs set `defaults.run.working-directory: rust`, so repository-relative paths resolve against `rust/`.

## Binary target

The sole distributable is the `nudge-server` binary crate. Every invocation path — `cargo build -p nudge-server`, `cargo test -p nudge-server ...`, Docker entrypoint, and CI e2e startup script — assumes this name.

## Frontend build

`rust/tools/build-frontend.sh` is the canonical frontend pipeline:
```sh
cd "$(dirname "$0")/../crates/front-app"
trunk build --release
mkdir -p dist/fonts
cp assets/fonts/inter-{400,500,600}.woff2 dist/fonts
cp assets/nudge-mark.svg dist/nudge-mark.svg
```
Trunk outputs hashed JS/CSS under `crates/front-app/dist/`; fonts and the Nudge mark are copied next to them and the generated `dist/` tree is committed into the snapshot.

## Standard Application Catalogue seed

`crates/server/src/standard_application.rs` introduces a second bootstrapping surface under `main.rs`, consuming static JSON seeds in `rust/baseline/standard-application-content-2.61.0.json`. Definitions are declared in `crates/server/src/standard_application/definitions.rs`. The catalogue resolver computes deterministic row identifiers from universal IDs, handles nested reference markers wrapped in `@@nudge:<table>:<uuid>@@`, supports soft-deleted lookup for pageLayout/view trees, defers `role` linkage until workspace activation via `CATALOGUE_TABLES_OWNED_BY_WORKSPACE_ACTIVATION`, refuses partial catalogue content, and reports insert/existing/deferred counts through `StandardApplicationSeedOutcome`.

## Browser-side animation parity harness

`rust/tools/test-animation-browser.mjs` runs the built gallery (served by Trunk under `front-app`) under headless Chrome via the Chrome DevTools Protocol. It asserts:

- keyframe names from every `@keyframe` declared in the CSS bundle;
- runtime transition properties applied to portal rows during enter/exit transitions;
- `pointer-events` toggling around focus-trap activation;
- z-index layering between portals and the dialog backdrop;
- final body placement of portal nodes after exit animations settle;
- computed fade-out styles during component removal.

All assertions are driven through the gallery's DOM (including the live CommandMenu surface) and verified using `MutationObserver` over `data-starting-style` / `data-ending-style` attributes emitted by animated components. The expected motion inventory is frozen under `rust/parity/ui/animation-inventory-2.61.0.md` (40 blocks across 39 unique names and 804 motion declaration lines), which is embedded at compile time via `include_str!` inside the `front-app` gallery and printed back to guide reviewers. Browser evidence captured from an actual run is committed as JSON under `rust/parity/ui/overlay/browser-evidence.json`; `animation-browser-checklist-2.61.0.md` documents the manual checklist and states that a failed harness can be debugged by setting `OPEN_CHROME=1` to open a headed browser.

A `prefers_reduced_motion()` helper (wrapping a `MediaQueryList("(prefers-reduced-motion: reduce)") query via `window.matchMedia`) gates skeleton fade animations on user preference, and the `Skeleton` component emits a consistent surface contract: `.skeleton-*` classes plus `data-skeleton`, `data-animated`, `data-layout`, optional inline custom-property style vars, and an optional zero-width spacer character used for layout-preserving sizing — exercised by unit tests matching Twenty 2.61.0 contracts.

## Container image

`rust/infra/Dockerfile` multi-stage build:
1. **Builder** stage (`FROM rust:1-bookworm AS build`) copies only `Cargo.toml`, `Cargo.lock`, and `crates/`, then executes `cargo build --release -p nudge-server`.
2. **Runtime** stage (`debian:bookworm-slim`) installs `ca-certificates`, creates an unprivileged system user `nudge` (`--system --uid 10001 --user-group --home-dir /nonexistent --shell /usr/sbin/nologin`), owns `/var/lib/nudge-storage`, exposes port 3000, sets `NODE_PORT=3000` and `STORAGE_LOCAL_PATH=/var/lib/nudge-storage`, and sets `ENTRYPOINT ["nudge-server"]`.

Local/dev composition lives in `rust/infra/docker-compose.yml` (Postgres 16 on fixed port 5432 + Redis 7 on fixed port 6379); a production compose variant also exists at `rust/infra/docker-compose.prod.yml`.

## CI pipeline (`.github/workflows/ci.yml`)

Three jobs run on push to `main` and every pull request, all working out of `rust/`:

| Job | Purpose | Dependencies |
|-----|---------|-------------|
| `gate` | `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test -p nudge-server -p nudge-core -- --test-threads=1 --skip query::record_export::tests::fixture_ --skip ::db_tests::` | Redis 7 service on port 6379; env `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6379/15`, `TEST_REDIS_URL=redis://127.0.0.1:6379`, `NUDGE_REQUIRE_REDIS_TESTS="1"` |
| `db-tests` | Runs `workspace_migrations` then `standard_objects` suites against a real Postgres 16 service, plus `query::record_export::tests::fixture_` once explicitly re-enabled | depends on `gate`; env `NUDGE_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/nudge_ci`, `TEST_REDIS_URL=redis://127.0.0.1:6379` |
| `e2e` | Builds debug `nudge-server`, starts it twice with different token-reuse settings, polls `/healthz`, runs `./tools/auth-e2e.sh` | Postgres 16 + Redis 7; depends on `gate`; uses `PG_DATABASE_URL`, `REDIS_URL`, `APP_SECRET=ci-secret-change-me`, `SERVER_URL=http://localhost:3000`, `NODE_ENV=development`, `E2E_DATABASE_URL` |

Both the `db-tests` and `e2e` jobs install `pg_isready` health checks on their Postgres service containers. The e2e job ensures `psql` is present before starting the server (`command -v psql || sudo apt-get install -y postgresql-client`) and performs an explicit readiness probe (`curl -sf http://127.0.0.1:3000/healthz`, up to 30 retries polling every 2 seconds) before executing the auth-e2e subrun. It spawns two independent server processes: one normal and one with `REFRESH_TOKEN_REUSE_GRACE_PERIOD=0s`, expecting rotation-disabled reuse to yield HTTP 401 (captured via `EXPECT_ROTATED_REUSE=401`).

Additionally, the `db-tests` job includes required-test verification: it pipes `permissions::kernel::db_tests`, `auth::middleware::tests`, `query::runner::create::db_tests`, and `webhook::service::tests` output to `/tmp/nudge-db-suite.log` and fails if any of five specific test cases are absent, ensuring these critical suites actually execute and pass rather than silently skip.

## Workspace-local test runner

`rust/tools/test-workspace.sh` provisions a fresh per-run database inside the Compose-managed Postgres container:
- Connects to the Compose service named `infra-db-1` (overridable via `NUDGE_TEST_DATABASE_CONTAINER`).
- Derives the database URL from `tools/run-same-db-server.py`, scanning that file for patterns binding to the Postgres host; if none matches it aborts with `reference database url not found in tools/run-same-db-server.py`.
- Creates a database named `nudge_workspace_test_<pid>` under the shared server and drops it on exit via a `trap cleanup EXIT` handler.
- Executes `cargo test --workspace -- --test-threads=1` with `NUDGE_TEST_DATABASE_URL` pointing at the isolated database.

## Supporting scripts under `rust/tools/`

- `build-frontend.sh` — Trunk build plus font/markup copy.
- `test-animation-browser.mjs` — headless Chrome DevTools-Protocol harness driving the Trunk gallery against `animation-inventory-2.61.0.md` and writing `browser-evidence.json` under `rust/parity/ui/overlay/`.
- `auth-e2e.sh` plus `tools/e2e/*.inc.sh` — sourced fragments for auth, GraphQL, REST, SSO, two-factor, metadata API, and workspace lifecycle tests. Uses `E2E_DATABASE_URL` when set (CI) or shells into `docker exec <container> psql` against `infra-db-1`/`$E2E_DATABASE_NAME=default` (local flow).
- `record-parity.py` — end-to-end parity harness recording live Nudge output against a Twenty reference implementation and diffing via `parity-compare.py`.
- `ui-parity-harness.mjs`, `ui-parity-cdp.mjs`, `ui-parity-scenarios.mjs`, `ui-parity-titles.mjs` — Playwright-driven UI DOM parity capture.
- `metadata-parity.sh`, `access-group-parity.py`, `permissions-parity.py`, `parity-bench.py`, `parity-rest-errors.py` — specialized parity/benchmarking runners.
- SQL helpers: `extract-core-baseline.sh`, `verify-core-schema.sh`, `proving-attnum-parity.sh`, `check-icon-catalog.sh`.
- Code/data generators: `generate-jwt-test-vectors.mjs`, `generate-totp-test-vectors.mjs`, `generate-standard-objects.py`, `generate-nudge-icons.py`, plus icon/token generators in `crates/front-ui/tools/` (`gen_animations.py`, `gen_custom_icons.py`, `gen_icons.py`, `gen_tokens.py`).
- Email support: `smtp-sink.py`, `email-flow-e2e.py`, `email-template-parity.cjs`.
- Seed/reference: `seed-reference.py`, `dump-normalize.py`, `relation-shape-probe.py`, `capture-standard-application-content.py`, `verify-standard-application-source-parity.py`.
- `capture-reference-wire.mjs` — CDP wire capture harness covering `/metadata`, `/rest/`, and `/graphql` request endpoints; parity test artifacts record a complete sign-in sequence (`PublicWorkspaceData` → `signIn` → `getAuthTokensFromLoginToken` → `currentUser` + metadata queries) followed by `POST /graphql FindManyPeople`, diverging from upstream's `GET /people`.

## Versioned baselines

Database schemas are pinned to Twenty 2.61.0 via snapshots in `rust/baseline/` (`core-2.61.0.sql`, `public-2.61.0.sql`, `workspace-schema-2.61.0.sql`, `standard-application-content-2.61.0.json`), consumed by `extract-core-baseline.sh` and `verify-core-schema.sh` to keep Nudge's schema aligned with the reference branch. UI animation contracts are similarly pinned: `rust/parity/ui/animation-inventory-2.61.0.md` records the definitive list of `@keyframe` names and declarations (40 blocks, 39 unique names, 804 motion declaration lines), while `rust/parity/ui/head-*.json`/`reference-*.json` pair snapshots document differences between the Nudge and Twenty HEAD renders. The signin visual parity diff (`head-signin-diff.json`, tolerance 0) notes remaining favicon/apple-touch-icon href differences between Twenty (`/images/icons/...`) and Nudge (`/icons/nudge-mark-*.png`) alongside the title difference (`Twenty` vs `Nudge`).

## E2E account-token verification flow

The `rust/tools/e2e/account-tokens.inc.sh` harness no longer mutates `core.user.isEmailVerified` directly. Instead it:
1. Generates a random 32-byte hex token, computes its SHA-256 hash via `shasum -a 256`, and inserts that hash as an `appToken` row (`type = 'EMAIL_VERIFICATION_TOKEN'`, `expiresAt = now() + interval '1 day'`, context containing the test email) under the existing user.
2. Calls `POST /auth/verify-email` with the plaintext token; asserts HTTP 200 with the confirmed email in the response body.
3. Extracts the returned `loginToken.login.token`, calls `POST /auth/tokens` with that login token plus the owning workspace id, and asserts an access token is issued.
4. Asserts `core."user"."isEmailVerified"` is `t` and that the `appToken` row count for type `EMAIL_VERIFICATION_TOKEN` has dropped to zero.
5. Replays the original verification call to assert HTTP 400 with error code `EMAIL_ALREADY_VERIFIED`; replaying with a non-matching plaintext token likewise yields `EMAIL_ALREADY_VERIFIED` since the underlying hash was already consumed.

This flow verifies the full round-trip: hashing at seed time → single-use token consumption → login-token issuance → idempotent rejection on replay.

## Conventions observed

- All shared dependency versions live in `[workspace.dependencies]`; individual crates reference them by name alone.
- Formatting and linting are enforced by CI via `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` — failures reject PRs.
- Releases use `Cargo.lock` for transitive stability.
- The binary name `nudge-server` is the single contract between Cargo, Dockerfile ENTRYPOINT, and CI shell invocations.
- Test databases are addressed through environment variables: `NUDGE_TEST_DATABASE_URL` for integration suites, `PG_DATABASE_URL`/`E2E_DATABASE_URL` for e2e server processes; Redis connections read `TEST_METADATA_REDIS_URL` (metadata queue tests, slot 15), `TEST_REDIS_URL` (unit/integration gate), and `REDIS_URL` (e2e server process).
- Redis-dependent tests are gated at runtime behind `NUDGE_REQUIRE_REDIS_TESTS=1` in addition to any test attributes.
- The frontend is built independently of Cargo via Trunk; `front-app` is a workspace member but has no compile-time integration beyond that membership, and its artifact layout is `crates/front-app/dist/`.
- Production containers run as an unprivileged dedicated `nudge` system account (uid 10001) rather than root.
- E2E readiness is mandatory: every server start in the CI `e2e` job must pass the `/healthz` curl loop before executing the auth scenario suite, and two parallel configurations (with and without `REFRESH_TOKEN_REUSE_GRACE_PERIOD=0s`) validate both success and refusal cases.
- All CI steps set `working-directory: rust` in `defaults.run`, making `rust/` the effective repository root for every command.
- Browser animation state is validated through `test-animation-browser.mjs`, which exercises the Trunk-built gallery under headless Chrome via the DevTools Protocol, asserts DOM-level portal/keyframe/state transitions, and writes `browser-evidence.json` alongside frozen inventory `animation-inventory-2.61.0.md` — mismatches in either source should propagate a failing check.
- Animated components expose state through standardized HTML attributes (`data-state`, `data-starting-style`, `data-ending-style`, `inert`, `data-skeleton`, `data-animated`, `data-empty-state`) so both automated observers and visual parity flows can distinguish entrance, exit, reduced-motion, and empty/loading phases.
- Account-token e2e tests seed an `EMAIL_VERIFICATION_TOKEN` row whose value is the SHA-256 digest of the plaintext token sent via the verify-email endpoint, asserting token consumption, `isEmailVerified` flipping to `true`, token-row deletion, login-token exchange, and 400 `EMAIL_ALREADY_VERIFIED` on replay.
- Public metadata authentication mutations `signIn(email,password)` returning workspace login tokens and `getAuthTokensFromLoginToken(loginToken,origin)` deriving the workspace from the JWT payload and validating origin against workspace subdomain/customDomain are exposed via the same public dispatch as `getPublicWorkspaceDataByDomain`.
- Wire parity captures include requests to `/graphql` (added `FindManyPeople` POSTs) alongside `/metadata` and `/rest/`; the signin artifact records the full signed-in mutation chain rather than relying on upstream `GET /people`.
- Per-endpoint API rate limiting is wired as Axum `.layer(...)` blocks over `/graphql` and `/rest`, deriving spenders from `AuthContext` (apiKey spenders scoped per workspace, application spenders cross-workspace via `universal_identifier`) and consuming token buckets through the shared `throttler` Redis script; quota exhaustion is surfaced as structured `ExhaustedScope` errors.
- Files-field persistence is synchronized as a pre/post-step around mutations: `sync_file_fields_on_create` / `sync_file_fields_on_update` claim attached file rows and return enriched values, `release_file_fields_on_destroy` soft-deletes persisted associations, temporary rows expire at `expiresAt` and may be claimed exactly once per field, and workspace/application ownership is validated before attachment.
- REST `groupBy` accepts the legacy payload shape plus three record-prefetch/query params — `order_by_for_records` (parsed via `parse_group_order_by`), `offset_for_records`, and `records_per_group`, which defaults to `DEFAULT_RECORDS_PER_GROUP_LIMIT` exported from `runner` — and currency aggregates accept an `amountMicros` sub-field suffix so wire shape becomes `<Op><Field><SubField>` (e.g. `minCurrencyAmountMicros`); invalid group-by and order definitions surface as `RestError::invalid_group_by` / `invalid_order_by_query_param`.
- GraphQL `groupBy` removed the old `viewId` rejection and instead calls `merge_group_by_view_filter` (with a 10-record default limit) before execution, supporting both the direct payload form `{name: true}` and the nested relation-join-column form `{name: {firstName: true}}`.
- Integration-test constants are centralized through the shared `integration-test-secret` value (replacing former literal `repository-db-test-secret` in `sql.rs` and per-module `app_secret` fixtures in `find_many.rs` / `test_support.rs`), keeping test-only config aligned across query engine and runner test suites.