# `/auth/verify-email` registration drop — caller moved, route deleted, pinned (2026-12-04)

Lane: `feature/auth-transport-2`. Tree acted on: `61a50e2b` (my `26f8b749` + `bde2b2ec` merged
onto `origin/main` `0105f0ef`). Ledger label the coordinator is measuring: **43 rows / 43 api /
39 groups / measurementGaps=0** on `0105f0ef`, my block `rest/rest-route-extra` = **30 rows**.

## 1. What this closes

One ledger row: `rest | route-extra | rest-route-extra | reference cannot route /auth/verify-email
for any method the | port registers /auth/verify-email (post)` — anchored in the generated block at
`rust/UI_PARITY.md:6991`, registration site `crates/server/src/auth/account_tokens.rs:58`.

Deleted: the `.route("/auth/verify-email", post(verify_email_login_token))` registration.
Router now declares 4 paths in that file (the invitations quartet).

Not deleted: `verify_email_login_token` (`account_tokens.rs:515`). It is the body of the metadata
root — `metadata/api/handlers.rs:2032` calls it inside `verify_email_and_get_login_token`, reached
from the `dispatch_public` arm at `handlers.rs:1459`. Dropping the handler entry point (close step 3)
would delete the carrier. For this row the carrier **is** the handler, so step 3 reduces to "delete
the registration and the route string"; the `pub(crate)` visibility is load-bearing and `-D warnings`
keeps it honest.

## 2. The carriers the caller moved onto (merged-tip anchors)

| frontend leg | metadata root | dispatcher arm | body |
| --- | --- | --- | --- |
| `GetPublicWorkspaceDataByDomain` | public | `handlers.rs:1428` | `public_workspace_data` `handlers.rs:1516` |
| `VerifyEmailAndGetLoginToken` | public | `handlers.rs:1459` | `verify_email_and_get_login_token` → `account_tokens.rs:515` |
| `GetAuthTokensFromLoginToken` | public | `handlers.rs:1430` | `LOGIN_TOKEN_EXCHANGE_MUTATION` `pages/onboarding.rs:66` |

The page now runs the reference's own three-call sequence (`rust/UI_PARITY.md:9007`): public
workspace by origin → verify email → exchange login token. `workspace_id` comes from
`GetPublicWorkspaceDataByDomain.id`, which is why the flow does not need a `workspace` field on
`VerifyEmailAndGetLoginToken` (see §5).

## 3. Live proof on the metadata plane (`ve-e2e.txt`)

Boot: lane build on `:3067`, `nudge_ui_parity`, `ENV_APP_SECRET_ADOPTED=/tmp/nudge-server-ui-parity.env`,
`BOOT_READY=1`. Throwaway account seeded with the product's own `appToken` column set
(`("userId", type, value, "expiresAt", context)`, value = sha256 hex of the plain token, matching
`hash_token` at `account_tokens.rs:76`), then deleted. No token value is recorded here — lengths only.

```
user_rows_ve_probe_before=0            (1 leftover from a seeding bug, removed by the same run)
STEP0 getPublicWorkspaceDataByDomain id=9672d00b-…  matches_seeded_ws=yes errors=0
STEP1 verifyEmailAndGetLoginToken loginToken_len=468 error=
STEP2 getAuthTokensFromLoginToken accessToken_len=590 error=
STEP4 invalid_token_error=FORBIDDEN subCode=INVALID_TOKEN
PROBE /auth/verify-email          port_get=404 port_post=404 ref_get=404 ref_post=404
PROBE /auth/workspace-invitations port_get=401 port_post=401 ref_get=404 ref_post=404
CLEANUP deleted=ve-probe-…@nudge.test user_rows_ve_probe_after=0
```

`accessToken_len=590` reproduces the length the coordinator measured for `cdce8697`, so the verify
path lands on the same exchange as the sign-in path. The control row (`/auth/workspace-invitations`,
still registered → 401 from its auth guard vs the reference's 404) shows the 404 above is the router
answer, not the port's default for every `/auth` path.

## 4. Pins and their flip verdict

Pre-merge tree, full cycle (`at-ve-legs.log`):
`FRONT_FULL_RC=0 FMT_RC=0 FLIP_A_RC=101 RESTORE_A=byte_identical RESTORE_A_RC=0 FLIP_B_RC=101
RESTORE_B=byte_identical RESTORE_B_RC=0 CLIPPY_RC=0`.

* flip A re-registers the path in `account_tokens.rs` → exactly
  `the_invite_hash_flows_are_routed_on_the_metadata_plane_only` and
  `the_reset_and_verification_flows_keep_only_their_metadata_carrier` go 101.
* flip B restores the REST constant/POST helper in `pages/onboarding.rs` → exactly
  `the_email_verification_codes_render_the_reference_user_friendly_copy` and
  `the_redirect_targets_match_the_reference_routes` go 101 (11 passed / 2 failed), green again at 13
  passed after byte-identical restore.

Merged tree (`at-merged2.log`): `SERVER_RC=0 FRONT_RC=0 FMT_RC=0 BUILD_RC=0 WASM_CLIPPY_RC=0`.

After merging the AV tip `20ec9439` (merge commit `36ff0c56`) the six legs were re-run
(`legs-av-merged.txt`): `SERVER_RC=0` (189 passed / 0 failed / 2482 filtered out), `FRONT_RC=0`
(523 passed / 0 failed / 1 pre-existing ignore), `FMT_RC=0`, `CLIPPY_RC=0` (`nudge-server
--all-targets -D warnings`), `BUILD_RC=0`, `WASM_CLIPPY_RC=0`, and 0 `^error` lines in the log. The
merge touched no file under `crates/server/src/auth/` and neither `front-app/src/auth.rs` nor
`pages/onboarding.rs` (`main-delta-since-0105f0ef.txt`, 93 files), and the post-merge symbol check
(`post-merge-symbols.txt`) shows 4 registrations in `account_tokens.rs`, both pin names present,
`VERIFY_EMAIL_REST_PATH` gone, and `auth/verify-email` surviving only as the two retired-path pin
literals.

## 5. Correction to the routing ask I filed earlier

I asked you to route "adding `workspace` to `VerifyEmailAndGetLoginToken` around
`metadata/api/selection.rs:2566`". Withdraw that — it is not needed by this close and it would add a
field the reference does not declare. Evidence: the reference's `VerifyEmailAndGetLoginToken` carries
`loginToken: AuthToken!` + `workspaceUrls: WorkspaceUrls!` (my read-only capture
`reference-shapes.txt`), the port's handler already returns a `workspace` node the frontend never
selects (`account_tokens.rs:560`), and the live leg above resolves the workspace from
`GetPublicWorkspaceDataByDomain.id` exactly as `UI_PARITY.md:9007` says the reference page does.
Nothing in `metadata/api/**` was edited for this row.

## 6. Census, both sides, with the instrument's own definitions

Registrations (`\.route\(\s*"/auth…`, multi-line aware, `regcount-before.txt` / `regcount-after.txt`):

| file | before | after |
| --- | --- | --- |
| `account_tokens.rs` | 5 | 4 |
| `routes.rs` | 11 | 11 |
| `sso.rs` | 10 | 10 |
| `two_factor.rs` | 9 | 9 |
| `workspace_lifecycle.rs` | 5 | 5 |
| **total** | **40** | **39** |

Both numbers come from git objects (`git show 26f8b749^:…` vs the tip), not from arithmetic. The
`FRONTEND-MIGRATION-PLAN.md:200` grep (`'\.route("/auth/[^"]*"'`, single-line only) reads 33 here
because the invitation and SSO mounts put the path on the next line, and the differ's 30 rows are
below 39 because of its own exclusions (`api-surface-diff.py:5641` `known_extra` impersonate trio,
`:2212` colon-route normalisation, `:2239` catch-all mounts) — treat 39/33/30 as three different
instruments, not as a discrepancy to reconcile by hand.

Callers of the dropped path, after the move (`ve-census.txt`):

* product code: **0**. `front-app` has exactly one `/auth/**` literal left, `auth.rs:387
  "/auth/sign-up"`.
* CI-invoked harness: **0**. `tools/auth-e2e.sh:84` already posts the `verifyEmailAndGetLoginToken`
  metadata mutation, and `tools/e2e/account-tokens.inc.sh` (sourced by `auth-e2e.sh:358`) contains no
  `/auth/verify-email` literal — the four `:92/:105/:117/:121` legs listed in `UI_PARITY.md:12667`
  are stale table text, they call `md_verify_email`.
* still naming the path, none of it executed by CI or by `measure-batch-ledger.sh` (grep for an
  invoker returns nothing): `tools/email-flow-e2e.py:136`, `tools/build-rest-route-artifact.py:35`,
  `:63`, `:64`. `TOOLS.md:168` requires `REST_ROUTE_ROOTS` to stay aligned with the registrations, so
  `:63` needs a deletion in the same batch as the tooling owner's move — `rust/tools/**` is not mine.
* docs: `RULES.md:42`, `FEATURE-PARITY.md:721/:746/:2171/:3484`. Flagging, not editing.

## 7. Ledger effect — DERIVED, not measured

One `route-extra` registration deleted → my block 30 → **29** rows, total 43 → **42**, groups 39 →
**38**, gaps 0. This is arithmetic on the differ's harvest rule (rows are harvested from `.route(`
literals), not a measurement: I did not run `measure-batch-ledger.sh` while gate AV was in flight.
Please re-measure on the pushed tip and treat any difference from 42/38 as the finding.

## 8. Ownership deviation to record

`crates/front-app/src/pages/onboarding.rs` was edited in `bde2b2ec` before your "coordinate the move
with me instead of editing it" message arrived. `main` touched neither of my two files, so the
frontend change is isolated in that one commit and `git revert bde2b2ec` is clean if you want the UI
lane to own it — but reverting it while keeping `26f8b749` leaves the page posting a path the router
no longer declares, so the two travel together in either direction.
