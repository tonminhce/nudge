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
| 1 | `/auth/check-user` | `checkUserExists` | **Query** | `front-app/src/auth.rs:360` | `query CheckUserExists($email:String!){ checkUserExists(email:$email){ exists availableWorkspacesCount isEmailVerified } }` | NOT BLOCKED — measured on `df47c2d7`: `checkUserExists` has a real dispatch arm (`metadata/api/handlers.rs:1424` → `async fn check_user_exists` at `:1926`), is absent from `const STUB_ROOTS` (`metadata/api/service.rs:12361`, 0 hits), and already answers the malformed address with `absent_user_answer()` (`{"exists": false}`), which is the guard `auth/routes.rs:70-74` applies on the REST side. Only the caller move is left |
| 2 | `/auth/sign-up` | `signUp` | Mutation | `front-app/src/auth.rs:372` | `mutation SignUp($email:String!,$password:String!,$captchaToken:String,$locale:String,$verifyEmailRedirectPath:String,$affiliatePartnerName:String){ signUp(...) { tokens { token expiresAt } availableWorkspaces { ... } } }` | `signUp` is in `const STUB_ROOTS` (`metadata/api/service.rs:12361`) and has only a bare-name mention at `handlers.rs:1395` → needs a dispatch arm + stub removal. Body logic already exists on the REST side under `auth/**` |
| 3 | `/auth/email-password-reset-link` | `emailPasswordResetLink` | Mutation | `front-app/src/auth.rs:400` | `mutation { emailPasswordResetLink(email:$email, workspaceId:$wid, captchaToken:$cap){ success } }` | STUB (`handlers.rs:1384`) → arm + stub removal |
| 4 | `/auth/verify-email` | `verifyEmailAndGetLoginToken` | Mutation | `front-app/src/pages/onboarding.rs:75` (used at `:606`) | `mutation { verifyEmailAndGetLoginToken(emailVerificationToken:$t, email:$e, captchaToken:$c, origin:$o){ loginToken { token expiresAt } workspaceUrls { customUrl subdomainUrl } } }` | STUB (`handlers.rs:1399`) → arm + stub removal |
| 5 | `/auth/resend-email-verification-token` | `resendEmailVerificationToken` | Mutation | `front-app/src/pages/onboarding.rs:76` (used at `:514`) | `mutation { resendEmailVerificationToken(email:$e, affiliatePartnerName:$p, origin:$o){ success } }` | STUB and **no dispatch mention at all** (`handlers.rs` count 0) → arm + stub removal |
| 6 | `/auth/validate-password-reset-token` | `validatePasswordResetToken` | **Query** | `front-app/src/pages/onboarding.rs:77` (used at `:688`) | `query { validatePasswordResetToken(passwordResetToken:$t){ id email hasPassword } }` | STUB (`handlers.rs:1398`) → arm + stub removal. Trap: the REST step is a POST, the root is a **Query** — sending it as a mutation diverges |
| 7 | `/auth/update-password-via-reset-token` | `updatePasswordViaResetToken` → returns `InvalidatePassword` | Mutation | `front-app/src/pages/onboarding.rs:78` (used at `:744`) | `mutation { updatePasswordViaResetToken(passwordResetToken:$t, newPassword:$p){ success } }` | STUB (`handlers.rs:1397`) → arm + stub removal. Root field name and return type name differ |

## Root status measured on `df47c2d7` (supersedes the "STUB (`handlers.rs:13xx`)" notes in rows 2-7)

The `handlers.rs` entries at `:1384`, `:1395`, `:1397`, `:1398`, `:1399` are members of
`pub const PUBLIC_AUTH_ROOT_FIELDS` (`metadata/api/handlers.rs:1382`), i.e. the roots that skip the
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

Already migrated (not in the 7): `signIn` at `auth.rs:414` and `getAuthTokensFromLoginToken` at
`auth.rs:434` go over `Endpoint::Metadata` through `execute_data`; `getPublicWorkspaceDataByDomain` at
`auth.rs:347`; `findWorkspaceFromInviteHash` at `onboarding.rs:880`.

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
