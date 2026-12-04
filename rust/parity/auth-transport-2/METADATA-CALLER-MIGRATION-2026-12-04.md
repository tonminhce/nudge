# Metadata caller migration — 2026-12-04 (lane `feature/auth-transport-2`)

Task: move the frontend callers onto meta-converge's real auth roots so each `/auth/**` REST
registration loses its last live caller. This is the caller half of `REGISTER-DROP-CENSUS-2026-12-04.md`.

## Where the roots actually are

Measured at the time of writing, not taken from the relay:

| ref | sha | six roots |
| --- | --- | --- |
| `origin/main` | `36191712` | still stubs — `dispatch_public` at `metadata/api/handlers.rs:1414` falls through to `anonymous_stub_answer` at `:1438` |
| `origin/feature/meta-converge-2` | `ddb66989` | still stubs |
| local `feature/meta-converge-2` (not pushed) | `4ed7acdf` | **real** — six arms at `handlers.rs:1445`-`:1460`, all six names removed from `STUB_ROOTS` |

So the migrated legs **cannot be wire-proven from this lane yet**: a request to any of them on a
server built from `origin/main` returns the canned stub node. The pins here are source-level and the
reference-side argument contract is measured (`ref-root-signatures.json`, plus the live arg probes
below). A live pair-capture is queued for after the fold.

## Migrated (call + pin moved in the same commit)

| REST path | caller before | caller after | replaces it with | kind | arguments sent | pin that bites |
| --- | --- | --- | --- | --- | --- | --- |
| `/auth/email-password-reset-link` | `auth.rs:415` `post_json` | `auth.rs:415` `execute_data` | `emailPasswordResetLink` | Mutation | `email: String!` | `the_password_reset_link_requests_the_metadata_root_with_its_own_label` |
| `/auth/resend-email-verification-token` | `onboarding.rs:539` | `onboarding.rs:622` `metadata_flow_node` | `resendEmailVerificationToken` | Mutation | `email: String!`, `origin: String!` | `the_redirect_targets_match_the_reference_routes` |
| `/auth/validate-password-reset-token` | `onboarding.rs:713` | `onboarding.rs:798` `metadata_flow_node` | `validatePasswordResetToken` | **Query** | `passwordResetToken: String!` | `the_redirect_targets_match_the_reference_routes` |
| `/auth/update-password-via-reset-token` | `onboarding.rs:769` | `onboarding.rs:856` `metadata_flow_node` | `updatePasswordViaResetToken` | Mutation | `passwordResetToken: String!`, `newPassword: String!` | `the_redirect_targets_match_the_reference_routes` |

`every_metadata_label_names_an_operation_its_document_declares` now covers the three onboarding
documents in addition to `GetWorkspaceFromInviteHash` — the operationName trap that broke the invite
page (`INVITE-PAGE-PORT-CAPTURE.md`) is pinned per document, not by convention.

Argument names and requiredness were read from both sides:

- reference (`/metadata`, introspection disabled, so arg names were recovered from the validation
  errors it returns): `signUp(email!, password!, captchaToken, locale, verifyEmailRedirectPath,
  affiliatePartnerName)`, `resendEmailVerificationToken(email!, affiliatePartnerName, origin!)`,
  `verifyEmailAndGetLoginToken(email!, emailVerificationToken!, captchaToken, origin!)`,
  `emailPasswordResetLink(email!, workspaceId: UUID, captchaToken)`,
  `updatePasswordViaResetToken(passwordResetToken!, newPassword!)`;
  `validatePasswordResetToken` and `checkUserExists` are **absent from Mutation** (they are Queries).
- port (`metadata/api/selection.rs` argument tables on `4ed7acdf`): identical names, identical
  requiredness, including `origin` on the two verification roots.

## Why the error mapping had to change

`post_json` errors arrive as `ClientError::Response { code }`; a metadata-plane failure arrives as
`ClientError::GraphQl(errors)` and the code the friendly-message table keys on lives in
`errors[0].extensions.subCode` (`metadata/api/errors.rs:66`, `handlers.rs:1595`-`:1615`). The port
also renders `extensions.userFriendlyMessage`. Moving the call without moving the mapping would have
silently turned "There is an issue with your token." into a raw message string.

`metadata_flow_node` therefore: unwraps `data.<root>`, and on error prefers
`extensions.userFriendlyMessage`, then the `subCode` lookup in `EMAIL_VERIFICATION_FRIENDLY_MESSAGES`,
then the generic renderer. `execute_metadata` (the invite/query legs) now shares
`execute_metadata_response` so there is one transport.

## Still on REST, with the measured reason

| REST path | why it cannot move yet |
| --- | --- |
| `/auth/sign-up` | the card collects a workspace name. The reference **rejects** it: `Unknown argument "workspaceDisplayName" on field "Mutation.signUp"`, and `signUpInWorkspace` rejects `data`, `input`, `workspaceName`, `name`, `displayName`, `payload` (each probe returned `Unknown argument`, which also proves the field itself exists). MC's `sign_up` resolver passes `workspace_display_name: None` (`handlers.rs:2027`) while `auth/service.rs:128` consumes it, so migrating now silently discards what the user typed. Needs either a port-only `workspaceDisplayName` argument on the root (a documented divergence from the reference) or the reference's post-sign-up workspace-name step. |
| `/auth/verify-email` | the caller needs `workspace.id` (`onboarding.rs:644`) to call `apply_session`. The port declares `VerifyEmailAndGetLoginToken` as `["loginToken", "workspaceUrls"]` (`selection.rs:2566`) — no `workspace`. The reference agrees (`ref-root-signatures.json`: `loginToken`, `shouldVerifyEmail`), so the parity-shaped fix is to take the workspace from the `getAuthTokensFromLoginToken` exchange that `apply_login_token` already performs, rather than widen the root type. That is a flow change, not a transport change, so it is queued separately. |

## How the documents were checked without a live root

No wire probe was possible: the parity listener on `3067` is gone (the port was killed while this
migration ran) and the roots on `origin/main` still answer stubs. So each selection was checked
against the declaration tables instead:

| document | selects | declared field set (`metadata/api/selection.rs`) |
| --- | --- | --- |
| `EmailPasswordResetLink` | `success` | `("EmailPasswordResetLink", &["success"])` at `:1938` |
| `ValidatePasswordResetToken` | `id email hasPassword` | `("ValidatePasswordResetToken", &["email", "hasPassword", "id"])` at `:2560` |
| `UpdatePasswordViaResetToken` | `success` | `("InvalidatePassword", &["success"])` at `:2067` |
| `ResendEmailVerificationToken` | `success` | `("ResendEmailVerificationToken", &["success"])` at `:2341` |

Every selected field is in the declared set and every argument is in that root's argument table, so
the documents are schema-legal on the port today; what is unproven is only the resolver behaviour,
which is meta-converge's flip-proven half. The queued live leg after the fold is: boot the lane
server on `3067` (bind-test first — a `127.0.0.1` bind succeeds against a live `0.0.0.0` listener, see
`REGISTER-DROP-CENSUS-2026-12-04.md`), send all four documents with `operationName` equal to the
declared label, and record that none answers `GRAPHQL_VALIDATION_FAILED` or
`Cannot query field`, then pair each with the same document against the read-only reference.

## Fold ordering

This commit must not fold before meta-converge's root commit lands. On a tree where
`dispatch_public` still falls through to the stub answers, the four migrated flows get
`{"tokens": null}`-shaped nodes and the reset/verify links stop working. The REST registrations are
untouched — no route was dropped here, because `rust/tools/e2e/**` still drives them (see
`REGISTER-DROP-CENSUS-2026-12-04.md`; a further 12 legs were moved by `1dd36887` in this worktree by
the tools owner while this migration was in progress).

## Legs run

| leg | result |
| --- | --- |
| `cargo fmt -p nudge-front-app -- --check` | `0` |
| `cargo test -j 2 -p nudge-front-app --bin nudge-front-app` | `520 passed / 0 failed / 1 ignored` |
| `cargo clippy -j 2 -p nudge-front-app --target wasm32-unknown-unknown --bins -- -D warnings` | rc `0`, `Checking nudge-front-app` 1, error lines 0 |
| `cargo clippy -j 2 -p nudge-front-app --all-targets -- -D warnings` | rc `0`, error lines 0 (first run was rc `101` on `clippy::trim_split_whitespace` in the new test code — fixed, not allowed) |

Flip suite (`/tmp/flip-mc.py`, log `/tmp/flip-mc.log`) — each edit is product-side only, and each
restores the file byte-for-byte:

| flip | rc | failing leg |
| --- | --- | --- |
| F1 reset-link label drifts from its declared operation | `101` | `the_password_reset_link_requests_the_metadata_root_with_its_own_label` |
| F2 resend document drops the required `origin` | `101` | `the_redirect_targets_match_the_reference_routes` |
| F3 validate document renames `passwordResetToken` → `token` | `101` | `the_redirect_targets_match_the_reference_routes` |
| F4 update document uses `password` instead of `newPassword` | `101` | `the_redirect_targets_match_the_reference_routes` |
| F5 resend label no longer matches its document | `101` | `every_metadata_label_names_an_operation_its_document_declares` |

`RESTORED=True` for all five, and the suite after the flips is `520 passed / 0 failed`.

## Tooling re-census after the three in-worktree tools commits

Re-counted on this tree (`1dd36887` + `5c570f71` + `84981bc7`, `/tmp/legreq.sh` → `/tmp/legreq.tsv`),
request-shaped occurrences only (`post|get|put|delete|patch|curl` on the same line, comments dropped),
across `rust/tools/**` for the 35 ledger paths:

- `TOTAL_REQUEST_SHAPED_LEGS=128` over 34 paths (the raw textual count is 287, which includes
  comments, retired-route notes and inventory tables — not a live leg count);
- heaviest remaining: `/auth/me` 13, `/auth/workspace-invitations` 11, `/auth/sign-up` 9,
  `/auth/roles` 8, `/auth/impersonate` 8;
- **`/auth/check-user` is the only path at 0** — its legs are the ones `1dd36887` moved. Its last
  two blockers are both `rust/tools/**`: the `OPS` entry at `build-rest-route-artifact.py:41` and the
  special-case row at `:327`/`:329`. Once those move to `REMOVED`, the registration at
  `auth/routes.rs:21` and its handler are droppable from this lane, and that is the first row of the
  35 that can actually close.

No registration was dropped in this commit: 34 of 35 paths still have a live harness leg, and this
lane does not own `rust/tools/**`.
