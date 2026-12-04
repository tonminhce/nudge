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

The generated block still in `rust/UI_PARITY.md` was produced by run
`2026-12-04-70786dae-seeded` (header `Rows: **55** … **44 groups**`, `:6952`) and predates both
drops. Inside it, `grep -c "| rest | route-extra |"` = 35 rows, all 35 anchored in
`crates/server/src/auth/**` (11 at `auth/routes.rs`, 9 at `auth/account_tokens.rs`, 15 in
`two_factor.rs`/`sso.rs`/`workspace_lifecycle.rs`). The rows naming the paths this diff drops are
`:6991`, `:6992`, `:6993`, `:6994` (anchors `account_tokens.rs:59`/`:63`/`:67`/`:71`), plus `:6999`
for the earlier `/auth/check-user` drop.

Derived expectation for the next instrument run: route-extra 35 → 30, total rows 55 → 50, groups
44 → 39 (each of the five rows is single-row and single-path, so it collapses with its group).
**This is arithmetic on my diff, not a measurement** — `sh rust/tools/measure-batch-ledger.sh` has
not been re-run since the drop, and if the run lands elsewhere that difference is the finding.

Registration census with the same instrument before/after (`/tmp/regcount.py`, router slices only,
`auth/*.rs`): 44 unique `/auth/` paths → 40. The gap between 44 registrations and 35 rows is the
differ's per-path grouping, so only the instrument can state the row count.

## What is still open after this diff

1. `rust/tools/email-flow-e2e.py:143` `:162` `:181` `:189` `:191` still POST the four dropped paths.
   The script is tracked, invoked by nothing in CI, and its `check()` records `FAIL` lines rather
   than passing silently, so it now fails loudly instead of measuring a transport that no longer
   exists. Migrating those five legs belongs to `feature/auth-harness-legs`.
2. `rust/tools/build-rest-route-artifact.py:65`-`:68` maps the four dropped paths to their root
   names; five of its entries are now dead. Owner: the instrument.
3. Prose in `rust/UI_PARITY.md` outside the generated block cites the old anchors and needs the
   next pass by its owner: `:11839` (`auth/account_tokens.rs:58-87`), `:11894`
   (`/auth/resend-email-verification-token` at `:59`), `:11895`, `:10237`
   (`auth/account_tokens.rs:58-95`, 7 rows), `:11528`.
4. Held paths, unchanged by this diff: `/auth/tokens`, `/auth/token`, `/auth/sign-out`
   (session-cookie transport — `response_with_cookies` at `routes.rs:38`, issuing at `:108`/`:131`,
   clearing at `:163`; the metadata plane emits no `Set-Cookie`); `/auth/verify-email`
   (`selection.rs:4566`/`:5173` carrier shape); `/auth/sign-up` (`handlers.rs:1380` region vs
   `auth/service.rs:128`); the invitations family
   (`account_tokens.rs:58`-`:74`) and `/auth/workspace-invitations/{resend,delete,accept}` —
   `verifyWorkspaceInvitation` has 0 occurrences anywhere in `crates/server/src`, so its REST path
   still has no carrier at all, and `resendWorkspaceInvitation` remains a stub
   (`metadata/api/service.rs:13553` at the pre-roots tip).
5. 15 rows sit in `two_factor.rs:1845`-`:1853`, `sso.rs`, `workspace_lifecycle.rs:1577`-`:1581` —
   those files are in this lane's ownership and each needs its root proven real before a drop.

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
