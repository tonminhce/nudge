# Batch AT canonical gate verdict

Instrument: `bash rust/tools/gate-batch.sh AT`, attempt 6 of this batch. Tip under gate and published:
`1b3b4a1d` (previous published tip `36191712`). Attempts 1-5 produced no verdict and their logs are tracked under
`void-runs/`:

- run 1 died on a stale docker allocation for the metadata-redis port.
- run 2 lost `infra-db-1` and `infra-redis-1` at 12:39:32Z while the harness leg was running.
- run 3 was a false red created by the first version of my reachability guard, which discarded stderr
  from `docker ps` and read a daemon hiccup as "container gone". The guard now probes the port
  (`rust/tools/pg-shared.sh::nudge_pg_state`).
- run 4 was a REAL red of a kind none of the database stamps could see: `HARNESS_RC=101`, 3503 passed,
  16 failures all ending `Connection refused (os error 61)`, with `db_state=reachable`, no
  `DB_TRANSITION=down` and `HARNESS_DB_LOSS_LINES=0`. `query/runner/test_support.rs::test_config`
  hardcoded `redis://127.0.0.1:6397` while the harness exports `TEST_REDIS_URL` on the port it actually
  bound, so 16 legs reached a port the canonical harness never binds; they had been green only while an
  ambient host redis held 6397. Fixed in `2dcecbd6`, and the gate stamps `HARNESS_REDIS_REFUSALS` from
  then on so the second service axis is part of the verdict.
- run 5 was the same class in a second fixture: one failure, 3518 passed, again with every database stamp
  green. `metadata/api/handlers.rs::auth_config` read `NUDGE_TEST_REDIS_URL`, which nothing exports, and
  fell through to its `redis://127.0.0.1:6380` literal. Fixed in `fa5df581` and written up as an
  `AGENTS.md` rule.

| leg | marker | rc |
| --- | --- | --- |
| `cargo fmt --all --check` | FMT_RC | 0 |
| `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | CLIPPY_RC | 0 (1 `Checking nudge-server` line) |
| wasm clippy `nudge-front-core --lib` | WASM_CLIPPY_RC[nudge-front-core --lib] | 0 |
| wasm clippy `nudge-front-ui --lib` | WASM_CLIPPY_RC[nudge-front-ui --lib] | 0 |
| wasm clippy `nudge-front-app --bins` | WASM_CLIPPY_RC[nudge-front-app --bins] | 0 |
| `bash rust/tools/test-workspace.sh` | HARNESS_RC | 0 |

Harness tally: 11 `test result:` lines (chain stamp `11`), 3525 passed, 0 failed, 0 `FAILED` lines,
0 `no space left` lines.

Environment stamps for the harness leg: precheck `db_state=reachable`, 0 `DB_TRANSITION=down` lines,
`HARNESS_DB_STATE=reachable` at the end, `HARNESS_DB_LOSS_LINES=0`, `HARNESS_REDIS_REFUSALS=0`. Both
service axes held for the whole leg, so this tally is a code verdict.

## What this batch carries

The `.rs` delta against the previous published tip is 5 file(s): `rust/crates/server/src/metadata/api.rs`, `rust/crates/server/src/metadata/api/handlers.rs`, `rust/crates/server/src/metadata/api/operation_kind.rs`, `rust/crates/server/src/metadata/api/service.rs`, `rust/crates/server/src/query/runner/test_support.rs`

```
rust/crates/server/src/metadata/api.rs             |   8 +-
 rust/crates/server/src/metadata/api/handlers.rs    | 605 ++++++++++++++++++++-
 .../server/src/metadata/api/operation_kind.rs      |   6 +
 rust/crates/server/src/metadata/api/service.rs     |  30 -
 .../crates/server/src/query/runner/test_support.rs |   3 +-
 5 files changed, 613 insertions(+), 39 deletions(-)
```

Scope of this batch is `git log --oneline origin/main..HEAD` measured on the tip under gate, not the
whole batch history: 8 commits and 5 `.rs` files (`metadata/api.rs`, `metadata/api/handlers.rs`,
`metadata/api/operation_kind.rs`, `metadata/api/service.rs`, `query/runner/test_support.rs`). The
`routes/json_charset.rs` seam correction, the `rest_app/ai_generate_text.rs` 403 leg and the auth
registration census are NOT listed here because they are already contained in `origin/main` and are
recorded in the batch AS verdict (`rust/parity/batch-as/gate-2026-12-04-round1/GATE-AS-VERDICT.md:23`).

1. `6ed6aa31` (feature/meta-converge-2, folded as `1b3b4a1d`) - the product code in this batch: six public
   auth GraphQL roots stopped being stubs. `git diff` on `metadata/api/service.rs` removes exactly these
   `STUB_ROOTS` entries and no others (measured by `comm` over the sorted `name:` sets:
   `emailPasswordResetLink`, `resendEmailVerificationToken`, `signUp`, `updatePasswordViaResetToken`,
   `validatePasswordResetToken`, `verifyEmailAndGetLoginToken`; 349 entries before, 343 after, 0 added).
   Each now has a field constant and a dispatch in `metadata/api/handlers.rs:1380-1385`
   (`SIGN_UP_FIELD`, `EMAIL_PASSWORD_RESET_LINK_FIELD`, `VALIDATE_PASSWORD_RESET_TOKEN_FIELD`,
   `UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD`, `RESEND_EMAIL_VERIFICATION_TOKEN_FIELD`, and
   `VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD`), plus `metadata/api.rs` and `operation_kind.rs` wiring.
   Legs in the tracked proof: `emailPasswordResetLink(email: "not-an-email")` at `:7072`,
   `validatePasswordResetToken(passwordResetToken: "dead-parity-token")` at `:7138`,
   `updatePasswordViaResetToken(...)` at `:7201`, `resendEmailVerificationToken` with and without an
   origin at `:7250`/`:7265`, `verifyEmailAndGetLoginToken` at `:7317`, `signUp` bad-email and
   short-password legs at `:7367`/`:7381`. Reference-side envelope captured in
   `rust/parity/auth-roots-at-2026-12-04/reference-auth-envelope.txt`; the module-suite leg is
   `module-suite-metadata-api.log` (406 lines) and the flip run is `flip-auth-roots.log`.
2. `2dcecbd6` - `query/runner/test_support.rs::test_config` read a hardcoded `redis://127.0.0.1:6397`
   instead of the `TEST_REDIS_URL` the harness exports, so 16 tests connected to a port the canonical
   harness never binds (`git log -S6397` over `rust/tools/test-workspace.sh` is empty) and were green only
   while an unrelated host redis held 6397. No assertion, filter or test was weakened, moved or ignored.
3. `fa5df581` - the same bug class in a second fixture: `metadata/api/handlers.rs::auth_config` read
   `NUDGE_TEST_REDIS_URL`, a name neither `rust/tools/test-workspace.sh` nor CI exports (the harness exports
   exactly `TEST_REDIS_URL`, `TEST_METADATA_REDIS_URL`, `NUDGE_TEST_DATABASE_URL`, `NUDGE_REQUIRE_REDIS_TESTS`
   at `test-workspace.sh:186-189`), so it always fell through to `redis://127.0.0.1:6380` where no listener
   exists. That is gate AT attempt 5's only failure: `sign_in_and_login_token_exchange_round_trip_through_the_public_dispatch`
   panicked at `handlers.rs:6299` with `Connection refused (os error 61)` returned as `INTERNAL_SERVER_ERROR`
   from the rate-limit bucket in `auth/account_tokens.rs`, while every database stamp read clean.
   `AGENTS.md` gains the rule that reading a variable the harness never exports is the same bug as hardcoding
   the port, and how to tell an `(os error 61)` environment event from a code verdict.
   The change was verified against a private redis on a port nothing else owns: with `TEST_METADATA_REDIS_URL`
   pointed at a dead port the same test still fails with the same refusal (`CONTROL_A_RC=101`), which proves
   the fixture reads the variable and the edit is not a no-op; against the live private instance it passes
   (`LIVE_B_RC=0`). Raw capture: `/tmp/at5-verify.out`.
4. `9ca365c4` - `rust/tools/gate-batch.sh` called `/usr/bin/kill`, which does not exist on this host, with
   stderr discarded; the failed kill left the database watcher alive as an orphan that kept writing
   `DB_TRANSITION` lines into a chain log whose run had already finished. It uses the shell builtin now and
   the watcher exits when its parent dies. This changes the instrument, not the product.
5. Fold evidence for `1b3b4a1d`: `git merge-tree --write-tree` against `fa5df581` returned rc 0 with 0
   CONFLICT, and the written tree `d2ccec4f` was censused rather than trusted - the fixture line from
   component 3 survives at `handlers.rs:6324`, the `AGENTS.md` bullet survives, `rust/UI_PARITY.md` still has
   exactly one `<!-- BEGIN GENERATED api-surface-diff -->` and one `<!-- END ... -->` marker line (the count
   of 3 for a substring search comes from prose mentions at `:9346` and `:11966`), the lane's 66 new
   `UI_PARITY.md` lines land at ~12289 which is outside the generated block so the next differ run cannot
   clobber them, and `rust/tools/gate-batch.sh` in the merged tree is byte-identical to HEAD - the lane did
   not modify the gate.

## Open after this batch

- The 35 `route-extra` rows are unblocked by component 1 and are the next work: with six real roots in place,
  `auth-transport-2` (`origin` tip `4d3b73a4`, local `5c570f71` 18 ahead) drops the REST registrations in
  `rust/crates/server/src/auth/routes.rs:21-32` behind them and owes a two-sided capture of the port's answer
  against the reference's 404 before the rows can close.
- `verifyWorkspaceInvitation`/`resendWorkspaceInvitation` are still in `STUB_ROOTS` (measured: the name still
  has one `service.rs` reference and no handler const). `rust/parity/auth-transport-2/REGISTER-DROP-CENSUS-2026-12-04.md`
  carries the per-root real/STUB status for the rest.
- Measured but not yet decided against the reference: on this tip a metadata-redis outage makes
  `getAuthTokensFromLoginToken` answer `INTERNAL_SERVER_ERROR` / `"An error occurred."` from the rate-limit
  bucket instead of serving the exchange (the panic text and payload are in `/tmp/at5-verify.out`). Whether the
  reference degrades open when its redis is down is an uncaptured question, so this is an open task, not a
  parity claim: it needs a two-sided capture with the reference's redis stopped before the behaviour is called
  right or wrong.
- The `ui-parity` fold is held. Its local branch tip `50716153` is not on `origin` (`git ls-remote
  refs/heads/feature/ui-parity` returns nothing) and its worktree carries 37 uncommitted paths including
  `rust/crates/front-app/src/side_panel.rs`; that tip would delete main's side-panel overlay helpers and their
  pin, so it cannot be folded until the lane commits the restore.
