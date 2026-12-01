## Approach

Nudge uses **Cargo** as its sole third-party dependency manager across all Rust crates; there is no `package.json`, no Go module files, and no vendored source tree for Rust dependencies — every crate resolves from crates.io through Cargo's index (`registry+https://github.com/rust-lang/crates.io-index`). The Leptos client-side-rendered UI is compiled to static assets by **Trunk**, and the resulting `rust/crates/front-app/dist/` bundle (with content-hashed CSS/JS bundles) is checked into the repository rather than rebuilt inside the service container.

## Key Files

- `rust/Cargo.toml` — workspace root declaring `resolver = "2"`, `members = ["crates/core", "crates/server", "crates/front-ui", "crates/front-core", "crates/front-app"]`, shared `[workspace.package]` (`edition = "2021"`, `license = "AGPL-3.0"`, `rust-version = "1.94"`), centralized `[workspace.dependencies]`, and tuned `[profile.release]`. Per-package overrides set `opt-level = 3` for `nudge-server` and `nudge-core`.
- `rust/Cargo.lock` — committed lockfile pinning every direct and transitive crate checksum; header declares it is auto-produced by Cargo. `chrono` was added as an explicit dependency of `nudge-front-core` (the package itself only transitively used it). 
- `rust/crates/front-app/Trunk.toml` — pins `tools.wasm-bindgen.version = "0.2.130"`, sets dev serve address/port (`127.0.0.1:8080`) and target `index.html`.
- Per-crate manifests under `rust/crates/*/Cargo.toml` — member crates import workspace-pinned dependencies via `dep-name.workspace = true`; e.g. `serde.workspace = true`, `axum.workspace = true`, `sqlx.workspace = true`, plus the sibling path dependency `nudge-core = { workspace = true }` declared in the workspace manifest.
- `rust/baseline/standard-application-content-2.61.0.json` — versioned JSON seed consumed by the Standard Application Catalogue bootstrapper, carrying nested identifiers, universal identifiers, and `@@nudge:<table>:<uuid>@@` reference markers that are resolved deterministically at runtime.
- `rust/baseline/core-2.61.0.sql`, `public-2.61.0.sql`, `workspace-schema-2.61.0.sql` — versioned Postgres baseline dumps pinned to Twenty `2.61.0`.
- `rust/tools/test-animation-browser.mjs` — headless Chrome parity test exercising the built gallery through the DevTools Protocol to assert measured browser-side animation state.
- `rust/parity/ui/animation-inventory-2.61.0.md` and `animation-browser-checklist-2.61.0.md` — animation-parity ground-truth inventory and checklist documenting every upstream @keyframe used as a parity contract against Twenty 2.61.0.
- `rust/tools/e2e/account-tokens.inc.sh` — end-to-end script that seeds a SHA-256-hashed `EMAIL_VERIFICATION_TOKEN` row into `core."appToken"`, calls `/auth/verify-email`, exchanges the returned login token at `/auth/tokens`, asserts `isEmailVerified`, checks token row deletion, and verifies replay returns `EMAIL_ALREADY_VERIFIED` (400).
- `rust/parity/ui/signin-diff.json`, `signin-nudge.json`, `signin-reference.json` — parity fixtures recording the complete signed-in request sequence (`PublicWorkspaceData` → `signIn` → `getAuthTokensFromLoginToken` → `currentUser` + metadata queries), diverging from upstream's original flow.

## Architecture & Conventions

1. **Workspace-level version centralization.** All shared crates live under `[workspace.dependencies]` (e.g. `axum = { version = "0.8", features = ["macros"] }`, `sqlx = { version = "0.9", default-features = false, features = [...] }`, `tokio = { version = "1", features = ["full"] }`, `reqwest = { version = "0.12", default-features = false, features = ["rustls-tls", "json"] }`, `redis = { version = "0.27", features = ["tokio-comp", "connection-manager"] }`, `p256`, `rsa`, `quick-xml`, `bcrypt`, `chrono-tz`, `anyhow`, `base64`, `hex`, `hmac`, `regex`, `thiserror = "2"`, `uuid`, `tracing`, `sha*`, `rand`, `hkdf`, `aes-gcm`, `crypto-bigint = "0.7.6"`, `percent-encoding`, `chrono`, `serde_json`, plus the pinned `oxixml-*` SAML/OIDC XML stack at exact `=0.1.2` versions), `nudge-core = { path = "crates/core"}`. Member crates reference them with `dep-name.workspace = true`; mismatched versions are rejected by Cargo's resolver.

2. **Feature-gated third-party crates for WASM compatibility.** Shared dependencies strip native bindings not available on wasm32:
   - `reqwest`: `rustls-tls` + `json` only (no native TLS)
   - `flate2`: only the `rust_backend` feature
   - `redis`: only `tokio-comp` + `connection-manager`
   - `sqlx`: `runtime-tokio,tls-rustls,postgres,uuid,chrono,json,migrate,macros`, default features off

3. **Edition/rust-version inherited workspace-wide.** Every member crate declares `edition.workspace = true`, `license.workspace = true`, and `rust-version.workspace = true`; this enforces the same MSRV (`1.94`) across the workspace.

4. **Optimized release profiles.** Root `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`. Server-facing packages override to `opt-level = 3` (`nudge-server`, `nudge-core`); pure front-* libraries retain the smaller `z` profile.

5. **Static-bundled frontend, no Node toolchain required at runtime.** `rust/crates/front-ui/` holds token/icon generators run during development; the shipped bundle lives under `dist/` and is not regenerated when running or deploying `nudge-server`.

6. **No private registry or vendor directory.** There is no `.cargo/config.toml` pointing at a custom index and no `vendor/` tree — `Cargo.lock` fully documents the published crates.io dependency tree.

7. **Mixed workspace-vs-crate-local dependency strategy.** Long-lived infrastructure crates go through `workspace = true` (`axum`, `serde`, `sqlx`, `tokio`, `uuid`, `redis`, `p256`, `rsa`, `quick-xml`, `chrono-tz`, `anyhow`, `base64`, `bcrypt`, `hex`, `hmac`, `regex`, `tracing`, `sha*`, `rand`, `hkdf`, `aes-gcm`, `crypto-bigint`, `percent-encoding`, `chrono`, `serde_json`), while tighter-bound tools are declared per-crate (`async-stream = "0.3"`, `futures-util = "0.3"`, `http-body-util = "0.1"`, `tower-http = { version = "0.6", features = ["compression-br", "compression-gzip"] }`, `libc = "0.2"`, `tokio-util = { version = "0.7", features = ["io"] }`); server-only cryptographic/runtime deps such as `icu_collator = "2"` / `icu_locale_core = "2"`, `rustls = { version = "0.23", … }`, `tokio-rustls = { version = "0.26", … }`, `url = "2.5.9"`, and `webpki-roots = "0.26"` remain per-crate because they are tightly bound to the server crate; dev-only dependencies like `rand_10 = { package = "rand", version = "0.10"` and `tower = { version = "0.5", features = ["util"] }` are scoped under `[dev-dependencies]`.

8. **Animation-parity tooling decoupled from core deps.** The new `test-animation-browser.mjs` harness and the `animation-inventory-2.61.0.md` / `animation-browser-checklist-2.61.0.md` contracts document upstream Twenty keyframe animations as parity ground truth, exercised under headless Chrome via the DevTools Protocol — they do not introduce additional Rust or Node dependencies beyond the already-present harness scripts.

9. **Workflow trigger pipeline and webhook dispatchers process-wide.** `install_workflow_trigger_dispatcher` installs a process-wide dispatcher that matches database event triggers and creates durable workflow runs (deterministic IDs from version+event) queued through Redis (`WORKFLOW_RUN_QUEUE_PREFIX`) with attempt/exponential-retry policies, executing expression-driven condition filters, step filters, and triggers; the existing webhook dispatcher co-exists alongside it as a parallel subsystem wired in `main.rs`. The record-event preparation layer (`prepare_record_events_for_webhooks` plus `readable_record_events`) ensures only records the webhook's bound role can read are delivered, so subscriptions without a resolved readable-role mask receive zero payloads while shared workloads still batch-deliver once per subscription.

10. **Record-event publication separated into dedicated route helpers.** New `publish_record_batch(workspace_id, object_metadata_id, action, object_name, events, schema, actor)` emits after runners persist rows, bridging mutation snapshots through `record_mutation_properties` into `RecordBroadcastEvent`s keyed by model workspace/object id and gated by schema access; REST/GraphQL transports themselves remain unchanged. Validation rules expose CRUD GraphQL operations (`createValidationRule`, `updateValidationRule`, `deleteValidationRule`) over persisted `core.validationRule` rows mapped through `ValidationRuleRow::dto` alongside existing view/index/webhook handlers without altering the shared error/input layer.

11. **Versioned baseline artifacts coexist with code.** Both `rust/baseline/*.sql` schema dumps and `rust/baseline/standard-application-content-2.61.0.json` carry an explicit `2.61.0` suffix tied to the product release; changing either baseline requires coordinating the file contents with the release number.

## Enforced Rules

- The workspace requires `resolver = "2"`; any crate that implicitly requests v1 resolution will fail to build.
- Shared versions declared in `[workspace.dependencies]` must be updated centrally; member crates use `dep-name.workspace = true` (the established pattern). A member cannot independently bump the shared version without Cargo rejecting the manifest.
- `rust/Cargo.lock` is committed and states it is auto-produced by Cargo; changes should be introduced via `cargo update`/`cargo build`, not hand edits.
- `wasm-bindgen` is pinned to `0.2.130` in `Trunk.toml`, decoupling the WASM toolchain from whatever version is installed globally.
- Frontend artifacts under `front-app/dist/` are treated as immutable generated output: tracked in the repo and served directly, not recomputed at runtime.
- Database schema fixtures under `rust/baseline/` and the Standard Application Catalogue seed under `rust/baseline/standard-application-content-*.json` are versioned alongside the product release tag (current: `2.61.0`); changing the baseline requires coordinating the file content with the product release number.
- Animation parity fixtures under `rust/parity/ui/` carry an explicit Twenty version suffix (`*-2.61.0.*`) and act as immutable contracts matching Twenty's `@keyframe` declarations.
- Sign-in parity fixtures under `rust/parity/ui/signin-*.json` capture the complete `PublicWorkspaceData → signIn → getAuthTokensFromLoginToken → currentUser` wire sequence and serve as the canonical artifact against which upstream divergence is measured.
- API rate-limit buckets are constructed via the shared `crate::throttler` helpers and stored through the existing Redis connection, meaning quota policy is driven by configuration values rather than hard-coded in `api_rate_limit`.