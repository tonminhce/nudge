# `/auth/sign-up`: the caller is one literal, the carrier is not ready (2026-12-04)

This is the last `/auth/**` literal in `front-app` product code, and the only frontend caller left in
my 29-row block. Measured on the merged tip (`36ff0c56`).

## Caller

```
crates/front-app/src/auth.rs:145  AuthMode::SignUp => sign_up(&email_value, &password_value, &display_name).await
crates/front-app/src/auth.rs:383  async fn sign_up(email: &str, password: &str, display_name: &str) -> Result<Session, String>
crates/front-app/src/auth.rs:387  "/auth/sign-up"                       <- post_json, body {email, password, workspaceDisplayName, locale}
crates/front-app/src/auth.rs:395  response["accessToken"] / ["workspaceId"]
```

## Carrier that exists today

`metadata/api/handlers.rs:1446` dispatches `SIGN_UP_FIELD => sign_up(...)`, body at `handlers.rs:2043`,
and it already returns everything a `Session` needs: `tokens` (`:2075`) and
`availableWorkspaces.availableWorkspacesForSignUp[0] { id, loginToken }` (`:2081-2086`), so
`workspace_id` + `getAuthTokensFromLoginToken` (`handlers.rs:1430`) can replace both REST fields.

## Why moving the caller now loses behavior

1. `handlers.rs:2058` passes `workspace_display_name: None` — the metadata root throws the typed
   workspace name away, and `selection.rs:6895` (`"signUp"` arg table) has no `workspaceDisplayName`
   entry at all. That matches the reference: my read-only capture
   `parity/auth-transport-2/ref-root-signatures.json` lists the reference's `signUp` args as
   `email, password, captchaToken, locale, verifyEmailRedirectPath, affiliatePartnerName`. So adding
   the arg is a port-only argument, not a parity fix — your call, not mine to make in `metadata/api/**`.
2. The reference-shaped alternative is to name the workspace after sign-in with `updateWorkspace`.
   That root is a declaration-table stub on the port: `metadata/api/service.rs:13963`
   (`StubRoot { name: "updateWorkspace", return_type: "Workspace!" }`), its input is declared
   (`selection.rs:7295` → `UpdateWorkspaceInput`, members table at `selection.rs:11211`) but
   `handlers.rs` has **no** dispatch arm for it — the only `updateWorkspace*` arms are
   `updateWorkspaceMemberRole` (`:233`) and `updateWorkspaceMemberSettings` (`:238`). So it answers the
   stub value, not a rename.
3. Even once it dispatches, `metadata/api.rs:406` refuses a workspace-agnostic token with
   `FORBIDDEN`/`WORKSPACE_NOT_DEFINED` (measured in `CURRENTUSER-BLOCKER.md`), and `token_pair_node`
   hands out only `accessOrWorkspaceAgnosticToken` + `refreshToken`.

## What I need from you (routing ask)

Root: `updateWorkspace`. Stub site: `metadata/api/service.rs:13963`; missing arm in
`metadata/api/handlers.rs` dispatch list (around `:233`); arg/input already declared at
`selection.rs:7295`/`:11211`. Caller I want to move: `front-app/src/auth.rs:383-387` (invoked from
`:145`). Secondary question: does the metadata plane hand out a workspace-bearing access token, or
should the caller pass the workspace id some other way (the REST `/auth/me` handler resolves it
itself and answers 200 today).

## Harness side (independent of the above)

`/auth/sign-up` has 26 `rust/tools` refs per `FRONTEND-MIGRATION-PLAN.md:208`, and the differ hard-codes
it as its "real POST" fixture at `api-surface-diff.py:2470` and `:3256`. So even with the frontend
moved, the registration cannot be deleted until the tooling owner moves those legs and the fixture —
`rust/tools/**` is not mine. This row therefore belongs to the "stub/blocked" pile, not the
"closeable-now" pile, and I have not counted it in my predicted −1.
