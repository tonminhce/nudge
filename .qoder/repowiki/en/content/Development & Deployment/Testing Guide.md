# Testing Guide

<cite>
**Referenced Files in This Document**
- [ci.yml](file://.github/workflows/ci.yml)
- [README.md](file://README.md)
- [test-workspace.sh](file://rust/tools/test-workspace.sh)
- [auth-e2e.sh](file://rust/tools/auth-e2e.sh)
- [ui-parity-harness.mjs](file://rust/tools/ui-parity-harness.mjs)
- [ui-parity-scenarios.mjs](file://rust/tools/ui-parity-scenarios.mjs)
- [metadata-parity.sh](file://rust/tools/metadata-parity.sh)
- [UI_PARITY.md](file://rust/UI_PARITY.md)
- [TEST_RESULTS.md](file://rust/TEST_RESULTS.md)
- [main.rs](file://rust/crates/server/src/main.rs)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Testing Strategy Overview](#testing-strategy-overview)
3. [CI Pipeline and Gate Jobs](#ci-pipeline-and-gate-jobs)
4. [Local Testing Workflow](#local-testing-workflow)
5. [Unit and Integration Tests](#unit-and-integration-tests)
6. [Database-Gated and Migration Tests](#database-gated-and-migration-tests)
7. [Authentication End-to-End Tests](#authentication-end-to-end-tests)
8. [UI Parity Testing Framework](#ui-parity-testing-framework)
9. [Reference Artifacts and Schema Baselines](#reference-artifacts-and-schema-baselines)
10. [Writing New Tests](#writing-new-tests)
11. [Debugging Failing Tests](#debugging-failing-tests)
12. [Conclusion](#conclusion)

## Introduction
Nudge uses a multi-level testing strategy that ranges from pure Rust unit tests behind the `cargo test` gate to integration suites backed by real Postgres, an authenticated end-to-end suite using both PostgreSQL and Redis, and a browser-based UI parity framework comparing the current implementation against the upstream Twenty CRM v2.61.0 reference.

The repository organizes test data around the Rust workspace under `rust`, CI configuration under `.github/workflows`, test execution tools under `rust/tools`, and UI parity artifacts under `rust/parity`. The top-level documentation records current CI outcomes in `rust/TEST_RESULTS.md` and defines expectations for visual equivalence in `rust/UI_PARITY.md`.

**Section sources**
- [README.md:1-207](file://README.md#L1-L207)
- [TEST_RESULTS.md:1-236](file://rust/TEST_RESULTS.md#L1-L236)
- [UI_PARITY.md:1-161](file://rust/UI_PARITY.md#L1-L161)

## Testing Strategy Overview
The project applies five complementary layers:

| Layer | Purpose | Scope | Infrastructure |
|---|---|---|---|
| Formatting and lint checks | Prevent style drift and catch warnings before testing runs | Whole Rust workspace | CPU only |
| Unit tests | Verify deterministic logic without external services | Core crates and server modules | CPU only |
| Database-gated tests | Validate schema generation, migration backfills, object models, and metadata queries | Real PostgreSQL | PostgreSQL only |
| Authentication E2E suite | Exercise sign-up, login, sessions, refresh tokens, API keys, CSRF protection, and related endpoints | Real PostgreSQL and Redis | PostgreSQL and Redis |
| UI parity tests | Compare rendered interfaces against the pinned upstream Twenty build | Chromium-driven browsers | Reference URL + local Nudge instance |

```mermaid
graph TB
    Code["Developer changes"] --> Gate["Formatting and clippy gate"]
    Gate --> Unit["Rust unit tests"]
    Unit --> DBTests["Database-gated tests"]
    Unit --> E2E["Auth end-to-end tests"]
    E2E --> AuthSuite["Authentication scenarios"]
    AuthSuite --> Postgres["PostgreSQL"]
    AuthSuite --> Redis["Redis"]
    UI["UI or metadata changes"] --> Parity["UI parity comparisons"]
    Parity --> Reference["Upstream Twenty 2.61.0"]
    Parity --> NudgeBrowser["Nudge UI capture"]
```

This diagram is conceptual and summarizes test levels rather than representing one single function call chain.

**Section sources**
- [ci.yml:1-122](file://.github/workflows/ci.yml#L1-L122)
- [README.md:1-207](file://README.md#L1-L207)

## CI Pipeline and Gate Jobs
The CI pipeline is defined in `.github/workflows/ci.yml`. It exposes three independent jobs that run in stages:

### Gate job: formatting, code quality, and basic unit tests
The gate job runs on every push to `main` and every pull request. It installs the stable Rust toolchain with `rustfmt` and `clippy`, caches dependencies with `Swatinem/rust-cache`, then executes:

1. `cargo fmt --check` to reject unformatted code.
2. `cargo clippy --workspace --all-targets -- -D warnings` to treat warnings as failures.
3. `cargo test -p nudge-server -p nudge-core` to run non-database unit tests.

This job has no Postgres or Redis service because it does not start the full server or connect to stateful infrastructure.

### Database-gated integration suite
After the gate succeeds, the `db-tests` job spins up a fresh PostgreSQL 16 container named through the GitHub Actions service registry. The database credentials are set to `postgres/postgres/nudge_ci`, and the job exports `NUDGE_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/nudge_ci`.

It runs two database-heavy module groups:

- `workspace_migrations`: verifies migration behavior across workspace schemas.
- `standard_objects`: validates standard object seeding and related consistency checks.

The job waits for the Postgres health probe to succeed before running tests.

### Authenticated end-to-end suite
After the gate succeeds, the `e2e` job starts both Postgres 16 and Redis 7 containers. It builds the debug server binary and then launches the Nudge process with:

- `PG_DATABASE_URL` connected to the CI Postgres container.
- `REDIS_URL` connected to the CI Redis container.
- `APP_SECRET` set to a temporary CI value.
- `SERVER_URL=http://localhost:3000`.
- `NODE_ENV=development`.

The script polls `/healthz` before invoking `rust/tools/auth-e2e.sh`. After the first run, it restarts the server with `REFRESH_TOKEN_REUSE_GRACE_PERIOD=0s` and re-runs the suite by exporting `EXPECT_ROTATED_REUSE=401`. This exercises normal refresh-token rotation as well as token reuse policies after signing out or when configured to reject reuse.

```mermaid
sequenceDiagram
    participant GitHub as "GitHub Actions"
    participant Gate as "Gate Job"
    participant DB as "DB Test Job"
    participant E2E as "E2E Job"
    participant Server as "Nudge Server"
    participant PG as "PostgreSQL"
    participant RDS as "Redis"

    GitHub->>Gate: Push or pull request
    Gate->>Gate: cargo fmt --check
    Gate->>Gate: cargo clippy
    Gate->>Gate: cargo test (nudge-server, nudge-core)
    Gate-->>GitHub: Pass or fail

    GitHub->>DB: Needs gate pass
    DB->>PG: Start postgres:16 service
    DB->>DB: cargo test workspace_migrations
    DB->>DB: cargo test standard_objects

    GitHub->>E2E: Needs gate pass
    E2E->>PG: Start postgres:16 service
    E2E->>RDS: Start redis:7 service
    E2E->>Server: Build and start nudge-server
    E2E->>Server: Poll /healthz
    E2E->>Server: auth-e2e.sh (first run)
    E2E->>Server: Restart with REFRESH_TOKEN_REUSE_GRACE_PERIOD=0s
    E2E->>Server: auth-e2e.sh (reuse rejection run)
```

**Diagram sources**
- [ci.yml:1-122](file://.github/workflows/ci.yml#L1-L122)
- [auth-e2e.sh:1-327](file://rust/tools/auth-e2e.sh#L1-L327)

**Section sources**
- [ci.yml:1-122](file://.github/workflows/ci.yml#L1-L122)

## Local Testing Workflow
Use the local development model documented in the repository's quick-start guidance: start PostgreSQL and Redis through Docker Compose, export required environment variables, and launch the server. The quick-start defaults show Postgres listening at `127.0.0.1:5432/default`, Redis at `redis://127.0.0.1:6379`, and the server exposed at port 3000.

For isolated workspace tests, use `rust/tools/test-workspace.sh`.

### Isolated workspace database creation
`test-workspace.sh`:

- Changes directory to `rust/tools/..`, which is the `rust` workspace root.
- Reads the target Docker container name from `NUDGE_TEST_DATABASE_CONTAINER`, defaulting to `infra-db-1`.
- Constructs a unique database name using the process ID, for example `nudge_workspace_test_12345`.
- Derives the source database URL by searching `tools/run-same-db-server.py` for common Postgres connection strings and replacing the database path.
- Creates the derived URL for a database-specific connection.
- Registers a cleanup trap that drops the test database on exit.
- Creates the database through the existing Docker container.
- Runs the full workspace test suite with isolation enforced by `--test-threads=1`.
- Expects the database URL through `NUDGE_TEST_DATABASE_URL`.

```mermaid
flowchart TD
    Start(["Start test-workspace.sh"]) --> ParseConfig["Read container name<br/>and compute unique database name"]
    ParseConfig --> ExtractURL["Extract reference Postgres URL<br/>from tools/run-same-db-server.py"]
    ExtractURL --> ConstructURL["Build new connection for isolated database"]
    ConstructURL --> CreateTrap["Register cleanup trap"]
    CreateTrap --> CreateDB["createdb on Docker container"]
    CreateDB --> RunTests["Run cargo test with test threads=1"]
    RunTests --> Cleanup{"Cleanup trap fires"}
    Cleanup --> DropDB["Drop isolated database"]
    DropDB --> Exit(["Exit"])
```

**Diagram sources**
- [test-workspace.sh:1-39](file://rust/tools/test-workspace.sh#L1-L39)

**Section sources**
- [README.md:1-207](file://README.md#L1-L207)
- [test-workspace.sh:1-39](file://rust/tools/test-workspace.sh#L1-L39)

## Unit and Integration Tests
At the workspace level, `cargo test` exercises pure unit tests for core libraries and parts of the server without requiring Postgres or Redis. The CI gate runs these tests under `nudge-server` and `nudge-core`.

Additional recorded runs in `TEST_RESULTS.md` show that many feature slices also execute narrower groupings such as:

- Front-end library tests under front crates.
- Wasm validation checks with `cargo check --target wasm32-unknown-unknown`.
- Icon catalog contract tests.
- Command menu, webhook, and email queue tests.
- Metadata API test groups.

When adding new unit tests:

- Put logic tests alongside the code they verify, inside the appropriate crate directory.
- Use `#[tokio::test]` where asynchronous operations are involved.
- Avoid shared mutable state between unit tests; prefer fresh fixtures per test.
- Do not depend on a running database unless the test belongs to the database-gated layer.

**Section sources**
- [ci.yml:1-40](file://.github/workflows/ci.yml#L1-L40)
- [TEST_RESULTS.md:1-200](file://rust/TEST_RESULTS.md#L1-L200)

## Database-Gated and Migration Tests
Database-dependent behavior lives behind dedicated module names so CI can execute them independently of pure unit tests. The two primary module entry points are registered in the server crate manifest file:

```mermaid
classDiagram
    class ServerMain {
        "+ workspace module definitions"
        "+ standard objects module definitions"
    }
    class WorkspaceMigrations {
        "+ Migration bootstrap"
        "+ Workspace schema evolution"
        "+ Backfill routines"
    }
    class StandardObjects {
        "+ Standard object seeding"
        "+ Index view sweep"
        "+ Consistency verification"
    }
    ServerMain --> WorkspaceMigrations : "declares module"
    ServerMain --> StandardObjects : "declares module"
```

**Diagram sources**
- [main.rs:11-15](file://rust/crates/server/src/main.rs#L11-L15)

The database gate exercises:

1. `workspace_migrations`: migration generation and application logic is validated against a fresh Postgres instance.
2. `standard_objects`: verifies that generated or seeded standard objects remain consistent with upstream expectations and that migration helpers correctly repair missing index views.

The server also contains additional database-backed test groups such as command menu tests, file storage tests, webhook dispatch tests, email delivery queue tests, metadata API tests, and query runner tests. These are useful references for naming conventions and fixture construction patterns.

**Section sources**
- [ci.yml:41-77](file://.github/workflows/ci.yml#L41-L77)
- [main.rs:11-15](file://rust/crates/server/src/main.rs#L11-L15)
- [TEST_RESULTS.md:1-236](file://rust/TEST_RESULTS.md#L1-L236)

## Authentication End-to-End Tests
The authentication E2E script drives a complete user lifecycle over the HTTP and session surfaces. Its purpose is less to assert business logic in a Rust `assert!` and more to verify that the running server responds with correct HTTP status codes, error codes, response shapes, persisted metadata, and session-related security properties.

### Test flows covered by the script
| Area | Verified behavior |
|---|---|
| Sign-up | Creates a user, workspace, admin role target, and workspace member row |
| User existence check | Treats valid and invalid emails consistently |
| Duplicate sign-up | Rejects duplicate accounts |
| Access token authentication | Returns user information with bearer tokens and rejects missing/tampered tokens |
| Login tokens | Issues a short-lived login token and enforces single-use behavior |
| Refresh token flow | Exchanges login tokens, reissues refresh tokens, and verifies rotation behavior |
| Session cookies | Sets and reads the `twenty-session` cookie with explicit opt-in |
| CSRF protection | Blocks foreign-origin requests and fails closed on missing origin headers |
| API keys | Creates keys, mints short-lived tokens, and enforces expiration and authorization requirements |

### Running the authentication suite locally
There are two practical local patterns:

#### CI-style pattern
Start the server directly on the same host with the required environment variables:

```sh
cd rust
PG_DATABASE_URL=postgres://postgres:postgres@127.0.0.1/default \
REDIS_URL=redis://127.0.0.1:6379 \
APP_SECRET=your-local-secret \
SERVER_URL=http://localhost:3000 \
NODE_ENV=development \
./target/debug/nudge-server &

bash tools/auth-e2e.sh
```

#### Docker-compose pattern
If you started services with `docker compose -f rust/infra/docker-compose.yml`, use the script’s helper functions that default to the `infra-db-1` container and the `default` database. You may override:

- `E2E_DATABASE_URL` to connect directly through a PGPASSWORD-enabled Postgres URI.
- `E2E_DATABASE_NAME` when connecting through the Docker container.
- `EMAIL`, `PASSWORD`, `SUBDOMAIN`, and `BASE` to adapt account details and the server endpoint.

### Interpreting results
The script increments a counter for each assertion, prints either `PASS` or `FAIL` lines, reports final totals, and exits non-zero if any failure was recorded. A failed line identifies the label, expected result, and actual result where available.

```mermaid
flowchart TD
    Start(["Start auth-e2e.sh"]) --> Health["Check /healthz"]
    Health --> Signup["Create user and workspace"]
    Signup --> AuthFlows["Access token, login token, refresh token"]
    AuthFlows --> CookieFlow["Session cookie sign-up and access"]
    CookieFlow --> CSRF["CSRF origin validation"]
    CSRF --> APIKeys["Short-lived API key flow"]
    APIKeys --> Summary["Print totals and exit"]
    Summary --> Failed{"Failures > 0?"}
    Failed -->|Yes| NonZero["Exit code indicates failure"]
    Failed -->|No| Zero["Exit code zero"]
```

**Diagram sources**
- [auth-e2e.sh:1-327](file://rust/tools/auth-e2e.sh#L1-L327)

**Section sources**
- [ci.yml:79-L122](file://.github/workflows/ci.yml#L79-L122)
- [auth-e2e.sh:1-327](file://rust/tools/auth-e2e.sh#L1-L327)

## UI Parity Testing Framework
The UI parity system compares the current Nudge interface with the upstream Twenty CRM v2.61.0 by capturing structured DOM, style, animation, viewport, screenshot, and text metrics from both applications and diffing them.

### Architecture
| File | Responsibility |
|---|---|
| `ui-parity-scenarios.mjs` | Declares surface scenarios, selectors for both reference and Nudge, optional preconditions, ignored attributes, and branding-sensitive match rules |
| `ui-parity-harness.mjs` | Injects a browser extractor, captures structured surface data, diffs metrics with tolerance and ignore rules, and saves JSON/screenshot evidence |
| `ui-parity-cdp.mjs` | Provides Chromium DevTools Protocol session management |
| `parity/ui/*.json` | Stored reference snapshots, captured outputs, and difference reports |

### Capture structure
The harness extracts:

- Viewport size, device pixel ratio, document title, URL, scroll dimensions, body background, and body font family.
- One measurement per declared selector: tag name, presence count, visible text, attributes, rectangle, computed styles, children, optional SVG markup and geometry, and CSS animations.
- Optional PNG screenshots.

### Scenario processing
Each scenario declares:

- `route`: the shared page path compared between reference and Nudge.
- `prepare`: an optional async function used for interaction steps such as filling an email address and waiting for a password field.
- `ignoreSelectors`: attribute paths and subtree paths excluded from comparison.
- `textSelectors`: textual content allowed to differ due to localized brand words.
- `reference`: selector map for the upstream Twenty UI.
- `nudge`: selector map for the Nudge UI.
- `visualOnly`: skips content-sensitive fields when only layout and styling should match.

```mermaid
sequenceDiagram
    participant Harness as "Scenario Runner"
    participant CDP as "Chromium Session"
    participant Ref as "Twenty Reference"
    participant Nudge as "Nudge UI"
    participant Diff as "Difference Reporter"

    Harness->>CDP: Open reference session
    Harness->>Ref: Navigate to route
    Harness->>CDP: Wait for form
    Harness->>Nudge: Open separate session
    Harness->>Nudge: Navigate to route
    Nudge-->>CDP: Set local server URL storage
    Harness->>CDP: Execute browser extractor
    CDP-->>Harness: Surface metrics and screenshot
    Harness->>Diff: Compute differences with ignore and tolerance
    Diff-->>Harness: Match report and delta list
    Harness->>Harness: Save captures and diffs
```

**Diagram sources**
- [ui-parity-scenarios.mjs:1-L200](file://rust/tools/ui-parity-scenarios.mjs#L1-L200)
- [ui-parity-scenarios.mjs:200-L255](file://rust/tools/ui-parity-scenarios.mjs#L200-L255)
- [ui-parity-harness.mjs:1-L216](file://rust/tools/ui-parity-harness.mjs#L1-L216)

### Running UI parity tests
To run parity tests locally:

1. Start the upstream Twenty v2.61.0 reference at `http://127.0.0.1:3001`.
2. Start the Nudge web UI on a reachable port. The default parity port is `3023`, controlled by `NUDGE_PARITY_PORT`.
3. Install Node.js dependencies and run the scenario runner.

Common options include:

- `--scenario`: run a single scenario instead of all scenarios.
- `--outline`: print DOM tree outlines for debugging selectors.
- `--directory`: write captures and diffs into a parity directory.
- `--port`: select free CDP ports relative to the base port.

Because some scenarios submit an email and wait for a password field or a toast message, the browser driver includes waits and settle intervals. Failures often come from stale selectors, different class names caused by hashed CSS, unexpected timing, or legitimate branding substitutions that need explicit ignore rules.

**Section sources**
- [ui-parity-scenarios.mjs:1-L255](file://rust/tools/ui-parity-scenarios.mjs#L1-L255)
- [ui-parity-harness.mjs:1-L216](file://rust/tools/ui-parity-harness.mjs#L1-L216)
- [UI_PARITY.md:1-L161](file://rust/UI_PARITY.md#L1-L161)

## Reference Artifacts and Schema Baselines
Nudge treats upstream schema behavior as an immutable baseline for verified waves. The repository includes baseline SQL files from Twenty v2.61.0 and scripts that compare generated schema output against those baselines. The relevant artifacts listed in the project structure are:

| Artifact | Purpose |
|---|---|
| `rust/baseline/core-2.61.0.sql` | Upstream core schema snapshot |
| `rust/baseline/public-2.61.0.sql` | Upstream public schema snapshot |
| `rust/baseline/workspace-schema-2.61.0.sql` | Upstream workspace schema snapshot |

In addition, `rust/tools/metadata-parity.sh` compares the currently running Nudge instance against a reference container by reading `objectMetadata`, `fieldMetadata`, `fieldMetadataOption`, `indexMetadata`, and `searchFieldMetadata` rows for a standard application workspace and reporting whether counts and sorted content match.

**Section sources**
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [metadata-parity.sh:1-L55](file://rust/tools/metadata-parity.sh#L1-L55)

## Writing New Tests
Follow these principles based on the existing test organization:

### Choose the right layer
| Test type | Recommended location or mechanism | External dependency |
|---|---|---|
| Pure logic | Inline `#[cfg(test)]` or dedicated test module in the same crate | None |
| Metadata or database shape | Module under the server crate with a clear name matching a `cargo test <module>` invocation | Postgres only |
| Queue, worker, or cache semantics | Server crate with Redis configuration | Postgres and/or Redis |
| Full HTTP/session/API flow | Shell or Node script under `rust/tools` | Postgres and Redis as needed |
| Visual or DOM parity | Scenario under `rust/tools/ui-parity-scenarios.mjs` with artifacts under `rust/parity/ui` | Browser + upstream + local server |

### Naming conventions
- Use module names that can be passed to `cargo test`, for example `workspace_migrations`, `standard_objects`, `webhook`, `email`.
- Name database-backed test targets clearly, for example `the_index_view_sweep` and `metadata::api`.
- Use scenario identifiers under `ui-parity-scenarios.mjs` that describe the product surface, for example `welcome`, `signin`, `toast`, `command-menu`.

### Fixtures and state
- Prefer isolated databases created per test run when possible, as shown by `test-workspace.sh`.
- For E2E scripts, use timestamped suffixes for emails, workspace subdomains, and cookies to avoid collisions.
- For UI parity, keep selectors specific but resilient to hash-based CSS classes; rely on structural attributes or semantic markers when possible.
- Do not reuse live screenshot evidence from unrelated commits. `UI_PARITY.md` explicitly documents that password/sign-in/toast ledgers and other evidence must not be reused casually.

### Error handling and clarity
- Make assertions fast and informative. For shell-based tests, follow the pattern of labeling checks, printing `PASS`/`FAIL`, and surfacing totals.
- For parity tests, use explicit `ignoreSelectors`, tolerate numeric drift where layout differs slightly, and keep `visualOnly` confined to cases that intentionally exclude text/content comparisons.

**Section sources**
- [test-workspace.sh:1-L39](file://rust/tools/test-workspace.sh#L1-L39)
- [auth-e2e.sh:1-L327](file://rust/tools/auth-e2e.sh#L1-L327)
- [UI_PARITY.md:1-L161](file://rust/UI_PARITY.md#L1-L161)
- [ui-parity-scenarios.mjs:1-L200](file://rust/tools/ui-parity-scenarios.mjs#L1-L200)

## Debugging Failing Tests
### Local vs CI differences
| Problem | Likely cause | Suggested step |
|---|---|---|
| `cargo test` passes locally but CI fails | Missing environment variable, stale Cargo cache, or non-deterministic ordering | Reproduce with the same working directory and environment variables used by the failing job |
| Database tests fail locally | Different database URL, permissions, or leftover workspaces | Use `test-workspace.sh`, or set `NUDGE_TEST_DATABASE_URL` explicitly |
| Auth E2E fails on `/healthz` | Server did not start or port is occupied | Inspect server logs and ensure `PG_DATABASE_URL`, `REDIS_URL`, and `APP_SECRET` point to local services |
| Refresh-token reuse test fails | Grace period or rotate policy expectation mismatch | Compare `EXPECT_ROTATED_REUSE` with the `REFRESH_TOKEN_REUSE_GRACE_PERIOD` setting |
| UI parity says thousands of differences | Selectors are unstable, text/branding not ignored, wrong URLs | Use `--outline`, verify both browser URLs, and add targeted ignores |
| Metadata parity cannot find workspaces | Reference container is stopped or standard application identifier is unavailable | Ensure the reference container is running and contains a workspace linked to the standard application |

### Step-by-step troubleshooting

#### Database tests
1. Start your local Postgres using Docker Compose.
2. Export `NUDGE_TEST_DATABASE_URL`.
3. Run the narrowest possible group: `cargo test -p nudge-server <module_name> -- --nocapture --test-threads=1`.
4. If needed, create a throwaway database manually and inspect migrations in `rust/crates/server/migrations`.
5. Check `TEST_RESULTS.md` for examples of similar migration-backfill failures and how they were diagnosed.

#### Auth E2E tests
1. Confirm Postgres and Redis are healthy.
2. Run the server in the foreground and confirm `/healthz` returns successfully.
3. Run `bash rust/tools/auth-e2e.sh BASE=http://127.0.0.1:3000`.
4. Inspect the last printed check label and HTTP response.
5. Repeat with `EXCPECT_ROTATED_REUSE=401` and `REFRESH_TOKEN_REUSE_GRACE_PERIOD=0s` to isolate token rotation failures.

#### UI parity tests
1. Confirm both URLs resolve: reference at `http://127.0.0.1:3001` and Nudge at the parity port.
2. Run with `--outline` to dump the DOM tree and identify stale selectors.
3. Narrow to one scenario with `--scenario welcome`, for example.
4. Add the differing property path to `ignoreSelectors`, such as a hashed class or branding-related text field.
5. Save and review `parity/ui/*-diff.json` and associated PNGs.

**Section sources**
- [test-workspace.sh:1-L39](file://rust/tools/test-workspace.sh#L1-L39)
- [ci.yml:1-L122](file://.github/workflows/ci.yml#L1-L122)
- [auth-e2e.sh:1-L327](file://rust/tools/auth-e2e.sh#L1-L327)
- [ui-parity-scenarios.mjs:200-L255](file://rust/tools/ui-parity-scenarios.mjs#L200-L255)
- [UI_PARITY.md:1-L161](file://rust/UI_PARITY.md#L1-L161)
- [TEST_RESULTS.md:1-L236](file://rust/TEST_RESULTS.md#L1-L236)

## Conclusion
Nudge’s test strategy separates responsibilities clearly: format and lint checks guard quality, unit tests validate behavior quickly, database-gated tests protect schema and metadata correctness, the authentication suite covers real network, persistence, and session security flows, and the UI parity framework keeps the frontend close to the upstream Twenty product. 

For most contributions, start with the narrowest test covering the changed behavior. Only escalate to database or E2E suites when external state is necessary. Record evidence where the result depends on a browser, a running reference server, or a generated artifact, and preserve enough context—commit, commands, database, and fixtures—for the next developer to reproduce the test.