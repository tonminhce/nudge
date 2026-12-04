# Invite page — port-side capture (`feature/auth-transport-2`)

Task #296/#309, item 3 of the coordinator brief: prove the SPA invite page renders the reference's
`invalid-link` and `workspace-not-found` branches, on the port half.

## Verdict

| case | URL opened | route after the effect | visible body text | toast node | branch |
| --- | --- | --- | --- | --- | --- |
| real hash | `/invite/<HASH>` | `/invite/<HASH>` | `Welcome, Invite Test.` + Continue | absent | success (`ready=true`, `<AuthPage />` inline) |
| unknown hash | `/invite/doesnotexist123` | `/welcome` | `Welcome, Invite Test.` | `Workspace does not exist` at 6 s, gone at 10 s | `Err` arm (server `userFriendlyMessage`) |
| short hash | `/invite/short-1` | `/welcome` | `Welcome, Invite Test.` | `inviteHash must be longer than or equal to 10 characters` at 6 s | `Err` arm (argument validation) |

The short case was measured with the first eight characters of the real hash; it is recorded here as
`short-1` because the hash must not enter a committed artifact, and the branch is a pure length check, so
any value under ten characters exercises the identical `Err` arm.

`<HASH>` is the workspace invite hash this lane seeded; it is a 36-char UUID-shaped value, sha256 prefix
`4195c98dc1dc`, read from a file at run time so it never enters this artifact.

## Harness

* Bind-tested port **3067** (`SO_REUSEADDR` bind probe, `listeners_lines=0`), server pid from this worktree
  only, `free` space checked before the build.
* Canary before any leg: `GET /auth/me` → `401`.
* Bundle pairing proved, not assumed: `NUDGE_FRONTEND_DIST` overridden to this worktree's
  `crates/front-app/dist`, and the served shell names the wasm that the worktree just built
  (`nudge-front-app-90c01e0818d36115_bg.wasm`, `SERVED_MATCHES_WORKTREE=2`). That override is what the
  earlier `/welcome` observation was hiding — `/tmp/nudge-server.env` pins `NUDGE_FRONTEND_DIST` to
  **main's** dist, so the browser ran a bundle that predates this lane's invite migration.
* After the flip cycle was restored, `trunk build --release` (TRUNK_RC=0) reproduced the **same** content
  hash `90c01e0818d36115`, so the three DOM legs below describe the tree that is committed rather than an
  earlier build of it.
* Database: this lane's own `nudge_auth_invite` on `127.0.0.1:5444`, one workspace (`Invite Test`,
  id prefix `94442198`) created through the port's own `POST /auth/sign-up` (201). No peer database,
  no reference write.
* Instrument: the Qoder in-app Browser over `/metadata` request counting plus
  `document.documentElement.innerHTML` / `innerText` reads. **No screenshot is in this capture**: the
  in-app Browser answered `NATIVE_BROWSER_VIEWPORT_UNAVAILABLE`, so the evidence is DOM-level, not pixel.

## The defect was the operation label, not the envelope accessor

`execute_data` → `into_data` (`front-core/src/client.rs:274`, `:135`) unwraps `data` and turns a non-empty
`errors` array into `Err`; the page reads `data["findWorkspaceFromInviteHash"]["id"]`. All three were
correct. The page labelled its call `FindWorkspaceFromInviteHash` while the document declared
`query findWorkspaceFromInviteHash`, and the metadata plane honours `operationName` strictly, so the root
never resolved:

```
label FindWorkspaceFromInviteHash  200  {"errors":[{"message":"Unknown operation named \"FindWorkspaceFromInviteHash\".","extensions":{"code":"GRAPHQL_VALIDATION_FAILED"}}]}
label GetWorkspaceFromInviteHash   200  {"data":{"findWorkspaceFromInviteHash":{"id":"94442198-<…>","displayName":"Invite Test"}}}
```

`Err` reached the page's error arm → `INVALID_LINK_TARGET` (`/welcome`) on a link that was valid.
Renaming the document and the label to the reference's own operation name
(`twenty-front/src/modules/workspace/graphql/queries/getWorkspaceFromInviteHash.ts:4`) makes the success
branch render. Raw legs: `invite-operation-label-2026-12-04.json`.

## Second defect found while measuring the branches

The error message did not survive the redirect: `toast` is a signal local to `InvitePage`, so the
`navigate()` unmounted it with the page and `/welcome` rendered silently. Measured on the pre-fix bundle:
`path=/welcome`, `hasMissingToast=false` for both error cases. The page now stashes
`{"message":…,"tone":"error"}` under `nudge.onboardingToast` before navigating, and `AuthPage` reads it
once at setup and removes the key (`onboarding.rs:454`-`:476`, consumed at `auth.rs:96`-`:101`, rendered at `auth.rs:342`
through the existing `toast_view`). Both error legs then show the message inside the toast's
6000 ms lifetime, and the late probe proves it is transient rather than stuck:

```
BOGUS      6 s  hasViewportLabel=true  hasMsg=true    text=… Workspace does not exist
BOGUS     10 s  hasViewportLabel=false hasMsg=false
SHORT      6 s  hasViewportLabel=true  text=… inviteHash must be longer than or equal to 10 characters
SHORT     10 s  hasViewportLabel=false hasMsg=false
```

## Reference half

* Wire: `probe-invite-two-sided.json` pairs the port and the read-only reference for
  `findWorkspaceFromInviteHash` and `checkWorkspaceInviteHashIsValid`. The unknown-hash answer matches
  message-for-message (`Workspace does not exist`, `subCode=INVALID_INPUT`,
  `userFriendlyMessage="Workspace does not exist."` — upstream `auth/services/auth.service.ts:861`/`:864`),
  and the short-hash answer matches the min-length text.
* Route: the reference's hook sends `error → toast + navigate(AppPath.Index)`
  (`useWorkspaceFromInviteHash.ts:34-39`), and `AppPath.Index='/'` with no session resolves to
  `SignInUp='/welcome'` (`twenty-shared/src/types/AppPath.ts:3-5`, `:19`), so `/welcome` is the parity
  destination rather than a divergence.
* DOM: a real reference hash (`Nudge HQ`, 36 chars, read from the reference database with `SELECT` only)
  opened at `http://127.0.0.1:3001/invite/<REFHASH>` **stayed** on `/invite/<REFHASH>` — the same success
  branch the port now takes. That leg's `body.innerText` was empty and `input` count was 0 in this
  session's tab (`readyState=complete`), so the reference side is recorded as a route assertion only; the
  rendered reference toast text is not claimed here.

## Pins

* `every_metadata_label_names_an_operation_its_document_declares` (`onboarding.rs:1210`) — green, flip
  `101` with `left: "findWorkspaceFromInviteHash"` on the `assert_eq!(declared, WORKSPACE_FROM_INVITE_OPERATION)`
  at `:1218` (`1191` when the flip ran, before the toast block landed above it), restore green.
* `a_stashed_toast_survives_the_redirect_to_the_auth_page` — the payload round-trip, the empty-message and
  non-JSON negatives, the error-tone default, and the product-side wiring in both files.
* Full crate: `cargo test -p nudge-front-app --bin nudge-front-app` → `503 passed; 0 failed; 1 ignored`.
* `cargo clippy -p nudge-front-app --all-targets -- -D warnings` → `0`; same for
  `--target wasm32-unknown-unknown` → `0`.

## 5. The account-status probe after the transport move (bundle `8bd75d0ebaf7a510`)

Same port (3067, re-bound by the same server pid whose cwd is this worktree), same instrument, on the
`/welcome` auth page. The shell was re-read after the rebuild to prove the browser ran the new bundle:
`performance.getEntriesByType("resource")` named `nudge-front-app-8bd75d0ebaf7a510_bg.wasm`, the same file
`trunk build --release` had just written, and `curl http://127.0.0.1:3067/ | grep -o 'nudge-front-app-…'`
returned it twice.

| leg | typed address | rendered step | network since navigation |
| --- | --- | --- | --- |
| account exists | the lane's own founder address | `text:Email` + `password:Password`, copy `Welcome, …` / **Sign in** / `Forgot your password?` | `GET /client-config`, 3 × `POST /metadata`, **0** `/auth/**` |
| account absent | a `probe-<epoch>@nowhere.test` address never created anywhere | `text:Email` + `password:Password`, copy `At least 8 characters long.` / **Sign up** / `Forgot your password?` | same, **0** `/auth/**` |

So `auth_mode` is driven by the metadata-plane answer, not by the REST route: the known address selects the
sign-in step and the absent one selects the sign-up step, and the request filter for `/auth/` came back
empty in both legs. The REST registration is deliberately still live — `POST /auth/check-user` answers
`{"exists":true}` `200` on this tip — because the six other paths have not moved yet.

The invite hash used for the DOM legs above stays out of this artifact (file-read, sha256 prefix only), and
the `tabs.list()` output observed during the session printed two invite paths into the chat transcript; no
hash was written to any committed file here.
