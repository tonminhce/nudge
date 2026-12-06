# Step (2): the /auth/otp trio leaves the REST plane (2026-12-06)

Lane tip for this step: `a7921c83` on `feature/auth-transport-2` (parent `124e20b3` = merge of
`origin/main` `5ac50661`). Three published ledger rows are in scope:
`rest | route-extra | rest-route-extra` for `/auth/otp/verify`, `/auth/otp/backup-codes`,
`/auth/otp/recovery/generate`, anchored at `two_factor.rs:1545/1546/1547` (UI_PARITY.md:6963-6965).

## What left the product

`crates/server/src/auth/two_factor.rs`:

- the three `.route(...)` registrations (`router()` now returns `Router::new()` and stays merged at
  `auth/routes.rs:22`);
- `verify_method`, `backup_codes_generate`, `recovery_generate` - dead once the registrations went;
- `VerifyMethodInput`, `RecoveryTargetInput` - body DTOs that existed only to deserialize those routes;
- `authenticated_user_id` and the `axum::extract::State`, `axum::routing::post`, `axum::Json`,
  `serde::Deserialize`, `super::middleware::AuthContext` imports it alone needed.

`crates/server/src/auth/routes.rs`: the three paths moved out of
`every_still_mounted_auth_path_answers_a_handler_frame_not_the_cannot_route_one` and into the
`dropped` array of `a_dropped_auth_path_answers_the_reference_cannot_route_frame`, plus one live
`assert_cannot_route_frame` leg per path (`auth_otp_verify_answers_the_reference_frame`,
`auth_otp_backup_codes_answers_the_reference_frame`, `auth_otp_recovery_generate_answers_the_reference_frame`),
each over GET and POST.

## Two-sided: what the reference answers

`ref-18-paths-2026-12-05.txt:18-27` (anonymous, so a dead token cannot fake it):

| path | reference |
| --- | --- |
| `/auth/otp/verify` | 404 `{"message":"Cannot GET /auth/otp/verify","error":"Not Found","statusCode":404}` / same for POST |
| `/auth/otp/backup-codes` | 404 `Cannot GET`/`Cannot POST` frame |
| `/auth/otp/recovery/generate` | 404 `Cannot GET`/`Cannot POST` frame |

The carrier contract the flows move onto is the reference's own shape
(`parity/metadata-stub-arms-2026-12-05/legs-reference-shapes.txt:14,24,30`):
`verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp: String!) -> {success, backupCodes}`,
`generateTwoFactorAuthenticationBackupCodes(otp: String) -> {backupCodes}`,
`generateTwoFactorAuthenticationRecoveryCode(userId: UUID!, otp: String) -> {recoveryCode, expiresAt}`.

## Port side, measured on a booted lane server (drop4-suite-otp-probe2-2026-12-06.log)

| carrier leg | port answer |
| --- | --- |
| verify, no method enrolled | 200 `errors[0].message = "Two Factor Authentication Method not found."`, `code INTERNAL_SERVER_ERROR`, no subCode |
| verify, wrong otp | 200 `message "Invalid OTP"`, `subCode INVALID_OTP`, `code BAD_USER_INPUT` - matches the reference frame at legs-reference-answers.txt:53 |
| verify, correct otp | 200 `{success: true, backupCodes: [10 codes]}` |
| recovery for self | 200 `message "A recovery code cannot be generated for yourself"`, `code INTERNAL_SERVER_ERROR`, no subCode |
| recovery for an unknown user, bad otp | 200 `subCode INVALID_OTP` (step-up checked before the target) |
| backup-codes with a fresh otp | 200 `{backupCodes: [10 codes]}` |

## Legs carried over (tools/e2e/two-factor.inc.sh)

| was | now |
| --- | --- |
| `post /auth/otp/verify {"otp":…}` + `extract twoFactorAuthenticationMethodId` | `md_verify_otp` + `check_value "  verify answered without error"`; the method id is read from `core."twoFactorAuthenticationMethod"` exactly the way `find_verified_method_id` (two_factor.rs) selects it, because the reference's verify DTO has no method-id field |
| `post /auth/otp/recovery/generate …` + 403 + `error_code == RECOVERY_CODE_TARGET_NOT_ALLOWED` | `md_otp_recovery_code` + `check_value "  self-target refusal"` on the refusal text |
| `post /auth/otp/backup-codes …` + 200 | `md_otp_backup_codes` + `check_value "  regeneration answered without error"` |
| `post /auth/otp/verify {"otp":"000000"}` + 403 + `error_code == INVALID_CONFIGURATION` | `md_verify_otp` + `check_value "  method-not-found refusal"` on the refusal text |

## Gate legs

`FMT_RC=0 diff_lines=0`, `CLIPPY_RC=0 error_lines=0` (so nothing dead remains under `-D warnings`),
`TEST_TFA_RC=0` - 21 passed / 0 failed, `TEST_ROUTES_RC=0` - 32 passed / 0 failed (the three new live
404 legs plus the aggregate guard), `PIN_RC=0` for
`the_otp_verify_backup_code_and_recovery_flows_are_routed_on_the_metadata_plane_only`.

## Battery, with the attribution control

| run | tree | result | stamps |
| --- | --- | --- | --- |
| `otp-drop-2026-12-06` | `a7921c83` (main merged, trio dropped) | 441 checks / 26 failures | `ENV_EVENT=0`, `CORE_TABLES=85`, `WS_SCHEMAS=50->60`, `DB_ADMIN_KILL_LINES=0` |
| `otp-ctl-2026-12-06` | `124e20b3` (main merged, trio still mounted) | 439 checks / 26 failures | `ENV_EVENT=0`, `CORE_TABLES=85`, `WS_SCHEMAS=60->70`, `DB_ADMIN_KILL_LINES=0` |

The two FAIL label sets are identical (`comm -3` empty over 25 distinct labels), so the plane shift
costs nothing; the +2 checks are the two new sub-assertions. Against the pre-merge baseline
(447/18, `/tmp/drop4-suite-guard-check-2026-12-06.log`, run at 18:36 while the tip was still
`03655d9f` and the merge landed at 18:42) the battery gained 7 labels - `invalid recovery code` x2,
`revoked code refusal`, `limit reached code`, `replay reports already verified`,
`already verified code`, `supersede reason named`, `mint refused the expired key` - and every one of
them is an `error_sub_code()` comparison in a family this step did not touch. They arrived with
`origin/main`.

## The blocker this exposes, and whose region it is

`metadata/api.rs:84 GraphQlError::from_auth_error` ends at `:121` with `_ => Self::internal(message)`,
so an auth code with no explicit arm loses both its `code` and its `subCode` on the carrier plane.
Measured here: `RECOVERY_CODE_TARGET_NOT_ALLOWED` and `INVALID_CONFIGURATION` arrive as
`INTERNAL_SERVER_ERROR` with no subCode. Measured in the battery: the same flattening now eats
`INVALID_RECOVERY_CODE`, `LIMIT_REACHED`, `EMAIL_ALREADY_VERIFIED`, `SESSION_SUPERSEDED` and
`API_KEY_EXPIRED` in four other families.

The migrated legs therefore assert the refusal **text**, not a token the port no longer emits - the
alternative is asserting `INTERNAL_SERVER_ERROR`, which would name nothing. The mapping fix belongs
to `metadata/api/*`, which the coordinator ruled to the meta-converge lane
(`parity/coordinator/briefs-2026-12-06.md:200-223` analyses the same class and says "do not weaken the
assertion"), so it is reported rather than patched here. Once the arms exist, these six legs can go
back to pinning their codes.

Two measured refinements, so the report does not over-claim where the fault sits:

- the catch-all is not new. `git show 2d272aa1:rust/crates/server/src/metadata/api.rs` - the tip the
  2026-12-04 capture was taken on - already ends `from_auth_error` with `_ => Self::internal(message)`
  at `:102`, and that file names none of the five codes. Yet
  `parity/auth-transport-2/legs/reset-verify-roots-2026-12-04.json` (port server on :3047,
  `transport: graphql`) carries `errors[0].extensions.subCode = LIMIT_REACHED` and
  `EMAIL_ALREADY_VERIFIED`. So the subCodes used to reach the frame from a call site, and the change
  that lost them is inside `origin/main`'s 227 commits rather than in the catch-all itself. Which call
  site is not attributed here; the five names are still emitted as `AuthError` codes by
  `auth/account_tokens.rs`, `auth/two_factor.rs`, `auth/session.rs` and `auth/api_keys.rs`.
- the two OTP refusal frames have no reference half. Observing "verify with no method enrolled" or
  "recovery code for yourself" on the reference requires enrolling a method and then revoking it, or
  minting a recovery code - writes to the read-only host. That leg is a CEILING with the reason named,
  not a claim that the reference agrees.

## Flip verdicts

Each flip was applied by python in place and reversed by the same script (`otp-flip.sh`,
`otp-flip3.sh`); no `git checkout` touched the tree, which held the uncommitted work. `RAN` is the
count of `test ` lines, so `RAN>0` with a panic line distinguishes a real bite from a compile failure.

| flip | edit | pin | rc | panic |
| --- | --- | --- | --- | --- |
| f1 | `let _marker = "/auth/otp/verify";` inside `pub fn router()` | `the_otp_verify_backup_code_and_recovery_flows...` | 101 | `two_factor.rs:1899` - "the REST /auth/otp/verify route must stay dropped" |
| f2 | `#[allow(dead_code)] async fn verify_method() {}` above the router | same pin | 101 | `two_factor.rs:1917` - "existed only to serve the dropped REST routes" |
| f3 | carrier arm rewritten to `... => {` (one space removed) | same pin | 101 | `two_factor.rs:1924` - "the route was dropped in favour of this carrier arm" |
| f4 | `pub async fn  validate_strategy(` (double space) | same pin | 101 | `two_factor.rs:1945` - "the shared implementation the metadata carrier calls must survive" |
| f5 | `.route("/auth/otp/verify", get(...))` re-registered on `routes.rs` | `auth_otp_verify_answers_the_reference_frame` | 101 | `routes.rs:541` - `assertion left == right failed` (the status is no longer 404) |
| f5b | same re-registration | `a_dropped_auth_path_answers_the_reference_cannot_route_frame` | 101 | `routes.rs:475` - names `/auth/otp/verify` as registered again |

After every reversal: `CONTROL_RC=0`, `CONTROL2_RC=0`, `CONTROL3_RC=0` with `failed=0`.

One attempt was not a verdict and is recorded as such: the first pass of f5/f5b reported `rc=101` with
`RAN=0` and no panic - `cargo` failed to create
`/tmp/nudge-target-auth-transport/debug/.fingerprint/nudge-server-.../output-test-lib-nudge_server`
while a peer `cargo build -p nudge-server --bin nudge-server` was writing the same directory. Re-run on
an idle box (`cargo=0 rustc=0`) produced the two bites above.
