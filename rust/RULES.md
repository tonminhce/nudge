# Rules

Behaviours the user has corrected. Every unit must keep each one. Add a line the moment the user
corrects a behaviour, so the next unit and the next session cannot make the same mistake again.

Rules are added with:

```sh
rust-anything rules <repo> --add "<the rule, in one sentence>"
```

## Corrections

### R-001: No comments in code
- **Statement:** No comments in code. This covers every source file the port writes: Rust, SQL and
  shell. No `//`, `///`, `//!` or `--` comments, and no comment blocks.
- **Why:** The user set it as a hard rule on 2026-11-26. The code has to read on its own; the
  reasoning belongs in the documentation, not in the source.
- **How to apply:** Write the code without comments. Put the explanation in `DECISIONS.md` (an ADR),
  `GLOSSARY.md`, `MAP.md` or `HANDOFF.md` instead. This overrides the `rust-anything` convention of
  marking infallible states with an `// INFALLIBLE:` comment: do not add such a comment, and do not
  let one survive a rewrite. Documentation files (`.md`) keep their prose; `.env.example` and the
  generated SQL baseline keep no comments either.

### R-002: The auth flows are verified against the upstream behaviour, not guessed
- **Statement:** Every auth behaviour is checked against the upstream implementation before it is
  considered done. The three ways to check: the JWT vectors in
  `crates/server/src/auth/jwt_service.rs` (signed by Node, see
  `tools/generate-jwt-test-vectors.mjs`), the bit-compatibility checklist in
  `research/auth-permissions.md` section 6, and the end-to-end script `tools/auth-e2e.sh`.
- **Why:** The upstream uses several details that look like bugs but are the contract: the legacy
  HS256 secret has no separator between its parts, the refresh token stays usable for one minute
  after it is rotated, the login token is single use, and the two factor table is keyed by
  `userWorkspaceId` and not by `userId`.
- **How to apply:** When a flow disagrees with `research/auth-permissions.md`, the research wins.
  When the research is silent, read the upstream source before writing code, and add a test.
  An end-to-end assertion has to create the state its name claims: `/auth/sign-up` leaves
  `isEmailVerified` false in upstream (`signUpInWorkspace` passes no `isEmailAlreadyVerified`,
  `auth.service.ts` `formatUserDataPayload`), so a check about an already-verified address has to
  get there through the flow, not by flipping the column. Seed the credential the flow consumes
  (a SHA-256 `EMAIL_VERIFICATION_TOKEN` row for the disposable run user, as `e2e/sso.inc.sh` does
  for SSO exchange tokens), call `/auth/verify-email` for the 200, then assert the flag, the
  consumed token, the replay rejection and the already-verified code. Writes stay inside the rows
  the run created; never touch `twenty_ref` or another shared row.

- DB-gated tests must run core migrations through workspace_migrations::ddl::test_support::migrate_core (pins search_path to public, advisory-locked, fails loudly); never sqlx::migrate! on the AppState pool and never swallow the result with .ok()? — the pool search_path makes sqlx re-apply migrations against a split _sqlx_migrations ledger and .ok()? turns every DB-gated test into a silent skip.
- core.objectMetadata.targetTableName stores the literal 'DEPRECATED' upstream at 2.61.0; the physical workspace table name must be derived from nameSingular + application universal identifier (compute_object_target_table), never read from that column.

### R-003: Frontend parity is exact and measured live
- **Statement:** Frontend UI must match the live Twenty CRM v2.61.0 reference exactly; verify every surface with side-by-side browser screenshots and computed styles, with zero tolerated visual differences.
- **Why:** The user requires the port to look and behave like the real product, not an approximation.
- **How to apply:** Use `tools/ui-parity-harness.mjs` from the persistent Qoder Browser `node_repl`. For every page, component and interaction, capture the reference and Nudge at the same viewport and state with `captureSurface`, then run `diffSurfaces` and `formatDiff`. Compare DOM structure, geometry, computed layout/spacing/color/typography, SVG markup/stroke, focus/disabled state, and animation timing/keyframes. The default tolerance is zero; only explicit branding/text substitutions may be ignored. Save paired screenshots and the JSON diff as evidence, exercise the real pointer/keyboard path, and do not mark the UI unit done until the diff is empty and the interaction matches. Build release assets with `tools/build-frontend.sh` so the exact upstream fonts are copied into `dist/fonts`. The harness captures every attribute, including class and data attributes, and every diff ledger records its selectors, tolerance and explicit ignore paths; never treat an old zero-diff ledger as current evidence. Run `node --test tools/ui-parity-harness.test.mjs` when changing the harness.

### R-004: The backend scope is every Twenty feature
- **Statement:** Backend must reimplement every Twenty CRM feature, not only the daily-driver surface; keep the full wave-6 and wave-7 scope and prove behavior with live reference parity.
- **Why:** The user explicitly rejected a reduced scope.
- **How to apply:** Track every feature in `FEATURE-PARITY.md`; do not mark the migration complete while any applicable row remains todo or part.

### R-005: Workspace tests use an isolated serial database
- **Statement:** Run the full Rust workspace suite through `bash tools/test-workspace.sh`; never point DB-gated tests at the shared Twenty parity database.
- **Why:** Core migrations mutate shared schema and parallel tests race on the migration ledger, producing false failures and contaminating live parity state.
- **How to apply:** The harness creates a uniquely named Postgres database, sets `NUDGE_TEST_DATABASE_URL` without printing credentials, and runs `cargo test --workspace -- --test-threads=1`. On exit it removes only the ephemeral Redis container and leaves the numbered database in place for inspection: harness tooling never drops a database.
- Redis-gated tests read `TEST_REDIS_URL` through `crate::test_support::test_redis_url` and never swallow the absence of it: with `NUDGE_REQUIRE_REDIS_TESTS` set the test fails loudly, and the harness and the CI gate job both set it next to an isolated Redis (the harness starts an ephemeral Redis container on a random loopback port and removes it on exit). A Redis-gated test that returns early when the URL is missing turns into a silent skip, which is how the SAML replay guard came to pass without ever running.
- A test that hard-requires Postgres runs in the `db-tests` CI job, which provisions the database and a Redis service, and is excluded from the `gate` job by its module path. The exclusion is not a silent skip: the gate job has no database, so a test that stops matching the exclusion filter fails there instead of disappearing.
