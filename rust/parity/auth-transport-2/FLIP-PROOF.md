# Flip proof — invite-hash transport fold (lane feature/auth-transport-2)

Method: apply the parity-breaking edit the pin is supposed to refuse, run only that pin, record the
rc and the panic line, then restore the file from git and re-run. A pin that is green both ways
proves nothing, so the red rc is the artifact. Raw log: `/tmp/flip-auth.log`
(`BASE_SHA=25f9d71c…` lineage, `FLIP_DONE=2026-12-04T08:07:30Z`, `TREE_DIRTY=0`).

## Server pin — `auth::account_tokens::tests::the_invite_hash_flows_are_routed_on_the_metadata_plane_only`

Flip applied: re-inserted `.route("/auth/workspace-invite-hash-valid", axum::routing::get(|| async { "" }))`
as the first line of `router()`, i.e. the exact registration the fold deleted.

```
thread 'auth::account_tokens::tests::the_invite_hash_flows_are_routed_on_the_metadata_plane_only' panicked at crates/server/src/auth/account_tokens.rs:2043:9:
assertion failed: !router.contains("/auth/workspace-invite-hash-valid")
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2603 filtered out; finished in 0.00s
SERVER_FLIP_RC=101
```

Restore: `git checkout -- rust/crates/server/src/auth/account_tokens.rs`, `SERVER_RESTORED_DIRTY=0`.

```
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2603 filtered out; finished in 0.00s
SERVER_RESTORE_RC=0
```

The panic names the constraint that fired (the route literal must not appear inside `router()`), not
a compile or harness accident. The pin also asserts `router()` holds exactly 9 `.route(` calls, so a
replacement registration under a different path would also fail.

## Frontend pin — `pages::onboarding::tests::the_redirect_targets_match_the_reference_routes`

Flip applied: re-added `pub const WORKSPACE_FROM_INVITE_REST_PATH: &str = "/auth/workspace-from-invite-hash";`
above the first `#[cfg(test)]` boundary (`onboarding.rs:919`), i.e. the REST constant the fold removed.

```
thread 'pages::onboarding::tests::the_redirect_targets_match_the_reference_routes' panicked at crates/front-app/src/pages/onboarding.rs:1179:9:
assertion failed: !product.contains("WORKSPACE_FROM_INVITE_REST_PATH")
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 493 filtered out; finished in 0.00s
FRONT_FLIP_RC=101
```

Restore: `git checkout -- rust/crates/front-app/src/pages/onboarding.rs`, `FRONT_RESTORED_DIRTY=0`.

```
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 493 filtered out; finished in 0.00s
FRONT_RESTORE_RC=0
```

## Why `product` is sliced

The first run of this pin was red for a reason that is not a parity signal: `include_str!` reads the
whole file, so a negated `contains` on a literal matches the assertion text itself. The pin therefore
slices up to the first `#[cfg(test)]`, which is the same boundary `rust/tools/api-surface-diff.py:6458`
uses when it harvests `.route()` registrations — so a negated literal inside a test module cannot
recreate a ledger row.
