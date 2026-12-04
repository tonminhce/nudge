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

# Flip proof — the missing-credential contract (2026-12-04, second block)

Raw chain log: `/tmp/verify-chain.log` (`START 08:49:50`, `DONE 08:54:11`), per-leg full cargo output
retained as `/tmp/vc-NEIGHBOR_{REST,CORE,META}.log`, `/tmp/vc-FLIP1.log`, `/tmp/vc-FLIP2.log`,
`/tmp/vc-FLIP2_{REST,CORE,META,MIDDLEWARE}.log`, `/tmp/vc-GREEN.log`. Each leg is
`cargo test -j 2 -p nudge-server --lib <filter> -- --test-threads=4`, so the rc is cargo's, not a
pipeline's. Before the flips, all three neighbour pins passed on their own against my edited tree:
`NEIGHBOR_REST RC=0`, `NEIGHBOR_CORE RC=0`, `NEIGHBOR_META RC=0` (each
`test result: ok. 1 passed; 0 failed; … 2613 filtered out`).

## FLIP1 — delete the surface rename (what the brief assumed already held)

Flip applied: `missing_credential` collapsed to `Self::missing_authentication_token()` for every path,
i.e. the state where a credential-less `/auth/**` request answers the carrier's 403. Two of the seven
`auth::error` pins go red, `FLIP1 RC=101`:

```
thread 'auth::error::tests::only_the_auth_surface_renames_the_missing_credential_carrier' panicked at crates/server/src/auth/error.rs:195:9:
assertion `left == right` failed
  left: "FORBIDDEN_EXCEPTION"
 right: "UNAUTHENTICATED"

thread 'auth::error::tests::a_credential_less_auth_surface_request_answers_the_unauthenticated_leg' panicked at crates/server/src/auth/error.rs:167:9:
assertion `left == right` failed: rust/tools/e2e/rest.inc.sh and rust/tools/auth-e2e.sh expect 401 for a credential-less /auth request
  left: 403
 right: 401
test result: FAILED. 5 passed; 2 failed; 0 ignored; 0 measured; 2607 filtered out
```

The failure message names the constraint that fired (the suite's 401 expectation for `/auth`), and the
data-plane pins stayed green under the same flip — the rename is what the surface needs, and nothing
else. `403` cannot come back for `/auth/**` without redlining both pins.

## FLIP2 — the brief read literally: the shared carrier itself answers 401

Flip applied: `missing_authentication_token()` switched from `Self::forbidden(…)` to
`Self::unauthenticated(…)`, which is the edit the coordinator's sentence describes. It breaks the
reference contract on the planes that translate the same carrier, and that is the measurement for why
the fix lives in `missing_credential(path)` instead. Seven legs, every one red with `RC=101`:

```
auth::error::tests::a_credential_less_request_answers_the_reference_forbidden_leg            error.rs:156  left: 401  right: 403
auth::error::tests::a_credential_less_data_plane_request_keeps_the_reference_forbidden_leg   error.rs:186  left: 401  right: 403
auth::error::tests::the_missing_token_leg_is_the_only_forbidden_credential_answer             error.rs:249  assert failed: AuthError::missing_authentication_token().is_missing_authentication_token()
auth::error::tests::only_the_auth_surface_renames_the_missing_credential_carrier              error.rs:203  left: "UNAUTHENTICATED" right: "FORBIDDEN_EXCEPTION"
query::entry::rest::tests::a_credential_less_rest_request_is_the_reference_forbidden_exception    rest.rs:2663  left: 401  right: 403
query::entry::graphql::tests::the_core_credential_errors_carry_the_measured_reference_shape       graphql.rs:7080  left: String("Missing authentication token")  right: "Authentication required"
metadata::api::tests::the_credential_less_metadata_error_matches_the_reference_guard_payload       metadata/api.rs:1265
```

Summary lines: `FLIP2 RC=101` (`3 passed; 4 failed`), `FLIP2_REST RC=101`, `FLIP2_CORE RC=101`,
`FLIP2_META RC=101`, `FLIP2_MIDDLEWARE RC=101` (`auth::middleware::tests::a_credential_less_request_is_the_missing_authentication_token_guard`
at `middleware.rs:1362`, `left: 401 right: 403`). The last one matters most for ownership: the literal
flip makes three pins in files this lane may not edit (`query/entry/rest.rs`, `query/entry/graphql.rs`,
`metadata/api.rs`) fail, so the global change is not this lane's to make.

The metadata leg is the subtlest: it does not fail on the status but on the assembled extension —

```
left: Object {… "userFriendlyMessage": Object {"id": String("z+7x/s"), "message": String("You must be authenticated to perform this action.")} …}
right: Object {… "userFriendlyMessage": String("You must be authenticated to perform this action.") …}
```

so the `/metadata` writer chooses a different branch for the UNAUTHENTICATED carrier and would ship the
friendly message as an object where the reference ships a string. One carrier, four planes, three
different reference answers — that is why the rename is path-scoped.

## Restore

`cp /tmp/error-rs-pristine.rs crates/server/src/auth/error.rs`, then `git diff --stat` on the file shows
only this lane's intended `+` lines, and `GREEN RC=0` with
`test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 2607 filtered out`. The wider auth set
(`auth::error` + `auth::middleware`) is green in `/tmp/pins-run.log`:
`PINS_RC=0`, `33 passed; 0 failed; 0 ignored; 0 measured; 2581 filtered out`, `ENOSPC_HITS=0`.

