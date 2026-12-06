# PARKED 2026-12-05T16:30Z - the uncommitted carrier-arm + mcp block

Stopped on the coordinator's order: batch BL's gate is running on `main` while the build window was
being renegotiated, and an uncommitted source delta in this worktree would have produced a red that
the gate attributes to my code. No source file was edited after the stop. Nothing was committed,
nothing was pushed.

## 1. Where the work is

| | |
| --- | --- |
| worktree | `.worktrees/meta-converge` |
| branch | `feature/meta-converge-2` |
| local HEAD | `24b71ff4` |
| `git ls-remote origin feature/meta-converge-2` | `24b71ff4b21ea6b0a36f443f6a9c49ddca5bbbfa` |

The coordinator's note said `24b71ff4` was a ready commit **not** on the remote. Measured otherwise:
the remote tip equals local HEAD, so `24b71ff4` is already pushed. What is not on the remote is the
**uncommitted** block below - that is the real delta, and it is also what carries the compile fixes
for `24b71ff4`'s carrier pin (that pushed tip does not build its lib-test target).

Uncommitted delta (`git diff --stat`, taken 16:30Z):

```
 rust/crates/server/src/auth/two_factor.rs          |   2 +-
 rust/crates/server/src/metadata/api/handlers.rs    | 508 ++++++++++++++++++++-
 rust/crates/server/src/metadata/api/selection.rs   | 150 ++++++
 rust/crates/server/src/metadata/api/service.rs     | 328 ++++++++++++-
 rust/parity/meta-converge-2/CENSUS.md              | 119 +++++
 .../initiateOTPProvisioning/README.md              |  14 +-
 6 files changed, 1103 insertions(+), 18 deletions(-)
```

plus 17 untracked files under `carrier-arm-2026-12-05/` and `mcp-type-gate/`.

## 2. Per-file inventory - what it adds, which leg it serves, measured status

`build rc` here means `cargo check -p nudge-server --all-targets` with
`CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge`, `-j 1`. One such pass finished clean on this
tree earlier today; **it has not been re-run after the last edit**, so every source file below is
compile-stale as of 16:30Z. No `cargo test` has been run against the arming block at all.

### `rust/crates/server/src/auth/two_factor.rs` (+2/-1)
- Adds `pub(crate)` to `assert_fresh_step_up` (:835). No behaviour change.
- Serves: the verify-OTP and backup-codes carriers, which must run the same step-up guard the REST
  route runs, so their `STEP_UP_AUTHENTICATION_REQUIRED` refusals cannot diverge from REST.
- Status: build rc unmeasured (part of the un-rechecked tree); no flip leg of its own (its flip is
  the F8/T6-style literal removal inside the caller arms).

### `rust/crates/server/src/metadata/api/handlers.rs` (+508)
- Seven carrier arms inserted before the `stub_root` fallthrough in `dispatch`:
  `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`, `generateTwoFactorAuthenticationBackupCodes`,
  `generateTwoFactorAuthenticationRecoveryCode` (`if !ctx.is_query`), `findWorkspaceInvitations`
  (`if ctx.is_query`), `activateWorkspace`, `impersonate`, `stopImpersonation` (`if !ctx.is_query`).
- Eight new root fns: `carrier_principal` (shared bearer/workspace resolution),
  `verify_two_factor_method_root`, `generate_two_factor_backup_codes_root`,
  `generate_two_factor_recovery_code_root`, `find_workspace_invitations_root`, `activate_workspace_root`,
  `impersonate_root`, `stop_impersonation_root`. Each delegates to the same service the REST route uses
  (`two_factor::validate_strategy`, `issue_backup_codes`, `generate_recovery_code_for_target`,
  `account_tokens::find_workspace_invitations`, `workspace_lifecycle::activate_workspace`,
  `workspace_lifecycle::impersonate`).
- New import `crate::auth::error::MISSING_AUTHENTICATION_TOKEN`.
- New pin `the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults` (db_test,
  9 legs). **Never executed.** It therefore contains the framing defect the coordinator named: the
  `impersonate` refusal leg asserts message equality against `"Unauthorized access."`, but the port's
  own chain yields a different prose at two points - `carrier_principal` emits `Missing authentication
  token` and the auth carrier emits `Unauthorized access.`. The pin as written can fail on prose while
  the code and the `data: null` framing are both right.
- Status: no build rc since the arming edits; no pin rc; no flip rc.

### `rust/crates/server/src/metadata/api/service.rs` (+328)
- The mcp half (Tier-2 row 2): `IS_MCP_SERVERS_ENABLED`, `feature_flag_gated_stub_root`,
  `feature_flag_denial`, the STUB_ROOTS entries for the mcp roots, and the two pins
  `the_mcp_feature_flag_gate_covers_the_measured_roots_and_claims_no_more` /
  `the_mcp_stub_roots_answer_the_flag_gate_then_their_declared_defaults`.
- The framing half: `carrier_null_data_root` (the 7 armed roots), `carrier_denial_carries_null_data`
  (UNAUTHENTICATED / BAD_USER_INPUT / FORBIDDEN) and the early return inside
  `guard_denial_carries_null_data`; plus the static pin
  `the_armed_auth_carriers_are_the_only_roots_the_null_data_framing_covers`.
- Status: the static framing pin passed once (`1 passed`) as a non-db run. The mcp pins were green in
  the mcp suite's `BASELINE_RC=0`. The framing rule is what F8 flips.

### `rust/crates/server/src/metadata/api/selection.rs` (+150)
- Tier-2 row 1: the `McpServerTool` type declaration (fields `annotations`, `description`,
  `inputSchema`, `name`), the `McpServer.tools -> [McpServerTool!]!` edge, the
  `("McpServerTool", "annotations", "JSON")` field row, and the three selection pins
  `the_metadata_plane_declares_mcp_server_tool_the_way_the_reference_does`,
  `the_mcp_tool_selection_errors_match_the_measured_reference_frames`,
  `the_mcp_roots_declare_the_probed_reference_argument_shapes`.
- Evidence captured in `mcp-type-gate/` (`type-presence.json`, `McpServerTool.{port,ref}.json`) from the
  tier-2 AI/MCP census.
- Status: the three pins were green at `BASELINE_RC=0`; flips T1-T5/T7 measured `rc=101` in an earlier
  pass whose log was then truncated by a re-launch (see 4).

### `rust/parity/meta-converge-2/CENSUS.md` (+119) and `initiateOTPProvisioning/README.md` (+14/-…)
- Docs only: the arm census refresh, the flip table, and the OTP reservation note. No code effect.
- `carrier-arm-2026-12-05/README.md` (untracked) documents the reference frames and the arm/delegation
  table - and contains the wrong claim corrected in 3 below.

## 3. Correction: `getAuthTokensFromOTP` and `getAuthTokensFromTwoFactorAuthenticationRecoveryCode`

My `carrier-arm-2026-12-05/README.md` filed `getAuthTokensFromOTP` under "deliberately NOT armed (a
second issuer)". Both halves of that are wrong and the doc must say what the code says:

- They **are** in `STUB_ROOTS` on the carrier plane: `service.rs:14567` (`getAuthTokensFromOTP` ->
  `AuthTokens!`) and `service.rs:14577` (`getAuthTokensFromTwoFactorAuthenticationRecoveryCode` ->
  `TwoFactorAuthenticationRecoveryCodeRedemption!`). So a request that reaches the carrier plane through
  `dispatch` answers the declared default. The coordinator is right that they are gaps.
- They are **not** absent from the port: `dispatch_public` already carries real implementations at
  `handlers.rs:1486` and `handlers.rs:1487`, backed by `get_auth_tokens_from_otp_root` (:2440, which
  calls `crate::auth::two_factor::get_auth_tokens_from_otp`, itself at `auth/two_factor.rs:1242`) and
  `get_auth_tokens_from_two_factor_authentication_recovery_code_root`. Existing pin legs already exercise
  both: `handlers.rs:7658` and `handlers.rs:7662`.
- The auth lane's census rows read them as `ANSWERED | ... : STUB-ONLY | BLOCKED-STUB`
  (`rust/parity/auth-transport-2/census.md` rows 29 and 30) - that verdict is the carrier-plane status,
  and it is the reason an arm is still needed.

Ready spec (not applied, this is a source edit): add two `!ctx.is_query` arms in `dispatch`, ahead of the
`stub_root` fallthrough, that delegate to the already-tested service call. The two public root fns take
`(state, selection, variables)`, so the carrier arms need either a small `ctx`-shaped adapter or a direct
call into `two_factor::get_auth_tokens_from_otp` with the principal from `carrier_principal`. The pin legs
must assert **code + `data: null`**, not prose, per 4. These two joins close the `getAuthTokensFromOTP`
and recovery-code rows for the auth lane's `e2e/two-factor.inc.sh` legs.

## 4. The framing fix that must land before any pin run

In `the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults`, every refusal leg
asserts code + null data; drop message equality. The null-data rule is the contract being pinned; the
message prose is a chain detail that legitimately differs (`carrier_principal` -> `Missing authentication
token`, the auth carrier -> `Unauthorized access.`). The legs to change are the `impersonate` refusal
leg and any other leg currently matching on `message`.

## 5. Flip state as of the stop

- Driver: `/tmp/mc-flip-arm.sh` (baseline, F1-F7 remove-one-arm, F8 remove the null-data early return,
  T10 impersonation literal, T12b the **re-anchored** reservation leg, restore check). F9 was deleted
  before any run: it removed an `assert!` from inside the pin, which tests my test rather than the
  product.
- **The arm driver has never run. Zero F-leg rcs exist.**
- `/tmp/mc-flip-suite.sh` (the mcp/OTP driver, PID 87724) died mid-run; cargo/rustc counts now 0.
  Recovered markers from `/tmp/mc-flip-mcp.log`: `BASELINE_RC=0`, `FLIP_RC_T12=0`,
  `FAILED_LEGS_T12=0`. `FLIP_RC_T12=0` is not a pass - it is the known **vacuous** leg: T12 removed the
  post-write recovery double-check, which a single request cannot reach, so nothing pinned observed it.
  `T12b` re-anchors the flip onto the pre-write guard.
- Per-leg artifacts that survive on disk: `/tmp/mc-flip-T10.log` (1 `--- FAILED`, i.e. T10 bit) and
  `/tmp/mc-flip-T12.log` (`test result: ok`, the vacuity above). **The T1-T9/T11 markers are lost** -
  the re-launch truncated the log with `: > "$LOG"` - so their `rc=101` values are recollection, not
  current evidence, and the whole T-set must be re-run to make the mcp rows defensible.
- Tree integrity after the kill: verified read-only. No flip literal is stuck in the tree
  (`mcp servers are not available`, `neverAGateRoot`, `NO_SUCH_PROVIDER` -> 0 hits; the single
  `McpServerToolX` hit is `selection.rs:16748`, a pin deliberately probing an absent type name). All
  seven arms and both framing helpers are present. `service.rs`/`handlers.rs` differing from
  `/tmp/mc-flip-backup/` is the backups being stale (15234 vs 15315 and 10965 vs 11444 lines), i.e.
  pre-arming copies - not damage.

## 6. What a resumer must do, in order

1. Fix the framing assertions (4), arm the two issuer roots (3).
2. `cargo check -p nudge-server --all-targets` then the pin run - in the window, never beside a live
   `test-workspace.sh`.
3. Run `/tmp/mc-flip-arm.sh` (F1-F8, T10, T12b) and re-run the mcp T-set for real markers.
4. `cargo fmt --all --check` + `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings`.
5. Re-measure the arm census on the committed tip (`REFS=HEAD bash
   rust/parity/auth-transport-2/pins-flip-2026-12-05/arm-census.sh`) - the census greps committed trees,
   so it reads NO-ARM for uncommitted arms and must run after the commit.
6. Append the CENSUS.md section (flip rcs, matched-leg counts, env fingerprint, non-vacuity control),
   commit, then fast-forward push. Never force.
