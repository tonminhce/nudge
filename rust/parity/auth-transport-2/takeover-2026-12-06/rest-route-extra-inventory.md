# rest-route-extra takeover — measured inventory, 2026-12-06

Tree: lane fast-forwarded to main `1131dae6`. Route table read directly from the `.route(...)`
literals in the port's auth routers (the differ measures this same table).

## The 10 port-only REST routes still registered (this run)

| REST path | methods | port registration | frontend (port) callers | battery callers |
| --- | --- | --- | --- | --- |
| `/auth/tokens` | POST | `auth/routes.rs:18` | 0 | auth-e2e.sh 462,499,521; workspace-lifecycle.inc.sh 136,147; account-tokens.inc.sh 31; impersonation-success.inc.sh 53 |
| `/auth/token` | POST | `auth/routes.rs:19` | 0 | auth-e2e.sh 480,485,529 |
| `/auth/sign-out` | POST | `auth/routes.rs:20` | 0 | auth-e2e.sh 539 |
| `/auth/workspace-invitations` | GET,POST | `auth/account_tokens.rs:58` | 0 | account-tokens.inc.sh 179,182,185,193,198,203,207,210,213,235,258,271 |
| `/auth/workspace-invitations/accept` | POST | `auth/account_tokens.rs:62` | 0 | account-tokens.inc.sh 216,219,223,227,248,251 |
| `/auth/workspace` | POST | `auth/workspace_lifecycle.rs:1581` | 0 | workspace-lifecycle.inc.sh 16,24,28,32,35,141; auth-e2e.sh |
| `/auth/workspace/activate` | POST | `auth/workspace_lifecycle.rs:1582` | 0 | workspace-lifecycle.inc.sh 53,57 |
| `/auth/impersonate` | POST | `auth/workspace_lifecycle.rs:1583` | 0 | workspace-lifecycle.inc.sh 76,79,83,87,91,95,124; impersonation-success.inc.sh 59 |
| `/auth/impersonation/tokens` | POST | `auth/workspace_lifecycle.rs:1584` | 0 | workspace-lifecycle.inc.sh 106; impersonation-success.inc.sh 64 |
| `/auth/stop-impersonation` | POST | `auth/workspace_lifecycle.rs:1585` | 0 | workspace-lifecycle.inc.sh 99,102,156 |

`/auth/apps/client-metadata.json` (routes.rs:21) is NOT in this family: the reference serves it
(the mint tool and the reference's own OAuth metadata endpoint answer it), so it is parity, not extra.

## Already closed (NOT in the table above)

- `/auth/sign-up` — dropped by `b0548fe4`; the REST handler is gone, the flow is carried by
  `Mutation.signUp`, and the frontend caller (`front-app/src/auth.rs:391 sign_up`) posts the GraphQL
  mutation (six reference arguments, token in body). Pinned by
  `routes.rs::the_sign_up_flow_is_routed_on_the_metadata_plane_only` and
  `auth_sign_up_answers_the_reference_frame`. The published api-surface block is a stale generated
  snapshot; this row no longer measures as extra.
- `/auth/otp/verify`, `/auth/otp/backup-codes`, `/auth/otp/recovery/generate` — dropped by the
  previous lane (`a7921c83`); the three legs now call the metadata roots
  (`verifyTwoFactorAuthenticationMethodForAuthenticatedUser`,
  `generateTwoFactorAuthenticationBackupCodes`, `generateTwoFactorAuthenticationRecoveryCode`).
  Confirmed this run: all three paths answer the cannot-route frame (`routes.rs` OTP pin legs pass).

## Frontend caller census (the (a)/(b) decision)

`grep -rnE '/auth/(tokens|token|sign-out|workspace|impersonat|workspace-invitations)'
rust/crates/front-app/src` returns only negative test assertions (`!product.contains(...)`) and
onboarding paths unrelated to this family (`/auth/verify-email`, `/auth/resend-email-verification-token`,
`/auth/validate-password-reset-token`, `/auth/update-password-via-reset-token`). The Leptos front-app
authenticates entirely over GraphQL `/metadata` with a bearer token (auth.rs: signIn → 
getAuthTokensFromLoginToken → currentUser, lines 448/468/521). So for all 10 paths: **zero frontend
callers → decision (a)**, the registration is the surface to remove.

## Why these are NOT a bare route deletion (the blocker)

These routes are the port's last consumers of the session-cookie bridge:
`session::issue_session_for_token_pair` and `session_cookie_clear_values` are called ONLY from
`auth/routes.rs` (token trio) and `auth/workspace_lifecycle.rs` (cookie sub-section). The port's
`/metadata` handler imports `is_request_allowed_to_receive_session_cookie` for origin-gating only and
never appends `Set-Cookie` (metadata/api.rs: only reference to SET_COOKIE is a test asserting the raw
helper adds none).

Measured against the LIVE reference this run (ref-cookie-frames.json, minted token, opt-in header):
the reference issues and clears the `twenty-session` cookie **on `/metadata` when the
`x-twenty-session-cookie: 1` opt-in header is present** — `getAuthTokensFromLoginToken` and `signIn`
both return `Set-Cookie: twenty-session=...; Path=/; HttpOnly; SameSite=Lax`. So the reference's wire
shape for the token trio is GraphQL `/metadata` + opt-in + cookie side-effect, NOT a REST route.

Closing each token-trio row therefore needs two things beyond deleting `.route(...)`:
1. the port's `/metadata` must carry the session-cookie side-effect on opt-in (to match the
   reference and keep the auth-e2e session legs green) — a change in **`metadata/api.rs` /
   `metadata/api/handlers.rs`, which this lane does not own**; and
2. the battery legs must point at `/metadata` (the `md_exchange`/`md_renew`/`md_sign_out` helpers
   already exist in auth-e2e.sh for the bearer part).

Until the `/metadata` cookie re-home lands, deleting the routes leaves the session-cookie section
without a carrier that sets the cookie, which would red the battery — an outcome the fold gate must
not carry.

## Verdicts

- All 10 rows remain OPEN rest-route-extra (measurement unchanged this run; 3 OTP + sign-up already
  closed).
- Route to the coordinator: the session-cookie re-home onto `/metadata` (metadata/api.rs +
  handlers.rs token roots) — outside the auth lane's file ownership — is the prerequisite that
  unblocks `/auth/tokens`, `/auth/token`, `/auth/sign-out` and the cookie sub-sections of
  `/auth/workspace` and `/auth/stop-impersonation`.
- `/auth/workspace-invitations`, `/auth/workspace-invitations/accept`, `/auth/workspace`,
  `/auth/workspace/activate`, `/auth/impersonate`, `/auth/impersonation/tokens` are bearer-first and
  their GraphQL carriers already exist (see carrier-root-map); they can move once the token trio's
  `/metadata` exchange is re-homed (the legs establish their bearer via that exchange).
- `/auth/workspace-invitations/accept` needs one extra live two-sided check: the reference's carrier
  is `Query.checkWorkspaceInviteHashIsValid` (validity only), which does not perform the join the REST
  accept handler does — confirm the reference's true accept root before treating it as a clean swap.

## Closure landed this batch (2026-12-06, takeover lane)

Two bearer rows CLOSED — the `.route()` registration removed, so the differ's
`collect_port_routes()` source scan no longer sees the path and the `extra-route:<path>`
generated row drops on the next measure (verified mechanism: the row is emitted for any
port-only path the reference cannot route; the `known_extra` tuple in `api-surface-diff.py:6235`
only annotates the row, it does not suppress it, so removing the registration is what closes it):

- **`/auth/impersonate`** — registration removed from `auth/workspace_lifecycle.rs::router()`;
  the handler `impersonate` is KEPT and reached via the `Mutation.impersonate` metadata carrier
  (`handlers.rs::impersonate_root`, which returns the REST body verbatim so `loginToken` survives).
  Pins in `auth/routes.rs`: two paths added to the dropped-source array in
  `a_dropped_auth_path_answers_the_reference_cannot_route_frame`; removed from the still-mounted
  list; new `auth_impersonate_answers_the_reference_frame` +
  `the_impersonate_and_activate_flows_are_routed_on_the_metadata_plane_only`. Battery legs migrated
  onto the carrier in `e2e/workspace-lifecycle.inc.sh` (7 refusals) and `e2e/impersonation-success.inc.sh`
  (1 success). Each refusal keeps its decision by the surviving GraphQL field, not the old REST status:
  no-auth → `code=UNAUTHENTICATED`; unknown target → `subCode=USER_WORKSPACE_NOT_FOUND`; self /
  server-level → message preserved (`AuthError::forbidden` → GraphQL `FORBIDDEN`); non-admin and
  api-key → `PERMISSION_DENIED` maps to the carrier's `_ => internal` default (code
  `INTERNAL_SERVER_ERROR`, no subCode) so those legs assert the **message**
  ("do not have permission to impersonate", "Can't impersonate user via api key").
  Non-DB verified: `cargo test -p nudge-server --lib auth::routes::tests` → 35 passed / 0 failed
  (frame_probe_app is redis-only, so these legs are gate-safe).
- **`/auth/workspace/activate`** — same treatment. `activate_workspace` handler KEPT, reached via
  `Mutation.activateWorkspace` (`handlers.rs::activate_workspace_root`, which returns the `workspace`
  node so `activationStatus` survives). `ActivateWorkspaceInput.displayName` is validated for
  presence only and is NOT applied by the handler (no rename side-effect), so the two activate battery
  legs move cleanly to `md_activate_workspace` with the `activationStatus":"CREATED"` assertion intact.

Both closures are carrier-backed: the port now serves the flow ONLY on `/metadata`, matching the
reference (which serves impersonate/activate as GraphQL roots and 404s the REST paths — REFERENCE-WITNESS.md).

## Still open / routed (unchanged)

- **`/auth/workspace`, `/auth/workspace-invitations/accept`** — OPEN. `/auth/workspace` has no
  metadata carrier arm and the differ records it `NO_EQUIVALENT` (the reference creates a workspace
  through `signUp`, not a standalone route). `/auth/workspace-invitations/accept` has no clean accept
  root (see the validity-vs-join caveat above). Route both to meta-converge for the carrier decision.
- **`/auth/workspace-invitations`** — bearer, carrier exists (`sendInvitations`), but the battery leg
  is coupled to `rust/tools/email-flow-e2e.py:211`; deferred so that file's owner handles the move.
- **5 cookie-coupled rows** (`/auth/tokens`, `/auth/token`, `/auth/sign-out`, plus the cookie
  sub-sections of `/auth/workspace` and `/auth/stop-impersonation`) — BLOCKED on the `/metadata`
  cookie re-home (metadata/api.rs never appends `SET_COOKIE`; the opt-in `x-twenty-session-cookie`
  bridge is REST-only). That change is in files this lane does not own. See session-cookie-transport.md.
- The differ's `known_extra` note for `/auth/impersonate` and the `build-rest-route-artifact.py`
  REMOVED/OPS lists are now partly stale (the path is no longer port-only). They are supporting
  artifacts, not the GENERATED block, and are not `.sh` battery legs, so this lane left them for the
  rest-routes tooling owner.
