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


---

## 4. The invite operation label (`GetWorkspaceFromInviteHash`)

The SPA reached `/welcome` on a valid invite hash even though `POST /metadata` answered `200` with the
workspace node. The accessor was not at fault: `execute_data` → `into_data` (front-core
`client.rs:274` → `:135`) unwraps `data` and turns a non-empty `errors` array into `Err`, and the page's
`Ok(data) if workspace_exists(...)` guard reads `data["findWorkspaceFromInviteHash"]` correctly.

The request itself was rejected before resolution. The page labelled the call
`FindWorkspaceFromInviteHash` while its document declared `query findWorkspaceFromInviteHash`, and the
metadata plane honours `operationName` strictly:

```
label FindWorkspaceFromInviteHash  ->  {"errors":[{"message":"Unknown operation named \"FindWorkspaceFromInviteHash\".","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}
label GetWorkspaceFromInviteHash   ->  {"data":{"findWorkspaceFromInviteHash":{"id":"94442198-…","displayName":"Invite Test"}}}
```

So `into_data` produced `Err`, the page took its `Err(message)` arm and navigated to `INVALID_LINK_TARGET`.
Both the document and the label now read `GetWorkspaceFromInviteHash`, which is the reference's own name for
the document (`twenty-front/src/modules/workspace/graphql/queries/getWorkspaceFromInviteHash.ts:4`). The
three wire legs behind this are tracked in `invite-operation-label-2026-12-04.json` with the invite hash
replaced by its sha256 prefix `4195c98dc1dc`.

Pin: `every_metadata_label_names_an_operation_its_document_declares`
(`front-app/src/pages/onboarding.rs:1210`; the deciding assert is at `:1218`). It derives the declared operation name out of the document
string and compares it with the label constant, so it fails on either side drifting, and it keeps the
reference-name equality and the two other literal labels in the file honest.

```
green   test result: ok. 1 passed; 502 filtered out                      RESTORE_RC=0
flip    query GetWorkspaceFromInviteHash -> findWorkspaceFromInviteHash
        panicked at crates/front-app/src/pages/onboarding.rs:1191:9   (that line is :1218 on the current tip)
        assertion `left == right` failed, left: "findWorkspaceFromInviteHash"
        test result: FAILED. 0 passed; 1 failed; 502 filtered out         FLIP_RC=101
restore test result: ok. 1 passed; 502 filtered out                       RESTORE_RC=0
```

`cargo test -p nudge-front-app --bin nudge-front-app …` is the invocation: the crate is bin-only
(`front-app/Cargo.toml:9` declares `[[bin]]`, no `[lib]`), so `-p nudge-front-app --lib` exits 101 with
`no library targets found` and a `-p nudge-server` filter compiles the server and matches **0** tests, which
reads green without running anything.

## 5. The `pub(crate)` visibility grant (no pin — behaviour-preserving by construction)

16 `async fn` → `pub(crate) async fn` in `auth/account_tokens.rs` (`:287`, `:303`, `:532`, `:649`, `:851`,
`:941`, `:974`, `:1267`, `:1497`, `:1528`, `:1550`, `:1598`, `:1623`) and `auth/workspace_lifecycle.rs`
(`:1015`, `:1238`, `:1496`). The first clippy run answered 13 `private_interfaces` errors: a `pub(crate)`
function whose argument or return type is a module-private struct leaks it, so 11 input/output structs and
their 19 fields also went from private to `pub(crate)`
(`EmailVerificationTokenRow` (`:240`), `AppTokenRow` (`:250`), `VerifyEmailInput` (`:525`),
`ResendEmailVerificationTokenInput` (`:590`), `EmailPasswordResetLinkInput` (`:732`),
`ValidatePasswordResetTokenInput` (`:917`), `UpdatePasswordViaResetTokenInput` (`:969`),
`SendInvitationsInput` (`:1094`), `AppTokenIdInput` (`:1102`), `AcceptInvitationInput` (`:1108`),
`InvitationOutcome` (`:1226`), `InvitationSender` (`:1230`). `AppTokenRow` was the third run's single
remaining leak (`InvitationOutcome::row`), and both row types already had `pub` fields, so no field of
theirs needed widening.
No body, signature, query, error or transaction was touched — the diff is keyword-only, and the existing
auth suite is the behaviour proof.

## 6. The toast hand-off (`a_stashed_toast_survives_the_redirect_to_the_auth_page`)

The pin's deciding guard is the call-site census at `pages/onboarding.rs:1248`
(`one writer plus the workspace-not-found and error arms`): the product slice — everything before the
`#[cfg(test)]` boundary at `:947` — must contain `stash_toast` exactly three times, the writer plus the
two `InvitePage` error arms. A call that vanishes from either arm is invisible to a browser check (the
toast still renders in the pre-unmount frame) but loses the message after `navigate`, so the count is the
leg that carries the fix.

    FLIP: delete `stash_toast(&message, ToastTone::Error);` from the `Err(message)` arm (`:921`)
    cargo test -p nudge-front-app --bin nudge-front-app toast -j 2
      FLIP_RC=101
      pages::onboarding::tests::a_stashed_toast_survives_the_redirect_to_the_auth_page ... FAILED
      panicked at crates/front-app/src/pages/onboarding.rs:1248:9:
      assertion `left == right` failed: one writer plus the workspace-not-found and error arms
      test result: FAILED. 0 passed; 1 failed; 0 ignored; 503 filtered out

The failure names the pin and points at the count line, so the flip is decisive rather than an ordering
artefact.

    RESTORE: call back in place
      FMT_RC=0
      cargo test -p nudge-front-app --bin nudge-front-app toast -j 2  -> 1 passed; 0 failed
      cargo test -p nudge-front-app --bin nudge-front-app            -> FRONT_RC=0, 503 passed; 0 failed; 1 ignored

An earlier attempt at this flip removed the `Err`-arm call and duplicated the `Ok(_)`-arm one, which kept
the count at three. That cycle was discarded (the pin would have stayed green on broken product code) and
replaced by the single-line deletion above.

## 7. The account-status migration (`the_account_status_probe_reads_the_metadata_plane_and_labels_its_own_operation`)

`pages/onboarding.rs` already carries the label pin for its own file; `auth.rs` had none, so the
`checkUserExists` move ships with one. Four product-slice guards: no `"/auth/check-user"` literal, exactly
one `query CheckUserExists` declaration, exactly one `.operation_name("CheckUserExists")` label, and exactly
one `response["checkUserExists"]["exists"]` accessor.

    FLIP: label -> "CheckUserExist" (the document still declares CheckUserExists)
    cargo test -p nudge-front-app --bin nudge-front-app the_account_status_probe -j 2
      FLIP_RC=101
      auth::tests::the_account_status_probe_reads_the_metadata_plane_and_labels_its_own_operation ... FAILED
      panicked at crates/front-app/src/auth.rs:579:9:
      assertion `left == right` failed: the label sent matches the operation the document declares
      test result: FAILED. 0 passed; 1 failed; 506 filtered out

    RESTORE: label back
      FMT_RC=0
      cargo test -p nudge-front-app --bin nudge-front-app            -> FRONT_RC=0, 506 passed; 0 failed; 1 ignored
      cargo clippy -j 2 -p nudge-front-app --target wasm32-unknown-unknown --all-targets -- -D warnings -> 0

The flip lands on the label leg rather than the accessor leg, which is the point: this is the exact defect
that put the invite page on `/welcome`, so the pin is written to fail on it.

**Both-side wire evidence before the move.** `query CheckUserExists($email: String!) { checkUserExists(email:
$email) { exists availableWorkspacesCount isEmailVerified } }` answers byte-identically on the port
(`:3067`) and the read-only reference (`:3001`): a known address returns
`{"data":{"checkUserExists":{"exists":true,"availableWorkspacesCount":1,"isEmailVerified":false}}}` and an
unknown one `{"exists":false,"availableWorkspacesCount":0,"isEmailVerified":false}`. The REST route was left
registered — `POST /auth/check-user` still answers `{"exists":true}` `200` on this lane tip — because the
registrations drop only after the last of the six remaining paths moves.
