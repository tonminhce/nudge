# drop-4 (2026-12-05) — REST auth registrations moved onto their metadata carriers

Base at authoring time: `feature/auth-transport-2` tip `82935e98` (already folded into
`origin/main` `882ee302`). Reference probed read-only over its `/metadata` plane; no reference row was
written by any probe in this directory (every mutation probe either failed validation by construction or
was a query).

## What this batch drops, and the carrier each one moves to

| dropped REST registration | metadata carrier (dispatch arm in `rust/crates/server/src/metadata/api/handlers.rs`) | reference evidence |
| --- | --- | --- |
| `POST /auth/api-keys` | `"createApiKey" if !ctx.is_query => create_api_key_root(ctx).await` | `ref-roots-2026-12-05.txt` — `createApiKey` declared; the REST path 404s on the reference (`ref-drop-paths-2026-12-05.txt`) |
| `POST /auth/api-keys/token` | `"generateApiKeyToken" if !ctx.is_query => generate_api_key_token_root(ctx).await` | `generateApiKeyToken` declared, argument shape in `ref-carrier-signatures-2026-12-05.txt` |
| `POST /auth/api-keys/revoke` | `"revokeApiKey" if !ctx.is_query => revoke_api_key_root(ctx).await` | `revokeApiKey` declared; REST path 404 on the reference |
| `POST /auth/workspace-invitations/delete` | `"deleteWorkspaceInvitation" if !ctx.is_query => delete_workspace_invitation_root(ctx).await` | `deleteWorkspaceInvitation` declared with the `appTokenId: String!` argument (validation refusal, not introspection) |
| `GET /auth/otp/backup-codes/status` | `"twoFactorAuthenticationBackupCodeStatus" if ctx.is_query =>` | `twoFactorAuthenticationBackupCodeStatus` declared |
| `POST /auth/otp/method/delete` | `"deleteTwoFactorAuthenticationMethod" if !ctx.is_query =>` | `deleteTwoFactorAuthenticationMethod` declared, argument `twoFactorAuthenticationMethodId: UUID!` |

Dead code removed with the registrations: the three `routes.rs` handlers plus their `AuthContext`
import, `ApiKeyTokenInput` and `RevokeApiKeyInput` in `api_keys.rs`, `backup_codes_status` /
`method_delete` and `DeleteMethodInput` in `two_factor.rs`, and the `delete_invitation` handler in
`account_tokens.rs` (the shared `delete_workspace_invitation` implementation stays — the metadata root
calls it).

## Suite legs carried with the registrations (same commit)

`rust/tools/**` edits are limited to the legs that call a path this branch drops:

- `rust/tools/auth-e2e.sh` — new `md_*` consts/helpers in the existing idiom (`CREATE_API_KEY_QUERY`,
  `API_KEY_TOKEN_QUERY`, `REVOKE_API_KEY_QUERY`, `DELETE_INVITATION_QUERY`, `BACKUP_CODE_STATUS_QUERY`,
  `DELETE_TFA_METHOD_QUERY`; `md_create_api_key`, `md_api_key_token`, `md_revoke_api_key`,
  `md_delete_invitation`, `md_backup_code_status`, `md_delete_tfa_method`), then the api-key family
  (create ×4, token ×3, revoke, unknown-role, no-auth), the invitation-delete legs and the backup-code
  status / method-delete legs. Metadata answers HTTP 200 for refusals, so those decisions read
  `graphql_error_code()` / payload greps instead of the status.
- `rust/tools/e2e/workspace-lifecycle.inc.sh:110`–`:116` — create api key + mint token on the carriers.
- `rust/tools/e2e/account-tokens.inc.sh:257`, `:261` — invitation delete on the carrier.
- `rust/tools/e2e/two-factor.inc.sh:78`, `:138`, `:151`, `:155` — backup-code status and method delete.

## Legs deliberately NOT moved (carrier is not equivalent, measured)

- `/auth/sign-out` (`auth-e2e.sh:384`) — the metadata `signOut` arm passes `None` as the session token
  (`handlers.rs:2657`) and `session.rs:980`–`:982` only revokes a session for `Some`, and the metadata
  plane emits no `Set-Cookie`, so a moved leg would assert a cookie clear that cannot happen. Route kept.
- `findWorkspaceInvitations` — bare stub root (`service.rs:13470`, no dispatch arm before the stub
  fallthrough at `handlers.rs:285`); the 9 POST + 3 GET `/auth/workspace-invitations` legs stay on REST.
- `generateTwoFactorAuthenticationBackupCodes` (`service.rs:14225`) and
  `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` (`service.rs:14250`) — no dispatch arm, so
  `/auth/otp/backup-codes` and `/auth/otp/recovery/tokens` (two-factor.inc.sh `:133`, `:144`, `:147`) stay.
- `account-tokens.inc.sh:252`, `:265` — same stubbed roots.

## Error-contract row (resend invitation, dead appToken)

Both sides measured, port from `rust/parity/auth-transport-2/resend-2026-12-05/port-resend-2026-12-05.txt`,
reference read-only (`/tmp/at-ref-apptoken-2026-12-05.txt`, rerun byte-identical):

| case | reference | port |
| --- | --- | --- |
| `resendWorkspaceInvitation` dead uuid | `http 200`, `code=INTERNAL_SERVER_ERROR`, **no `subCode`**, `message="Invalid appToken"`, `extensions.userFriendlyMessage` present (captured truncated at `Ther…`) | `http 200`, `code=INTERNAL_SERVER_ERROR`, `subCode=INVALID_INVITATION`, `message="Invalid appToken"` |
| `resendWorkspaceInvitation` non-uuid string | `http 200`, `code=INTERNAL_SERVER_ERROR`, no `subCode`, `message=invalid input syntax for type uuid: "not-a-uuid"` | `http 200`, same code, same raw Postgres message |
| anonymous | `http 200`, `code=UNAUTHENTICATED`, `subCode=UNAUTHENTICATED`, `message="Missing authentication token"` | same |

So the non-uuid and anonymous cases already agree; the only divergence is the port's extra
`extensions.subCode = "INVALID_INVITATION"`, written by the fallthrough `mapped.with_sub_code(error.code)`
at `rust/crates/server/src/metadata/api.rs:112` from `AuthError::new(403, "INVALID_INVITATION", …)` at
`rust/crates/server/src/auth/account_tokens.rs:1553` and `:1556`. The reference does **not** answer
`BAD_USER_INPUT` for any of these — its `BAD_USER_INPUT` only appears for a genuinely missing required
variable. The port's friendly-message text lives at
`rust/crates/server/src/metadata/api/handlers.rs:2079`.


## Pin note

Three new absence-plus-carrier pins (`routes.rs`, `two_factor.rs`, `account_tokens.rs`) follow the
existing `include_str!` idiom. Two pre-existing positive assertions in
`the_resend_invitation_flow_is_routed_on_the_metadata_plane_only` and
`the_delete_invitation_flow_is_routed_on_the_metadata_plane_only` read the whole file (`source`), which
makes them true from their own literal; they now read the region before `#[cfg(test)]` (`product`).

## Status of the checks

`rustfmt --check` clean on the four edited `.rs`; all four shell files pass `sh -n`; a python re-run of
every assertion in the three pins against the tree reads 0 failures (that is a text check, not a cargo
run), and the same re-read after merging `origin/main` `882ee302` still reads 0 — the merge neither
re-registered a dropped route nor re-worded any carrier arm these pins match.

### The `carriers-full` suite run is an environment event, not a verdict

`drop4-suite-run.sh carriers-full` booted the 11:11 binary (built before this batch's drops) on the
shared `nudge_ui_parity` and reported **378 checks / 62 failures**
(`/tmp/drop4-suite-carriers-full.log`). Its boot log carries
**6 × `terminating connection due to administrator command`** plus
`workspace standard object seeding failed after activation` at 05:35:34Z: a peer recreated the database
under the run. That explains the shape of the red — `roles listed` passes on status while
`roles listed without error` and `admin role found` fail, so the api-key legs receive an empty `roleId`
and the whole family cascades (`create answered without error`, `key id present`, `token present`,
`revokedAt set`). The same labels pass on the 2026-12-04 tracked runs with an intact database, so this is
not evidence that the carriers are broken — and it is not evidence that they work either. The verdict
needs a rebuild from this tree plus a run whose schema stamps agree before and after.

Still pending after the rebuild: `cargo fmt --check`, `cargo clippy -j 2 -p nudge-server --all-targets
-- -D warnings`, `cargo test -p nudge-server --lib -- auth::`, the carrier-absence flips, the booted 404
capture for the six dropped paths, and a clean `auth-e2e.sh` run.

