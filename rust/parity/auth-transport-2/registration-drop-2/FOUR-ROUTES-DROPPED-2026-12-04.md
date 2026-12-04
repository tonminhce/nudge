# Four `/auth` REST registrations dropped onto their metadata roots

Lane: `feature/auth-transport-2`. Scope: the registration drop only (`auth/routes.rs`,
`auth/account_tokens.rs`), per the ownership split — the harness/e2e leg migration, `auth-e2e.sh`,
`e2e/*.inc.sh` and the block-reason table belong to `feature/auth-harness-legs`.

## What this diff removes

`rust/crates/server/src/auth/account_tokens.rs`, `pub fn router()` (was `:56`-`:91`, now `:56`-`:75`):

| path | old registration | handler kept | metadata carrier |
| --- | --- | --- | --- |
| `/auth/resend-email-verification-token` | `:59` | `account_tokens.rs:649` → now `:633` | `handlers.rs:1456` dispatch → `handlers.rs:1968` → `crate::auth::account_tokens::resend_email_verification_token` |
| `/auth/email-password-reset-link` | `:63` | `account_tokens.rs:851` → now `:835` | `handlers.rs:1447` dispatch → `handlers.rs:1903` |
| `/auth/validate-password-reset-token` | `:67` | `account_tokens.rs:941` → now `:925` | `handlers.rs:1450` dispatch → `handlers.rs:1927` |
| `/auth/update-password-via-reset-token` | `:71` | `account_tokens.rs:974` → now `:958` | `handlers.rs:1453` dispatch → `handlers.rs:1946` |

The handlers stay `pub(crate)` because the metadata plane calls the axum handler directly
(`handlers.rs:1916` passes `axum::extract::State(state.clone())` and `axum::Json(input)`), so no
code was deleted and nothing became dead. Each root already has its own metadata db_test:
`the_auth_root_email_password_reset_link_answers_the_reference_success_constant` (`handlers.rs:7057`),
`..._validate_password_reset_token_refuses_a_dead_token` (`:7123`),
`..._update_password_via_reset_token_refuses_a_dead_token` (`:7186`),
`..._resend_email_verification_token_refuses_before_the_mailer` (`:7235`).

## Why these four and not the others

- None of the six roots is in `STUB_ROOTS` any more: `grep -n` for `signUp`,
  `verifyEmailAndGetLoginToken`, `emailPasswordResetLink`, `validatePasswordResetToken`,
  `updatePasswordViaResetToken`, `resendEmailVerificationToken` in
  `rust/crates/server/src/metadata/api/service.rs` returns 0 hits on this tip.
- Zero product callers. The frontend calls these flows as GraphQL documents, and the retired
  transports are pinned that way already: `front-app/src/pages/onboarding.rs:1292`-`:1301` asserts
  the onboarding product region contains none of the three reset/verify paths, and
  `front-app/src/auth.rs:603`-`:606` asserts the reset-link path is not in the auth product region.
- The paths are not in the CI harness. `grep -rln "email-flow-e2e" .github rust/tools` returns
  nothing; `.github/workflows/ci.yml` is the only tracked file naming `auth-e2e.sh`, and no harness
  leg names these four paths (`auth-e2e.sh` and `e2e/*.inc.sh` were moved onto the roots in
  `14296211`).

## Two-sided capture

`port-post-drop-2026-12-04.tsv` — reference `:3001` and the post-drop lane build on `:3067`, both
GET and POST with an empty JSON body, nothing sent to the reference that could mutate it. All four
paths now answer the port's `404` envelope, and the message field is the same string the reference
emits for the same path (`{"message":"Cannot POST /auth/<path>","error":"Not Found","statusCode":404}`).
Three controls in the same file still answer their pre-drop statuses (`/auth/verify-email` 422,
`/auth/sign-out` 200, `/auth/workspace-invitations` 401), so the drop is confined to four routes.

## Pin

`the_reset_and_verification_flows_keep_only_their_metadata_carrier`
(`rust/crates/server/src/auth/account_tokens.rs:2032`) — for each of the four paths it asserts the
path is absent from the router slice, that the `pub(crate)` handler still exists, and that
`metadata/api/handlers.rs` still calls it, so the pin fails both if a route comes back and if the
carrier is removed under it. The sibling pin
`the_invite_hash_flows_are_routed_on_the_metadata_plane_only` (`:2021`) had its registration count
moved `9` → `5` because the router it measures changed; it is a shape guard, not an expectation about
the four dropped paths.

`flip-account-tokens-2026-12-04.log` — re-adding the `email-password-reset-link` block made exactly
two tests fail, both of them these pins (`test result: FAILED. 20 passed; 2 failed`), and the file
restored byte-identical.

## Ledger movement (derived, not measured)

The block spliced by `c3d05d9b` (run `2026-12-04-dec54aa3-seeded`, header at `rust/UI_PARITY.md:6952`)
reads **50 rows / 46 groups** with `route-extra` = 35. That measure is of `dec54aa3`, so all 35 rows
still have their registration upstream. Cross-referencing the block against the 40 live registrations
on my merged tip: **5 of the 35 rows have no registration left in this tree** — `/auth/check-user`
(`routes.rs`, dropped in `587fc96e`) and the four paths here (`UI_PARITY.md:6991`-`:6994`, anchors
`account_tokens.rs:59`/`:63`/`:67`/`:71`).

Derived expectation for the next canonical run: `route-extra` 35 → 30, total rows 50 → 45, and each
dropped path is a single-row group so groups 46 → 41. **This is arithmetic on my diff, not a
measurement** — `sh rust/tools/measure-batch-ledger.sh` was not run from this lane (one writer at a
time on `nudge_ui_parity`, and the runner owns 3027/3021). If the run lands elsewhere, that
difference is the finding.

Registration census with one instrument (`/tmp/regcount.py`, router slices of `auth/*.rs` only):
44 unique `/auth/` paths before the drops → 40 after. The gap between 40 registrations and 30 open
rows is because 10 of the 40 are paths the reference does route (SSO redirects/callbacks,
`/auth/apps/client-metadata.json`) and therefore are not `route-extra` rows at all.

## The other 30 rows, classified on the merged tip `fab6368e`

Census instrument: `rust/parity/auth-transport-2/dropcensus.py` over the 40 live `/auth`
registrations, cross-referenced with the 35 `route-extra` rows in the generated block. 5 of the 35
have no registration left in this tree (`/auth/check-user` plus these four); the remaining 30 are
blocked by a named upstream condition, not by this lane's caution:

| blocker | rows | paths (anchor) |
| --- | --- | --- |
| root still in `STUB_ROOTS` — a dropped route has no replacement | 24 | api-keys trio `routes.rs:28`-`:30`; nine `otp/**` `two_factor.rs:1845`-`:1853`; `sso/exchange-token` `sso.rs:135`; four `workspace-invitations/**` `account_tokens.rs:59`-`:74`; `impersonate`, `impersonation/tokens`, `workspace/activate`, `stop-impersonation` `workspace_lifecycle.rs:1577`-`:1581`; `login-token` `routes.rs:22`; `sign-out` `routes.rs:25`; `tokens` `routes.rs:23` |
| no metadata root in the instrument's ops map | 2 | `/auth/roles` `routes.rs:27`, `/auth/workspace` `workspace_lifecycle.rs:1577` |
| root exists but has no `dispatch_public` arm | 1 | `/auth/me` `routes.rs:26` (`currentUser`) |
| root is real, caller or transport gap | 3 | `/auth/sign-up` `routes.rs:21` (1 product caller); `/auth/verify-email` `account_tokens.rs:58` (`selection.rs:2566` selects `loginToken`, `workspaceUrls` only, so the onboarding page cannot read `workspace.id` from the root); `/auth/token` `routes.rs:24` (0 product callers, but it is the only issuer of the `CreationOrigin::RenewalBridge` session cookie and the metadata plane emits no `Set-Cookie`) |

Product-caller counts are the exact literals in the product regions of `front-app/src`,
`front-core/src`, `front-ui/src`: `/auth/token`, `/auth/tokens`, `/auth/sign-out`, `/auth/me` are
each **0**, so the cookie family is held for the missing `Set-Cookie` on the metadata plane, not for
a frontend dependency.

The 9 `ABSENT_FROM_OPS` paths that are *not* ledger rows (`/auth/google`, `/auth/microsoft`,
`/auth/oidc/**`, `/auth/saml/**`, `/auth/apps/client-metadata.json`) are routes the reference does
serve, so they are outside the 35 and must stay registered.

## Environment notes for the instrument owner

- Nothing here dropped or recreated a database: `nudge_ui_parity` was only read. Its connection
  census was 13 before and 9 after I stopped my own stale boot (`pid 4008`, `/tmp/nudge-target-auth-transport/debug/nudge-server`,
  port `:3047`, 8 established connections, started 20:42 local / 13:42Z). `:3047` is now free; that
  port was the one `auth-e2e.sh` was documented against in `rust/UI_PARITY.md:12424`-region prose, so
  the harness lane should re-bind if it is mid-leg.
- Two other lane servers are running against the canonical binary: `pid 3251` on `:3089` (6
  established) and `pid 56661` on `:3077` (0 established, up 1 day 16 h). Neither is mine; left alone.
- An ambient Postgres listens on `127.0.0.1:5455` and an ambient Redis on `127.0.0.1:6400`, neither
  of them `infra-db-1`. Not spawned by this lane in this session, recorded because the boot path can
  pick them up by an env file.
- The post-drop boot adopted `/tmp/nudge-server-ui-parity.env` through `nudge_app_secret_env` and
  printed `ENV_APP_SECRET_ADOPTED` — the fix from `e87bc36d` works from this lane.
