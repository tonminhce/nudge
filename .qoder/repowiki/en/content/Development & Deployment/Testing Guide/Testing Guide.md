# Testing Guide

<cite>
**Referenced Files in This Document**
- [ci.yml](file://.github/workflows/ci.yml)
- [README.md](file://README.md)
- [test-workspace.sh](file://rust/tools/test-workspace.sh)
- [auth-e2e.sh](file://rust/tools/auth-e2e.sh)
- [ui-parity-harness.mjs](file://rust/tools/ui-parity-harness.mjs)
- [ui-parity-scenarios.mjs](file://rust/tools/ui-parity-scenarios.mjs)
- [ui-parity-cdp.mjs](file://rust/tools/ui-parity-cdp.mjs)
- [capture-welcome-footer-links.mjs](file://rust/tools/capture-welcome-footer-links.mjs)
- [capture-welcome-workspace-name.mjs](file://rust/tools/capture-welcome-workspace-name.mjs)
- [capture-welcome-signup-payload.mjs](file://rust/tools/capture-welcome-signup-payload.mjs)
- [port-only-field-probe.py](file://rust/tools/port-only-field-probe.py)
- [reference-type-fields.py](file://rust/tools/reference-type-fields.py)
- [port-only-field-probe-2026-12-02.json](file://rust/parity/backend/port-only-field-probe-2026-12-02.json)
- [welcome-signup-payload-2026-12-01.json](file://rust/parity/ui/welcome-signup-payload-2026-12-01.json)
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
9. [Parity Capture Utilities](#parity-capture-utilities)
10. [Reference Type Field and Port-Only Probe Tooling](#reference-type-field-and-port-only-probe-tooling)
11. [Reference Artifacts and Schema Baselines](#reference-artifacts-and-schema-baselines)
12. [Writing New Tests](#writing-new-tests)
13. [Debugging Failing Tests](#debugging-failing-tests)
14. [Conclusion](#conclusion)

## Introduction
Nudge uses a multi-level testing strategy that ranges from pure Rust unit tests behind the `cargo test` gate to integration suites backed by real Postgres, an authenticated end-to-end suite using both PostgreSQL and Redis, and a browser-based UI parity framework comparing the current implementation against the upstream Twenty CRM v2.61.0 reference. It also includes focused tooling for metadata contract verification, including a live GraphQL probe used to determine whether a field visible only on the port's type registry is genuinely queryable elsewhere.

The repository organizes test data around the Rust workspace under `rust`, CI configuration under `.github/workflows`, test execution tools under `rust/tools`, UI parity artifacts under `rust/parity`, and backend metadata fixtures under `rust/parity/backend`. The top-level documentation records current CI outcomes in `rust/TEST_RESULTS.md` and defines expectations for visual equivalence in `rust/UI_PARITY.md`.

**Section sources**
- [README.md:1-207](file://README.md#L1-L207)
- [TEST_RESULTS.md:1-236](file://rust/TEST_RESULTS.md#L1-L236)
- [UI_PARITY.md:1-161](file://rust/UI_PARITY.md#L1-L161)

## Testing Strategy Overview
The project applies several complementary layers:

| Layer | Purpose | Scope | Infrastructure |
|---|---|---|---|
| Formatting and lint checks | Prevent style drift and catch warnings before testing runs | Whole Rust workspace | CPU only |
| Unit tests | Verify deterministic logic without external services | Core crates and server modules | CPU only |
| Database-gated tests | Validate schema generation, migration backfills, object models, and metadata queries | Real PostgreSQL | PostgreSQL only |
| Authentication E2E suite | Exercise sign-up, login, sessions, refresh tokens, API keys, CSRF protection, and related endpoints | Real PostgreSQL and Redis | PostgreSQL and Redis |
| UI parity tests | Compare rendered interfaces, navigation flows, and captured request payloads against the pinned upstream Twenty build | Chromium-driven browsers | Reference URL + local Nudge instance |
| Metadata contract probes | Decide which differing type-field rows are actually meaningful versus merely omitted from introspection | Live GraphQL over HTTP | Local references and port instances |

```mermaid
graph TB
    Code["Developer changes"] --> Gate["Formatting and clippy gate"]
    Gate --> Unit["Rust unit tests"]
    Unit --> DBTests["Database-gated tests"]
    Unit --> E2E["Auth end-to-end tests"]
    Unit --> Metadata["Metadata contract tools"]
    E2E --> AuthSuite["Authentication scenarios"]
    AuthSuite --> Postgres["PostgreSQL"]
    AuthSuite --> Redis["Redis"]
    UI["UI or metadata changes"] --> Parity["UI parity comparisons"]
    Parity --> Reference["Upstream Twenty 2.61.0"]
    Parity --> NudgeBrowser["Nudge UI capture"]
    Parity --> Footers["Footer-link resolution"]
    Parity --> NameProbe["Workspace-name probe"]
    Parity --> SignupPayload["Sign-up wire capture"]
    Metadata --> FieldProbe["Port-only field probe"]
    Metadata --> RegistryFields["Type field list comparison"]
    FieldProbe --> PortGraphQL["Port GraphQL /metadata"]
    FieldProbe --> RefGraphQL["Reference GraphQL /metadata"]
```

This diagram summarizes test levels rather than representing one single function call chain.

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
If you started services with `docker compose -f rust/infra/docker-compose.yml`, use the script's helper functions that default to the `infra-db-1` container and the `default` database. You may override:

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
| `ui-parity-cdp.mjs` | Provides Chromium DevTools Protocol session management, input simulation, storage persistence, and auxiliary parity utilities |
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

## Parity Capture Utilities
Beyond general scenario-driven comparisons, the repository provides focused parity capture utilities for the welcome/sign-up experience. They share the CDP session layer in `ui-parity-cdp.mjs` but exercise more targeted behaviors: page rendering, cross-origin link resolution, rendered workspace name verification, and intercepted sign-up request bodies.

### Footer-link resolver
`rust/tools/capture-welcome-footer-links.mjs` inspects the `/welcome` page on both the Twenty reference origin and the local Nudge origin. It locates anchor elements whose `href` contains `privacy` or `terms`, collects the containing element's readable footer text, and records for each link:

- Rendered text.
- Raw `href` attribute.
- Resolved absolute URL.
- Link target.
- Link relation.
- Whether the destination shares the page origin.

For non-same-origin links, the utility records that they open externally. For same-origin links, it navigates to the destination, waits for stabilization, then captures the destination page URL, document title, and truncated body text. Errors opening either origin are recorded instead of crashing the entire report.

Typical controls include:

- `REFERENCE_PARITY_ORIGIN`: reference Twenty page origin.
- `NUDGEPARITYORIGIN`: local Nudge page origin.
- `WELCOME_FOOTER_JSON`: output path, defaulting to `parity/ui/welcome-footer-links-2026-12-01.json`.
- `WELCOME_FOOTER_PORT`: base CDP port, with a second tab allocated by incrementing the port for the Nudge session.

```mermaid
sequenceDiagram
    participant CLI as "Welcome footer linker"
    participant Ref as "Reference Chromium"
    participant Nudge as "Nudge Chromium"

    CLI->>Ref: Navigate to REFERENCE_PARITY_ORIGIN/welcome
    CLI->>Ref: Wait for form, stabilize
    CLI->>Ref: Query privacy/terms anchors
    loop Each link
        alt Same-origin link
            CLI->>Ref: Navigate to resolved link
            CLI->>Ref: Capture title and text
        else External link
            CLI->>CLI: Record as new-tab-external
        end
    end
    CLI->>Nudge: Repeat capture for NUDGE_PARITY_ORIGIN
    CLI->>CLI: Write JSON report
```

**Diagram sources**
- [capture-welcome-footer-links.mjs:1-L70](file://rust/tools/capture-welcome-footer-links.mjs#L1-L70)

### Workspace-name probe
`rust/tools/capture-welcome-workspace-name.mjs` validates that the welcome page renders a greeting including the public workspace display name. It supports probing one required Nudge origin plus additional origins provided through `WELCOME_NAME_ORIGINS`, separated by commas.

For each origin, it:

1. Opens a CDP session and navigates to `/welcome`.
2. Waits for the sign-up form.
3. Reads the `.auth-heading-text` heading.
4. Reads the optional `.auth-workspace-badge` glyph, color, and background style.
5. Calls the Nudge server's metadata endpoint to retrieve the public workspace display name for the current origin.
6. Checks whether the heading equals `Welcome, <displayName>.`

Output is written to `WELCOME_NAME_JSON`, defaulting to `parity/ui/welcome-workspace-name-probe-2026-12-01.json`. The report includes the GraphQL query used and one result per target origin.

```mermaid
flowchart TD
    Config["Parse NUDGE_PARITY_ORIGIN<br/>plus WELCOME_NAME_ORIGINS"] --> Open["Open CDP session for target origin"]
    Open --> Welcome["Navigate to /welcome"]
    Welcome --> FormWait["Wait for auth form"]
    FormWait --> Rendered["Capture heading,<br/>badge text, colors"]
    Rendered --> Query["POST /metadata with GraphQL<br/>GetPublicWorkspaceDataByDomain"]
    Query --> Served["Extract displayName from response"]
    Served --> Match{"Heading equals<br/>Welcome, <displayName>?"}
    Match --> Collect["Collect result per origin"]
    Collect --> Next{"More targets?"}
    Next -->|Yes| Open
    Next -->|No| Save["Write probe report"]
```

**Diagram sources**
- [capture-welcome-workspace-name.mjs:1-L66](file://rust/tools/capture-welcome-workspace-name.mjs#L1-L66)

### Sign-up wire payload capture
`rust/tools/capture-welcome-signup-payload.mjs` asserts that the sign-up HTTP request sends the public display name selected from the rendered heading. It performs the following interactions in a single Nudge Chromium session:

1. Navigates to `/welcome`.
2. Waits for the sign-up form.
3. Captures the heading text, for example `Welcome, My Workspace.`.
4. Fills an autocomplete `email` field.
5. Waits briefly for input handling.
6. Submits the initial step and waits for the password field.
7. Fills the password field.
8. Enables the CDP `Fetch.requestPaused` interceptor for requests matching `*/auth/sign-up*`.
9. Submits again.
10. Aborts every matched request using `Fetch.failRequest`, so the sign-up request never reaches the server.
11. Verifies that the captured request is exactly one, contains a JSON payload with a `password` field, and contains `workspaceDisplayName` matching the rendered heading.
12. Redacts the `password` property before writing the report.

The resulting fixture writes:

- `capturedAt`, `origin`, and the `cdp-fetch-requestPaused` interception method.
- The observed heading.
- Generated test `email`.
- The single signed-up request record with URL, method, raw body, parsed payload, sorted keys, and redacted password.
- `workspaceDisplayName`, derived from the parsed payload.
- `workspaceDisplayNameMatchesHeading`, asserted from the heading–payload relationship.
- `signUpAbortedBeforeServer`, indicating that the browser stayed on the welcome pathname rather than navigating away.
- `stateAfterAbortedSubmit`, confirming whether the page remains on the password input after aborting the request.

Evidence captured under `rust/parity/ui/welcome-signup-payload-2026-12-01.json` demonstrates the current expectation: the POST `/auth/sign-up` body contains a `workspaceDisplayName` matching the rendered heading. For example, the fixture stores a displayed name in the request body alongside email, locale, and a redacted password, and sets the state flags accordingly.

```mermaid
sequenceDiagram
    participant CLI as "Sign-up payload capturer"
    participant Browser as "Nudge Chromium"
    participant Nudge as "Nudge Server"
    participant Network as "Network stack"

    CLI->>Browser: Go to /welcome
    Browser->>Browser: Fill email, submit
    Browser->>Network: Initial navigation request
    Browser->>Browser: Wait for password field
    Browser->>Browser: Fill password, submit
    Browser->>Network: Intercept Fetch.enable
    Network-->>Browser: Fetch.requestPaused(/auth/sign-up)
    Browser->>Browser: Abort request via Fetch.failRequest
    Browser->>CLI: Report captured body
    CLI->>CLI: Assert one request with workspaceDisplayName
    CLI->>CLI: Redact password and save fixture
```

**Diagram sources**
- [capture-welcome-signup-payload.mjs:1-L93](file://rust/tools/capture-welcome-signup-payload.mjs#L1-L93)
- [welcome-signup-payload-2026-12-01.json:1-36](file://rust/parity/ui/welcome-signup-payload-2026-12-01.json#L1-L36)

### Shared CDP Session Helper
These utilities rely on `rust/tools/ui-parity-cdp.mjs`, which manages headless Chrome for Testing instances via Chromium DevTools Protocol. Its session capabilities relevant to the new welcome capture workflows include:

- Automatic Chrome binary discovery with support for `CHROME_BIN` and cached Chrome for Testing locations.
- Safe refusal to spawn the production Google Chrome bundle.
- Dynamic port allocation through a simple local listener.
- Long-lived WebSocket connection over the remote debugging port.
- Tab creation, page/runtime/network enables, and device emulation settings.
- JavaScript evaluation with exception forwarding.
- Simulated input actions through `fill`, `click`, `focus`, `insertText`, `pressEnter`, and `clickText`.
- Stability primitives such as `wait` for predicates and `settle` for fixed delays.
- Storage persistence for parity sessions.
- Message broadcasting to let scripts attach listeners for events such as `Fetch.requestPaused`.
- Graceful process termination and profile cleanup.

For the sign-up payload interceptor specifically, the script attaches an `onMessage` callback that collects `Fetch.requestPaused` messages, enables and disables the `Fetch` domain, and issues `Fetch.failRequest` to abort requests without completing them. The footer-link and workspace-name probes use the normal `goto`, `wait`, `settle`, and `evaluate` methods.

**Section sources**
- [capture-welcome-footer-links.mjs:1-L70](file://rust/tools/capture-welcome-footer-links.mjs#L1-L70)
- [capture-welcome-workspace-name.mjs:1-L66](file://rust/tools/capture-welcome-workspace-name.mjs#L1-L66)
- [capture-welcome-signup-payload.mjs:1-L93](file://rust/tools/capture-welcome-signup-payload.mjs#L1-L93)
- [ui-parity-cdp.mjs:1-L290](file://rust/tools/ui-parity-cdp.mjs#L1-L290)
- [welcome-signup-payload-2026-12-01.json:1-36](file://rust/parity/ui/welcome-signup-payload-2026-12-01.json#L1-L36)

## Reference Type Field and Port-Only Probe Tooling
Some fields that appear in the port's GraphQL type registry do not appear in the reference's introspection because the reference deliberately omits them. Comparing the two type registries therefore produces rows labeled `port-only`, but those rows cannot prove that the field is rejected at runtime. The intended decision flow treats the live query as the oracle: keep a field if the reference accepts it at query time, even when its definition is missing from introspection.

The tooling supporting this workflow has three components:

1. `rust/tools/reference-type-fields.py` parses the Nudge metadata selection table, introspects the reference GraphQL server, computes divergences between port and reference field lists, and marks each divergence as either `port-only` or `reference-only`.
2. `rust/tools/port-only-field-probe.py` takes those potentially misleading `port-only` rows and asks each live server to execute a small query.
3. A timestamped fixture under `rust/parity/backend` records the verdicts so regressions in query behavior can be reviewed as evidence.

### What the type-field comparator records
`reference-type-fields.py` reads `rust/crates/server/src/metadata/api/selection.rs` and enumerates the types listed in `TYPE_REGISTRY` up to `ROOT_FIELDS`. It then performs two GraphQL queries against the reference instance running at `http://127.0.0.1:3001`:

- An augmented `__type(name: ...)` introspection request for every registered type, including name, kind, and normalized field entries.
- A union-member query that expands unions into their possible types and fields.

It reconstructs the port's own field lists from the same selection source and compares them against the reference's reported fields. Entries that exist only on the port are emitted as `port-only`; entries present in the reference but absent from the port are emitted as `reference-only`. The output file contains timestamps, type names, missing types, field rows, union expansions, and the accumulated divergence list.

The module docstring explicitly warns that reference introspection omits certain names such as `Application.defaultRoleId`, `View.isCustom`, and `NavigationMenuItem.folderId`. Consequently, the presence of a `port-only` row must not itself prevent keeping the corresponding port field.

### How the port-only probe resolves ambiguity
`port-only-field-probe.py` receives the suspect field names and issues direct GraphQL queries to both live servers:

| Parameter | Default | Purpose |
|---|---|---|
| Reference root | `http://127.0.0.1:3001` | Upstream Twenty GraphQL endpoint used as the comparison baseline |
| Port root | `http://127.0.0.1:3000` | Local Nudge GraphQL endpoint under review |
| Reference token | `/tmp/ref-token-creds.json` | Authorization token read from a credential JSON containing a `token` field |
| Port token | `/tmp/nudge-token-mine.json` | Local authentication token for the Nudge instance |
| Output path | `/tmp/port-only-field-probe.json` | Timestamped JSON verdict file |

The `CASES` dictionary maps each candidate field to a narrow GraphQL query designed to exercise exactly that selector. Examples include `Agent.isCustom`, `Application.defaultRoleId`, `ConnectedAccountPublicDTO.visibility`, `FrontComponent.applicationTokenPair`, `NavigationMenuItem.folderId`, `Object.isUIReadOnly`, `Field.isUIReadOnly`, `Index.isCustom`, `PageLayoutTab.isOverridden`, `PageLayoutWidget.gridPosition`, `PageLayoutWidget.isOverridden`, `View.isCustom`, `View.openRecordIn`, `ViewField.isOverridden`, `ViewFieldGroup.isOverridden`, `ObjectPermission.restrictedFields`, and `ObjectRecordsPermissions.restrictedFields`.

The probe calls the `/metadata` endpoint for each case twice—once per server—and records:

- The original query.
- A per-server status of `ok` or `error`.
- Any error message returned by the server.
- Whether both servers returned identical status and error text.

Instead of throwing, it catches `urllib.error.HTTPError` and deserializes the error response, so a server-side validation error still becomes a structured verdict. The summary prints the number of identical verdicts among all cases and one line per candidate showing the field name, the reference outcome, and the port outcome. The printed total and the JSON contents together provide a concise regression signal.

### Evidence from the current fixture
The fixture `rust/parity/backend/port-only-field-probe-2026-12-02.json` captures nineteen distinct candidate cases with the timestamp `2026-12-02T06:31:18Z`. Every case has `identical: true`, which means both servers agreed on whether the requested field could be queried successfully.

Two important facts emerge from the fixture:

- Some fields succeed on both servers and return empty messages. These are genuinely queryable and must be kept even though the reference's introspection does not list them.
- Other fields fail on both servers for the same reason. `FrontComponent.applicationTokenPair`, for example, produces `"Cannot query field \"id\" on type \"ApplicationTokenPair\"."` on both servers because the nested fragment selects an `id` that does not exist in that reference type. Matching failures are themselves valuable evidence.

The combination of successful and intentionally failing identical verdicts is what makes the probe reliable: it distinguishes unintentional divergence from known and acceptable differences.

```mermaid
flowchart TD
    Registry["Port metadata registry"] --> Divergence["Compute port-only and reference-only fields"]
    Divergence --> Suspect["Mark suspect port-only rows"]
    Suspect --> Probe["Execute per-case GraphQL queries"]
    Probe --> RefQuery["Query http://127.0.0.1:3001/metadata"]
    Probe --> PortQuery["Query http://127.0.0.1:3000/metadata"]
    RefQuery --> Verdict["Compare status and message"]
    PortQuery --> Verdict
    Verdict --> Fixture["Write timestamped fixture under rust/parity/backend"]
    Fixture --> Decision["Keep fields with identical verdicts<br/>even when reference introspection omits them"]
```

### Relationship to the reference type-field tool
The two Python tools serve distinct roles:

- `reference-type-fields.py` describes structural discrepancies found by introspecting the reference's exposed type registry.
- `port-only-field-probe.py` answers whether those discrepancies matter at query time.

They communicate conceptually through the `port-only` classification. A developer inspecting the reference tool's `fieldListDivergences` should run the probe when uncertain whether a port-only field should remain. The probe does not currently accept a custom argument list, so users edit the `CASES` dictionary directly for ad hoc candidates beyond the maintained seventeen.

### Running the probe locally
The probe requires:

1. A local Nudge server responding at port 3000 with a valid credential stored at `/tmp/nudge-token-mine.json`.
2. A local or proxied reference server responding at port 3001 with a valid credential stored at `/tmp/ref-token-creds.json`.
3. Python 3 capable of executing the script.
4. `date` available for UTC timestamp generation.

Invoke it with an optional positional argument pointing to the desired JSON output path. If the output argument is omitted, the script writes `/tmp/port-only-field-probe.json` and prints identical-verdict counts along with per-case status detail. Add or remove entries in the `CASES` dictionary whenever the suspected port-only field set changes, then re-run the script and compare the new JSON under `rust/parity/backend` against the latest committed artifact.

**Section sources**
- [port-only-field-probe.py:1-104](file://rust/tools/port-only-field-probe.py#L1-L104)
- [port-only-field-probe-2026-12-02.json:1-209](file://rust/parity/backend/port-only-field-probe-2026-12-02.json#L1-L209)
- [reference-type-fields.py:1-189](file://rust/tools/reference-type-fields.py#L1-L189)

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
| Targeted parity behavior | Dedicated capture utility under `rust/tools` with fixture output under `rust/parity/ui` | Browser + target server origin(s) |
| Metadata registry or GraphQL discrepancy analysis | Python probe under `rust/tools` with fixture output under `rust/parity/backend` | Two running GraphQL servers and JWT tokens |

### Naming conventions
- Use module names that can be passed to `cargo test`, for example `workspace_migrations`, `standard_objects`, `webhook`, `email`.
- Name database-backed test targets clearly, for example `the_index_view_sweep` and `metadata::api`.
- Use scenario identifiers under `ui-parity-scenarios.mjs` that describe the product surface, for example `welcome`, `signin`, `toast`, `command-menu`.
- Give capture utilities semantic filenames that identify the behavior being inspected, for example `capture-welcome-footer-links.mjs` and `capture-welcome-signup-payload.mjs`.
- Label metadata probe fixtures with dates so successive runs can be compared chronologically.

### Fixtures and state
- Prefer isolated databases created per test run when possible, as shown by `test-workspace.sh`.
- For E2E scripts, use timestamped suffixes for emails, workspace subdomains, and cookies to avoid collisions.
- For UI parity, keep selectors specific but resilient to hash-based CSS classes; rely on structural attributes or semantic markers when possible.
- For parity capture utilities, store time-stamped fixture JSONs under `rust/parity/ui`, making the change easy to review as evidence.
- For metadata probe results, place timestamped fixtures under `rust/parity/backend` and commit them with explanatory comments when the accepted behavior differs from naive introspection.
- Never expose secrets in fixture outputs. The sign-up payload capturer deliberately redacts `password` from the serialized body before saving evidence.
- Do not reuse live screenshot evidence from unrelated commits. `UI_PARITY.md` explicitly documents that password/sign-in/toast ledgers and other evidence must not be reused casually.

### Error handling and clarity
- Make assertions fast and informative. For shell-based tests, follow the pattern of labeling checks, printing `PASS`/`FAIL`, and surfacing totals.
- For parity tests, use explicit `ignoreSelectors`, tolerate numeric drift where layout differs slightly, and keep `visualOnly` confined to cases that intentionally exclude text/content comparisons.
- For parity capture utilities, prefer structured error records in the output JSON over crashing the caller, as shown by the footer-link resolver catching errors per origin.
- For metadata probes, treat HTTP errors as part of the expected server response shape. `port-only-field-probe.py` reads error responses as JSON and returns a `status` of `error` with a message, preserving determinism when a server rejects the field.

**Section sources**
- [test-workspace.sh:1-L39](file://rust/tools/test-workspace.sh#L1-L39)
- [auth-e2e.sh:1-L327](file://rust/tools/auth-e2e.sh#L1-L327)
- [capture-welcome-signup-payload.mjs:61-L93](file://rust/tools/capture-welcome-signup-payload.mjs#L61-L93)
- [UI_PARITY.md:1-L161](file://rust/UI_PARITY.md#L1-L161)
- [ui-parity-scenarios.mjs:1-L200](file://rust/tools/ui-parity-scenarios.mjs#L1-L200)
- [port-only-field-probe.py:45-L78](file://rust/tools/port-only-field-probe.py#L45-L78)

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
| Welcome footer-link capture fails for one origin | Destination page did not load, selector missing, or external link blocked | Check the error object in the JSON report under the failing origin |
| Workspace-name probe fails to resolve display name | GraphQL query returned null, heading is missing, or origin mismatch | Inspect the corresponding `results` entry for the failed origin |
| Sign-up payload capture reports wrong request count | CDP interceptor matched too many or no requests | Verify the `WELCOME_SIGNUP_*` environment variables and inspect the captured `requests` array |
| Port-only field probe reports mismatches | Token, server URL, or field query differs between port and reference | Confirm both `/metadata` endpoints respond, validate the token files, and inspect the per-case `message` fields in the fixture |
| Reference type-field diff shows stale `port-only` rows | Introspection or metadata selection changed | Re-run the reference tool, inspect `fieldListDivergences`, then validate with the port-only probe |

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

#### Welcome parity capture utilities
1. Ensure the target servers are reachable at the origins specified by `REFERENCE_PARITY_ORIGIN`, `NUDGEPARITYORIGIN`, or `WELCOME_NAME_ORIGINS`.
2. Set the parity port environment variables if another process owns the default ports.
3. Inspect the generated JSON file, especially error entries and arrays of requested routes or probe results.
4. For the sign-up payload fixture, verify that the heading, `workspaceDisplayName`, and request body still agree, since the script asserts that their values match.
5. Re-run only the failing script rather than all parity work until its behavior is understood.

#### Metadata probe failures
1. Verify that the reference server serves port 3001 and the local Nudge instance serves port 3000.
2. Confirm that `/tmp/ref-token-creds.json` and `/tmp/nudge-token-mine.json` exist, contain a JSON object with a `token` field, and are readable.
3. Run `reference-type-fields.py` first and inspect `fieldListDivergences`.
4. For each suspect `port-only` row, decide whether the referenced field is intentionally supported.
5. Append or maintain the corresponding entry in `port-only-field-probe.py`'s `CASES` dictionary and run the probe again.
6. Compare the new fixture under `rust/parity/backend` with the previous commit. Identify whether an identical error is expected, or whether the field behaves differently on the port than on the reference.
7. Keep a field if both servers accept or reject the field for the same reason, even if the reference's introspection omits it.

**Section sources**
- [test-workspace.sh:1-L39](file://rust/tools/test-workspace.sh#L1-L39)
- [ci.yml:1-L122](file://.github/workflows/ci.yml#L1-L122)
- [auth-e2e.sh:1-L327](file://rust/tools/auth-e2e.sh#L1-L327)
- [capture-welcome-signup-payload.mjs:61-L93](file://rust/tools/capture-welcome-signup-payload.mjs#L61-L93)
- [ui-parity-scenarios.mjs:200-L255](file://rust/tools/ui-parity-scenarios.mjs#L200-L255)
- [UI_PARITY.md:1-L161](file://rust/UI_PARITY.md#L1-L161)
- [TEST_RESULTS.md:1-L236](file://rust/TEST_RESULTS.md#L1-L236)
- [port-only-field-probe.py:45-L104](file://rust/tools/port-only-field-probe.py#L45-L104)
- [reference-type-fields.py:45-L189](file://rust/tools/reference-type-fields.py#L45-L189)

## Conclusion
Nudge's test strategy separates responsibilities clearly: format and lint checks guard quality, unit tests validate behavior quickly, database-gated tests protect schema and metadata correctness, the authentication suite covers real network, persistence, and session security flows, and the UI parity framework keeps the frontend close to the upstream Twenty product.

The newer parity capture utilities add a targeted middle ground between broad scenario diffs and unit tests. They can inspect rendered footer navigation links across reference and Nudge origins, verify that the welcome greeting reflects the public workspace display name, and capture the exact sign-up request body before it reaches the server. They extend the existing CDP session layer rather than replace it, keeping Nudge's parity ecosystem reusable and predictable.

Metadata contract verification has received the same careful treatment. Where naive introspection cannot determine whether a port-only field is safe to keep, the test strategy promotes the live GraphQL query to authoritative evidence. `reference-type-fields.py` records structural divergence, while `port-only-field-probe.py` confirms whether that divergence affects runtime queries. The committed `rust/parity/backend/port-only-field-probe-2026-12-02.json` fixture demonstrates that seventeen maintained cases, including nested fragments that intentionally fail, produce identical results on both servers. That agreement justifies retaining the fields even when the reference's introspection silently omits them.

For most contributions, start with the narrowest test covering the changed behavior. Only escalate to database, E2E, browser, or metadata-probe suites when the behavior depends on external state, browser rendering, or live GraphQL interpretation. Record evidence where the result depends on a browser, a running reference server, a generated artifact, or a query-time decision, and preserve enough context—commit, commands, database, tokens, and fixtures—for the next developer to reproduce the test.