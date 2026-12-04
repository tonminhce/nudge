# Frontend migration plan: the REST `/auth/**` paths the port's own client still calls

Census basis: `grep -rn 'auth/[a-z-]'` over `crates/front-app/src`, `crates/front-core/src`,
`crates/front-ui/src` on this branch's merged tip. Result: **7** REST call sites, all in two files, and
**zero** in `front-core`/`front-ui` (so no transport helper hides an eighth). The brief's eighth step is
the invite lookup pair (`/auth/workspace-from-invite-hash`, `/auth/workspace-invite-hash-valid`), which is
already migrated to the `findWorkspaceFromInviteHash` root — wire legs in `INVITE-ROUTE-CAPTURE.md`, DOM
verdict in `INVITE-PAGE-PORT-CAPTURE.md`.

Root names, planes, argument lists and nested selections come from the read-only `__type` capture in
`METADATA-ROOT-HANDOFF.md` (`ref-root-signatures.json`, `ref-root-signatures-query.json`,
`ref-root-shapes.json`), not from the REST handlers, so they are the reference contract.

## Per-path table

| # | REST path (port) | GraphQL root it maps to | plane | frontend caller | request the client must send | what must land before the call can move |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `/auth/check-user` | `checkUserExists` | **Query** | `front-app/src/auth.rs:367` (MOVED, see below) | `query CheckUserExists($email:String!){ checkUserExists(email:$email){ exists availableWorkspacesCount isEmailVerified } }` | NOT BLOCKED — measured on `df47c2d7`: `checkUserExists` has a real dispatch arm (`metadata/api/handlers.rs:1424` → `async fn check_user_exists` at `:1926`), is absent from `const STUB_ROOTS` (`metadata/api/service.rs:12361`, 0 hits), and already answers the malformed address with `absent_user_answer()` (`{"exists": false}`), which is the guard `auth/routes.rs:70-74` applies on the REST side. Only the caller move is left |
| 2 | `/auth/sign-up` | `signUp` | Mutation | `front-app/src/auth.rs:387` | `mutation SignUp($email:String!,$password:String!,$captchaToken:String,$locale:String,$verifyEmailRedirectPath:String,$affiliatePartnerName:String){ signUp(...) { tokens { token expiresAt } availableWorkspaces { ... } } }` | `signUp` is in `const STUB_ROOTS` (`metadata/api/service.rs:12361`) and has only a bare-name mention at `handlers.rs:1395` → needs a dispatch arm + stub removal. Body logic already exists on the REST side under `auth/**` |
| 3 | `/auth/email-password-reset-link` | `emailPasswordResetLink` | Mutation | `front-app/src/auth.rs:415` | `mutation { emailPasswordResetLink(email:$email, workspaceId:$wid, captchaToken:$cap){ success } }` | STUB (`handlers.rs:1384`) → arm + stub removal |
| 4 | `/auth/verify-email` | `verifyEmailAndGetLoginToken` | Mutation | `front-app/src/pages/onboarding.rs:75` (used at `:631`) | `mutation { verifyEmailAndGetLoginToken(emailVerificationToken:$t, email:$e, captchaToken:$c, origin:$o){ loginToken { token expiresAt } workspaceUrls { customUrl subdomainUrl } } }` | STUB (`handlers.rs:1399`) → arm + stub removal |
| 5 | `/auth/resend-email-verification-token` | `resendEmailVerificationToken` | Mutation | `front-app/src/pages/onboarding.rs:76` (used at `:539`) | `mutation { resendEmailVerificationToken(email:$e, affiliatePartnerName:$p, origin:$o){ success } }` | STUB and **no dispatch mention at all** (`handlers.rs` count 0) → arm + stub removal |
| 6 | `/auth/validate-password-reset-token` | `validatePasswordResetToken` | **Query** | `front-app/src/pages/onboarding.rs:77` (used at `:713`) | `query { validatePasswordResetToken(passwordResetToken:$t){ id email hasPassword } }` | STUB (`handlers.rs:1398`) → arm + stub removal. Trap: the REST step is a POST, the root is a **Query** — sending it as a mutation diverges |
| 7 | `/auth/update-password-via-reset-token` | `updatePasswordViaResetToken` → returns `InvalidatePassword` | Mutation | `front-app/src/pages/onboarding.rs:78` (used at `:769`) | `mutation { updatePasswordViaResetToken(passwordResetToken:$t, newPassword:$p){ success } }` | STUB (`handlers.rs:1397`) → arm + stub removal. Root field name and return type name differ |

## Root status measured on `df47c2d7` (supersedes the "STUB (`handlers.rs:13xx`)" notes in rows 2-7)

The `handlers.rs` entries at `:1384`, `:1395`, `:1397`, `:1398`, `:1399` are members of
`pub const PUBLIC_AUTH_ROOT_FIELDS` (`metadata/api/handlers.rs:1381`), i.e. the roots that skip the
credential check — **not** the stub table. The stub table is `pub const STUB_ROOTS` in
`metadata/api/service.rs:12361`. Measured membership of the six roots still to land:

| root | `STUB_ROOTS` line | real `dispatch_public` arm? | extra requirement |
| --- | --- | --- | --- |
| `validatePasswordResetToken` | `service.rs:12923` | no — falls through to `anonymous_stub_answer` (`handlers.rs:1436`) | arm + stub removal |
| `emailPasswordResetLink` | `service.rs:13363` | no | arm + stub removal |
| `resendEmailVerificationToken` | `service.rs:13568` | no | arm + stub removal **and** it is missing from `PUBLIC_AUTH_ROOT_FIELDS`, so an anonymous caller cannot reach it at all |
| `signUp` | `service.rs:13733` | no | arm + stub removal |
| `updatePasswordViaResetToken` | `service.rs:13963` | no | arm + stub removal |
| `verifyEmailAndGetLoginToken` | `service.rs:14063` | no | arm + stub removal |

`dispatch_public` currently has nine real arms: `getPublicWorkspaceDataByDomain`, `signIn`,
`getAuthTokensFromLoginToken`, `checkUserExists`, `getLoginTokenFromCredentials`, `trackAnalytics`,
`checkWorkspaceInviteHashIsValid`, `findWorkspaceFromInviteHash`, `signOut`
(`metadata/api/handlers.rs:1419-1435`, the fallthrough at `:1436`). The visibility grant this lane applied to
`auth/account_tokens.rs` (`:287`, `:303`, `:532`, `:649`, `:851`, `:941`, `:974`, `:1267`, `:1497`,
`:1528`, `:1550`, `:1598`, `:1623`) and `auth/workspace_lifecycle.rs` (`:1015`, `:1238`, `:1496`) is what
lets those six arms be written against the existing SQL instead of a second copy of it.

Already migrated (not in the 7): `signIn` at `auth.rs:429` and `getAuthTokensFromLoginToken` at
`auth.rs:451` go over `Endpoint::Metadata` through `execute_data`; `getPublicWorkspaceDataByDomain` at
`auth.rs:357`; `findWorkspaceFromInviteHash` at `onboarding.rs:905` (through the shared
metadata runner at `:364`.

**Trap found while migrating that last one:** the metadata plane honours `operationName` strictly, so a
label that no operation in the document declares answers `200` with
`{"errors":[{"message":"Unknown operation named \"X\"","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}`,
and `execute_data` → `into_data` turns that into `Err` — the caller sees a transport-level failure for a
root that exists. The invite call labelled itself `FindWorkspaceFromInviteHash` while its document declared
`query findWorkspaceFromInviteHash`, which is what sent the SPA to `/welcome`; the operation and the label
are both `GetWorkspaceFromInviteHash` now, the reference's own name for the document
(`twenty-front/src/modules/workspace/graphql/queries/getWorkspaceFromInviteHash.ts:4`). Every migration
below must give the document a named operation and send that same name.

## Order of work for this lane, once the roots are real

1. Retarget the caller only after that root has a real dispatch arm **and** is out of `STUB_ROOTS`.
   A stubbed root answers a canned node, so shape alone cannot distinguish "moved correctly" from
   "moved onto a stub" — each leg needs a payload-typed verification (for `signUp`, a real token pair;
   for `checkUserExists`, the malformed-address answer `{"exists": false}`).
2. Switch the call from `post_json(&server_url(), path, body)` to
   `execute_data(&server_url(), query, RequestOptions::new(Endpoint::Metadata).operation_name(..).variables(..))`.
   `execute_data` unwraps `data` (front-core `client.rs:274` → `into_data` at `:135`), so the existing
   `response["exists"]` / `response["tokens"]` reads must drop one level of nesting to the field node.
3. Rewrite, never delete, the pin that asserts the REST literal:
   `onboarding.rs:1160` `the_redirect_targets_match_the_reference_routes` holds the four `*_REST_PATH`
   assertions at `:1163-1175`. When a path is retired, that assertion becomes a root-name assertion
   (same idiom as `:1179`, which proves the retired invite constant is absent from the built bundle).
   No pin in `auth.rs:527`-`tests` asserts the three literals there, so each retarget there needs a new
   flip-proven pin before it can be claimed.
4. Re-run `bash rust/tools/auth-e2e.sh` on a bind-tested port with the `GET /auth/me -> 401` canary and
   the `AUTH_COOKIE_ALLOWED_ORIGINS` line for `http://localhost:3000` (the origin gap, not code, was
   worth 38 of the original 50 failures — `auth/session.rs:544`, `config.rs:71-74`).
5. Drop the Axum registration **only** when `grep -rn <path> rust/crates rust/tools` returns no live
   caller. `rust/tools/e2e/*.inc.sh` still carries the REST legs, so tooling migration is part of the
   same step, not a follow-up.
6. Re-measure the ledger with `sh rust/tools/measure-batch-ledger.sh`; the differ harvests routes
   statically from `auth/*.rs` (cut at the first `#[cfg(test)]`), so a row closes only when the
   registration is gone — retargeting the frontend alone moves no `route-extra` row.

## Why nothing was deleted in this batch

Five of the seven roots are `STUB_ROOTS` entries and a sixth has no dispatch mention at all; the seventh
(`checkUserExists`) is implemented but diverges on malformed input. Deleting a registration before its
root is real converts "reachable over the wrong transport" into "capability missing", which is a
regression the differ scores against us. The 35 `route-extra` `/auth` rows therefore stay open and are
blocked on `metadata/api/**`, which this lane does not own.

## Additional measurements from the #243 re-capture (lane tip `adb551fd`)

* **`GET /auth/me` has no reference counterpart.** The reference answers `404`
  (`{error, message, statusCode}`, 70 bytes) for the token present, the token tampered with, and the
  token absent. All three port `/auth/me` rows are therefore `rest/route-extra` — there is no REST
  contract to match, only the metadata-plane roots that already carry the same payload. The port's
  `signIn` → `getAuthTokensFromLoginToken` pair answers on both sides (loginToken 467 vs 471 chars,
  accessToken 590 vs 668 chars), so the migration path is proven end to end.
* **The sign-in failure envelope differs by value, not by shape.** Both sides answer `200`,
  `data: null`, extensions keys `["code","subCode","userFriendlyMessage"]`. The port answers
  `code: UNAUTHENTICATED` / `subCode: UNAUTHENTICATED`; the reference answers
  `code: FORBIDDEN` / `subCode: FORBIDDEN_EXCEPTION`. One writer in `metadata/api/**`, so this is a
  meta-converge row, recorded here because the auth capture is where it surfaced.
* **The REST `login-token`/`tokens` pair is healthy.** `POST /auth/login-token` with a founder whose
  password is the harness default returns `200` with a loginToken (484-byte body), and the empty-body
  probes answer `422` rather than `404`, so both routes are still registered. The 401 chain in the
  re-run is the harness selecting an admin this lane's database does not have the password for, not a
  transport gap — which is why no registration was dropped here.
* **Three harness expectations are stale against the reference** and none of them is this lane's file:
  `metadata-api.inc.sh:11`/`:16` post `objects(...) { … totalCount }`, which both sides reject with
  `GRAPHQL_VALIDATION_FAILED` (177 bytes each) so the checks never reach auth or the object list;
  `rest.inc.sh:44` expects `401` for an unauthenticated guarded REST read where both sides answer
  `403 FORBIDDEN_EXCEPTION` (92 bytes each); `graphql.inc.sh:57` greps a `CORE_WORKSPACE_MIX` subCode
  that `FEATURE-PARITY.md:1453` lists as a **port-only** extension key the ledger wants removed. The
  tooling was left untouched.

## Anchor re-verification on the merged tip

Re-measured after merging `origin/main` `1a06c960` into this lane: `pub const STUB_ROOTS` is still
`metadata/api/service.rs:12361` and still contains all six roots above (one hit each); `dispatch_public`
begins at `handlers.rs:1413` with the nine real arms at `:1419`-`:1435` and the
`anonymous_stub_answer` fallthrough at `:1436`; `async fn check_user_exists` is still `handlers.rs:1926`
with its arm at `:1424`. Only `PUBLIC_AUTH_ROOT_FIELDS` moved, from `:1382` to `:1381`.

## The census answers seven, not eight

`grep -rn '"/auth/[a-z-]*"' crates/front-app/src --include='*.rs'` (post-merge tip) returns exactly the
three literals in `auth.rs` (`:369`, `:381`, `:409`) plus the four constants in
`pages/onboarding.rs:75-78`, i.e. the seven rows above. There is no eighth frontend auth call:

* the frontend never calls `GET /auth/me` — `current_user_request` (`auth.rs:492`) posts
  `query { currentUser { … } }` to `Endpoint::Metadata` at `:497`;
* `sign_out()` has no REST path either — `grep -rn 'auth/sign-out\|/auth/me\|signOut' crates/front-core/src`
  returns nothing, and `signOut` is already a real metadata arm (`handlers.rs:1435`);
* `/auth/login-token` and `/auth/tokens` are called by `rust/tools/auth-e2e.sh` only, and both routes are
  still registered and healthy (`422` on an empty body, `200` with a loginToken for a founder whose
  password the caller knows).

So the rows this lane can close by moving the frontend are the seven; the remaining
`rest/route-extra` auth rows are tooling-side or belong to the differ's route inventory, not to a
frontend call site.

## Re-verification on the second merged tip (`origin/main` `e0e61d74`, lane merge `e9212f34`)

Merged with the ref passed explicitly (`git merge --no-ff origin/main`): `MERGE_RC=0`,
`CONFLICT_COUNT=0`. The two commits main added since `1a06c960` (`2ca36601`, `e0e61d74`) touch only
`rust/UI_PARITY.md` and `rust/parity/batch-aq/**` — zero `.rs` — so the static legs already green on the
previous tip still describe this tree; they were re-run anyway on the merged tip rather than inherited.

Lane `.rs` delta versus `origin/main` after the merge (`git diff --stat origin/main...HEAD -- '*.rs'`):
`front-app/src/auth.rs` +50/−1, `front-app/src/pages/onboarding.rs` +87/−2,
`crates/server/src/auth/account_tokens.rs` 20+/20−. The server file was re-checked line-by-line: after
stripping the inserted `pub(crate) ` from every added line, the added set and the deleted set are
identical (`keyword_only_equal=True`, `all_adds_have_keyword=True`, zero non-keyword additions), so the
grant is still keyword-only and the fold did not lose it.

Root status re-measured on this tip, same method as the table above (`awk` over the `pub const STUB_ROOTS`
slice): all six roots still pending (`validatePasswordResetToken`, `emailPasswordResetLink`,
`resendEmailVerificationToken`, `signUp`, `updatePasswordViaResetToken`, `verifyEmailAndGetLoginToken`)
return `stub=1` each, and `dispatch_public` still begins at `metadata/api/handlers.rs:1413`. Nothing has
become movable since row 1: **six of the seven rows stay blocked on `metadata/api/**`**, so no further
caller retarget was attempted rather than moving a caller onto a stub, which the order rule forbids.

## Row 1 is frontend-clean — the blocker for its registration is now `rust/tools/**`

`grep -rn 'auth/check-user' crates tools` on the merged tip leaves exactly four owners:

| line | file | nature |
| --- | --- | --- |
| `crates/front-app/src/auth.rs:571` | my pin's own `!product.contains("\"/auth/check-user\"")` assertion | inside `#[cfg(test)]` (boundary at `:542`), so it is below the slice the pin reads and below the boundary `api-surface-diff.py:6458` uses — it cannot recreate a ledger row |
| `crates/server/src/auth/routes.rs` | the live `.route()` registration | mine; droppable |
| `tools/auth-e2e.sh:107`, `:111` | two harness legs that `post /auth/check-user` | **not mine** (`rust/tools/**`) |
| `tools/build-rest-route-artifact.py:41`, `:327`, `:329` | the route→root mapping entry and the `restPort` expectation text | **not mine** |

So the frontend half of step 5 is done and the registration is the only product-side reference left, but
dropping it alone turns two green harness legs into "route not found". The registration therefore stays
live and the removal belongs in the same commit as those five tooling references — whoever owns
`rust/tools/**`. Same shape applies to the other six rows once their roots are real: each needs the
tooling leg retired in the same step, which is why step 5 says tooling migration is part of the step, not
a follow-up.

## The 35 rows have a second, larger dependency than the stub roots

Re-verify on the meta-converge lane's own pushed tip (read-only object inspection, nothing merged):
`origin/feature/meta-converge-2` = `ddb66989`, 3 commits ahead of `origin/main`, and it changes
`metadata/api/{.rs,handlers.rs,operation_kind.rs,service.rs}` — yet all six roots still read
`stub=1` in `STUB_ROOTS` there and have **0** dispatch cases (`dispatch_public` moved `:1413` → `:1414`
and none of the six arms exists). So the roots are not real anywhere yet, and no additional frontend move
is legal on any current tip.

Separately, census every registered `/auth/**` route in the files this lane owns
(`grep -rhno '\.route("/auth/[^"]*"' crates/server/src/auth/*.rs`): exactly **35** registrations, which is
the same count as the `route-extra` rows. Because the reference declares no REST auth surface at all
(every `/auth/**` path answers 404 on `:3001` — `AUTH-SESSION-RECAPTURE-2026-12-04.md`), a row closes only
when its registration is deleted, and step 5 forbids deleting a route any caller still uses. Measured
consumer counts per route (`/tmp/route-census.sh`, `/tmp/tool-legs.sh` on this tip):

* **3** routes have zero `rust/tools` references: `/auth/microsoft/redirect`,
  `/auth/oidc/login/{identityProviderId}`, `/auth/saml/login/{identityProviderId}`.
* **32** have at least one. The heaviest: `/auth/workspace` 40, `/auth/token` 28, `/auth/sign-up` 26,
  `/auth/login-token` 24, `/auth/me` 21, `/auth/tokens` 19.
* Frontend references are the seven already tabled (`/auth/check-user` 1, `/auth/sign-up` 1,
  `/auth/verify-email` 2 — the first check-user hit is my own pin literal at `auth.rs:571`, inside
  `#[cfg(test)]`).

Counting the lines that actually issue a request (`(post |post_cookie_flow |curl |fn("…)`), not the ones
that merely name a path: `tools/e2e/account-tokens.inc.sh` 43, `tools/auth-e2e.sh` 37,
`tools/e2e/workspace-lifecycle.inc.sh` 26, `tools/e2e/two-factor.inc.sh` 26,
`tools/capture-event-bus-two-process.sh` 10, `tools/email-flow-e2e.py` 13,
`tools/e2e/impersonation-success.inc.sh` 8, `tools/e2e/sso.inc.sh` 5 — **~168 live tooling legs across 8
files**, with `tools/build-rest-route-artifact.py` (4 refs as live calls, 47 mentions) holding the
route→root mapping and the per-route `restPort` expectation text that the capture writes.

The differ itself carries hard-coded `/auth` knowledge in 9 places, including selftest legs:
`api-surface-diff.py:2212` (colon-route normalisation), `:2239` (catch-all mount check), `:2470`/`:3256`
(`/auth/sign-up` as the "real POST" fixture), `:2563` (a synthetic `/auth/x` row), `:2662`
(`REST_SURFACE_SAMPLE["paired"]` includes `/auth/apps/authorize`), `:5641`
(`known_extra = ("/auth/impersonate", "/auth/impersonation/tokens", "/auth/stop-impersonation")`).

**Consequence for the fold order:** moving the last frontend caller does not unlock 35 rows, it unlocks
the *product* half of 35 rows; the registrations still cannot be deleted while ~168 tooling legs post
them, and deleting them is what the differ scores. The refs column under-counts any file that builds a
path from a variable, so treat it as a floor. What this lane needs alongside MC's roots is a
`rust/tools/**` migration task (mint tokens over `signIn` + `getAuthTokensFromLoginToken`, as
`cdce8697` already did for the parity token tools; replace the `/auth/me` 401 canary with a metadata-plane
guard; drop the `restPort` entries for each retired route), owned by whoever owns the tooling —
`rust/tools/**` is outside this lane's write set.

## The 2 "no root either side" rows: `/auth/roles`, `/auth/workspace` — kept, with the live pair measured

This tip's ledger has **31 `rest-route-extra` rows, 30 of them naming an `/auth/` path**
(`grep -c 'rest-route-extra' UI_PARITY.md`, then the same filter with `auth/`). Of those, the two the
`affd43a9` classification called *"no root either side"* are `UI_PARITY.md:7000`
(`/auth/roles` get, `auth/routes.rs:27`) and `UI_PARITY.md:7014` (`/auth/workspace` post,
`auth/workspace_lifecycle.rs:1577`). A differ row of this kind says *the port registers a route the
reference cannot route for any method*, so no GraphQL root can close it — the only moves are "drop the
registration" or "keep it and record why". (`/auth/workspace/activate` at `:7015` looks adjacent but is a
different class: the port has a private `activate_workspace`, so a root + caller migration does close it.)

**No caller exists.** `grep -rn "auth/roles|auth/workspace" rust/crates/front*` → 0 hits, so nothing in
the frontend depends on either route.

**The reference has no carrier either.** `/roles` appears in the reference schema only as the field
`WorkspaceMember.roles` (the roles of one membership row), never as a root returning the workspace role
catalog; and workspace creation is already reachable from the port's own metadata plane. Dropping the
REST pair would remove a surface, not move it.

**Live two-sided capture** — lane boot on `:3067` against seeded `nudge_ui_parity`, token minted over
`signIn`, reference on `:3001`; artifact `parity/auth-transport-2/roles-workspace-keep-2026-12-04.txt` (tracked, same capture):

| probe | port | reference |
| --- | --- | --- |
| `GET /auth/roles`, parity token | **403** `{error, messages, statusCode}` | **404** |
| `GET /auth/roles`, no token | **401** | — |
| `POST /auth/workspace`, body `{}` | **400** `INVALID_INPUT` "Workspace name is required" | **404** |
| `POST /auth/workspace`, no token | **401** | — |
| `core.workspace` rows before / after the POST | 390 / **390** | 67 (untouched) |

Two things the numbers settle. `GET /auth/roles` is permission-gated (`AuthContext` → `roles_json` at
`auth/routes.rs:173`-`:181`) and answers **403 for the parity user, not the 200 I had assumed** when I
tabled these rows — it is the REST view behind the port's API-key admin screen, a surface the reference
does not ship. And the `POST /auth/workspace` probe is invalid by construction
(`workspace_lifecycle.rs:922`-`:926` rejects an empty `displayName`), with the row census proving nothing
was written, which is why it was safe to run against the fixture database.

**Decision: keep both registrations.** They remain 2 permanently-open rows and that is the honest state.
It also fixes the arithmetic for the next batch: of the 29 classified auth rows, those 2 will never move
on root work, so the root-and-caller-blocked set that MC's stub roots can unlock is **27**, not 29.

## The last frontend REST caller: `/auth/sign-up` still cannot move (measured on the merged tip)

All six public auth roots are real now (`6ed6aa315` "Route the six public auth roots through their auth
handlers instead of the stub node", in `origin/main` `20ec9439`, which this branch merged at `36ff0c56`):
`metadata/api/handlers.rs:1446`-`:1461` arms `SIGN_UP_FIELD`, `EMAIL_PASSWORD_RESET_LINK_FIELD`,
`VALIDATE_PASSWORD_RESET_TOKEN_FIELD`, `UPDATE_PASSWORD_VIA_RESET_TOKEN_FIELD`,
`RESEND_EMAIL_VERIFICATION_TOKEN_FIELD`, `VERIFY_EMAIL_AND_GET_LOGIN_TOKEN_FIELD`, and **none of the six
appears in `const STUB_ROOTS` any more** (`grep -c 'name: "signUp"' metadata/api/service.rs` → 0). So the
rows 2-7 "STUB" notes above are superseded, and the onboarding quartet did migrate:
`onboarding.rs:1325`-`:1328` now lists those four paths inside a `!product.contains(..)` assertion, i.e.
the REST literals are gone from the shipped module body.

One live REST call is left in the whole frontend: `front-app/src/auth.rs:387` (`post_json("/auth/sign-up")`,
called from `auth.rs:145`). It cannot be retargeted onto the now-real `signUp` arm, and the reason is not
stubness:

- The port's `signUp` argument table is **already reference-shaped**: `email`, `password`, `captchaToken`,
  `locale`, `verifyEmailRedirectPath`, `affiliatePartnerName` (`metadata/api/selection.rs:6894`-`:6904`),
  and the reference's own DTO is `SignUpWithoutWorkspaceInput` — its resolver calls
  `signInUpService.signUpWithoutWorkspace` (`twenty-2610/.../auth/auth.resolver.ts:587`-`:600`) and creates
  **no workspace**.
- The port's REST step is one-shot: the SPA sends `workspaceDisplayName` (`auth.rs:391`) and reads back
  `accessToken` + `workspaceId` (`auth.rs:397`-`:404`), because `handlers.rs:2053`-`:2060` calls
  `auth::service::sign_up` with `workspace_display_name: None`. Adding that argument to the port's
  `signUp` DTO would be a deliberate divergence from the reference signature — it would trade one
  `route-extra` row for an argument-shape row, so it is not the fix.

**The reference-faithful carrier already exists on the port and is only un-armed:**
`signUpInNewWorkspace(input: SignUpInNewWorkspaceInput)` — the port declares the input with exactly the
four reference fields (`selection.rs:10635`-`:10642`: `affiliatePartnerName`, `captchaToken`,
`displayName`, `subdomain`; reference DTO
`twenty-2610/.../auth/dto/sign-up-in-new-workspace.input.ts:18`-`:34`), but the root is still a stub member
of `STUB_ROOTS` (`service.rs:13708`, `return_type` on the mutation side). The reference resolver is
`@AuthUser`-guarded (`auth.resolver.ts:749`-`:753`), so this is an **authenticated** dispatch, not a
`dispatch_public` arm.

**Ask for `metadata/api/**` (MC's write set, not mine):** make `signUpInNewWorkspace` real — drop it from
`STUB_ROOTS` and arm it against the existing `auth::service::sign_up` workspace-creation path, passing
`displayName`/`subdomain` from the input. Once it answers a created workspace with the requested
`displayName`, this lane migrates `auth.rs:383`-`:409` to `signUp` → `signUpInNewWorkspace` (two calls,
the reference's own order), rewrites the `auth.rs:573`/`:604`-style pin for `/auth/sign-up`, and the
`UI_PARITY.md:6994` row closes. Introspection cannot settle any of this at runtime — both planes answer
`GraphQL introspection has been disabled` (measured on `:3001` and on the lane boot `:3067`,
`parity/auth-transport-2/introspection-disabled-2026-12-04.txt` (tracked)), so the DTO comparison above is source-based on purpose.
