# Task #204 — handoff (app-billing → whoever owns `rust/crates/server/src/routes/mod.rs`)

`git diff main -- rust/crates/server/src/routes/mod.rs` is empty on this branch, and so is
`git diff $(git merge-base main HEAD) HEAD -- rust/crates/server/src/routes/mod.rs`: the lane
made no edit to the contested registration file, so nothing here has to be replayed by hand.

## Where the routes are mounted

The subsystem router is merged inside the discovery router, which `routes/mod.rs:74` already
merges, so the mount point and the middleware layering are the ones a `routes/mod.rs` merge
would give:

- `rust/crates/server/src/routes/discovery/mod.rs:54` — `.merge(crate::app_billing::routes())`
  (last line of `pub fn routes() -> Router<AppState>`, after the
  `/.well-known/oauth-protected-resource/mcp` route)
- `rust/crates/server/src/app_billing/mod.rs:34` — `routes()` declares exactly two routes:
  `/app/billing/credits` (`any`) and `/app/billing/charge` (`any`); each handler rejects the
  wrong method with the Express route-miss body, which is why the method mismatch answers 404
  with `Cannot {METHOD} {path}` rather than 405.
- `rust/crates/server/src/lib.rs:3` — `mod app_billing;` (crate module list, not a
  registration file).

`API_PREFIXES` at `rust/crates/server/src/routes/mod.rs:30` already contains `"/app"`, so the
auth/prefix gate needs no entry. Confirmed by the captures in this directory: `/app/billing`
and the undeclared-method legs reach `not_found_fallback`
(`rust/crates/server/src/routes/mod.rs:103-121`) and answer the reference body.

If the integrator prefers the registration in `routes/mod.rs` anyway, the equivalent hunk is:

```rust
// rust/crates/server/src/routes/mod.rs:74, replacing the discovery merge line order
        .merge(discovery::routes())
        .merge(crate::app_billing::routes())
```

Landing that line requires deleting `rust/crates/server/src/routes/discovery/mod.rs:54` in the
same commit — merging the router twice makes axum panic on the duplicate path.

## New dependencies

None. `Cargo.toml` is untouched; the throttle reuses `crate::throttler`
(`try_consume_token_buckets`, `bucket_configs_json`, `throttled_cache_key`, `TokenBucketConfig`)
and the error bodies reuse `crate::routes::discovery::json_response` plus
`nest_not_found`.

## Test infrastructure added

62 test functions ship with the module: `charge.rs` 22, `credits.rs` 20, `mod.rs` 13,
`throttle.rs` 7. All 62 pass in `cargo test -p nudge-server --lib app_billing` (the run reports
`62 passed; 0 failed; 2178 filtered out`, so the count is the module's own, not a filter artifact).

`rust/crates/server/src/app_billing/test_support.rs` (`#[cfg(test)]` only) opens its own
`AppState`. DB legs are gated on `NUDGE_TEST_DATABASE_URL` and take
`crate::query::runner::test_support::DB_TEST_LOCK`; redis legs are gated on `TEST_REDIS_URL`
with `TEST_METADATA_REDIS_URL` as the fallback. It creates no databases and drops nothing —
`seeded_workspace` owns the fixture rows, and the throttle tests delete only the bucket keys
they seed (`app-billing-*` keys under the `throttled:` prefix).

## What the integrator still owes for #204 (open rows, not blockers to landing this branch)

1. A writable reference (or a reference workspace with an installed application) to capture
   the `200` credits body, the `204` charge answer, the `96`-byte principal refusal and the
   `109`-byte application-binding refusal on the reference side. See LEDGER.md for which rows
   that unblocks.
2. The ledger section in `rust/FEATURE-PARITY.md` — this lane does not edit that file.
   Suggested heading: `### /app/billing (task #204)` with the rows from LEDGER.md.
