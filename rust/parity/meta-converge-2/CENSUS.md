# Metadata-plane arm census — meta-converge-2 (2026-12-05)

Derived from code, not from a relay. Reproduce with:

```
python3 rust/parity/meta-converge-2/census-arms.py --watch <names>
REF_HOST=ws-17jjf9u2w16ju9hkk0noxopgi python3 rust/parity/meta-converge-2/capture-reference-frames.py
```

## Served vs armed (operation_kind.rs `roots_of_kind` = ROOT_KINDS ∪ STUB_ROOTS)

| set | count |
| --- | --- |
| served roots (ROOT_KINDS + STUB_ROOTS) | 479 |
| armed roots (a `dispatch(ctx)` or `dispatch_public` arm, both spellings) | 160 |
| public-listed roots (`PUBLIC_AUTH_ROOT_FIELDS`) | 18 |
| served **and** unarmed | 320 |

**320 is not a backlog.** STUB_ROOTS carries 341 rows that answer the stub node
on purpose (the differ scores those as `route-extra`/`op-extra` surface, not a
runtime refusal). "Unarmed" only means "no real arm yet", so the actionable set
is the auth carriers below, which the coordinator scoped to eleven.

## The eleven — proved served + unarmed on tip 9303c932

Census output (`--watch`) reports all eleven `served / unarmed`, and correctly
reports the previously-armed seven (`deleteTwoFactorAuthenticationMethod`,
`createApiKey`, `generateApiKeyToken`, `revokeApiKey`, `deleteWorkspaceInvitation`,
`twoFactorAuthenticationBackupCodeStatus`, `sendInvitations`,
`initiateOTPProvisioningForAuthenticatedUser`, `getAuthTokensFromLoginToken`,
`signIn`) as `armed` — so the parser sees BOTH the `CONST_FIELD =>` form and the
guarded `"name" if !ctx.is_query =>` form.

## Live reference frames (read-only, invalid-by-construction, :3001 up)

Introspection is disabled on the reference, so the frames are live-operation
answers, not `__type`. `setCookie=no` everywhere an anonymous caller is refused.

### Family A — loginToken resolver reached WITHOUT a bearer

| root | reference code | reference message |
| --- | --- | --- |
| getAuthTokensFromOTP | UNAUTHENTICATED | `Token invalid.` |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | UNAUTHENTICATED | `Token invalid.` |
| initiateOTPProvisioning | UNAUTHENTICATED | `Token invalid.` |
| getAuthTokensFromSSOExchangeToken | BAD_USER_INPUT | `Invalid SSO exchange token` |
| signUpInWorkspace | BAD_USER_INPUT | `email must be an email` |

These refuse at the **resolver** (it reads the loginToken/email argument), not at
a bearer gate. They belong on `dispatch_public` (api.rs:662 routes a public root
to `dispatch_public` **before** the bearer resolution at :669). getAuthTokensFromSSOExchangeToken
is the pattern: it was already in `PUBLIC_AUTH_ROOT_FIELDS` but had no arm, so it
hit the `_ =>` fallthrough and answered `UNAUTHENTICATED "Missing authentication
token"` — the wrong frame. **Armed in commit `ee6fa577`** to match the reference's
BAD_USER_INPUT frame; delegates `consume_sso_exchange_token` →
`issue_workspace_agnostic_token` + `issue_refresh_token` → `token_pair_node`,
mirroring the existing `verifyEmailAndGetLoginToken` assembly.

### Family B — bearer required (reference guards with a session token)

| root | reference code | reference message |
| --- | --- | --- |
| generateTwoFactorAuthenticationRecoveryCode | UNAUTHENTICATED | `Missing authentication token` |
| generateTwoFactorAuthenticationBackupCodes | UNAUTHENTICATED | `Missing authentication token` |
| impersonate | UNAUTHENTICATED | `Missing authentication token` |
| stopImpersonation | UNAUTHENTICATED | `Missing authentication token` |
| activateWorkspace | UNAUTHENTICATED | `Missing authentication token` |
| findWorkspaceInvitations | GRAPHQL_VALIDATION_FAILED | `Cannot query field "edges" on type "WorkspaceInvitation"` |

The port already answers `Missing authentication token` for an anonymous caller
on these (bearer gate at api.rs:669 runs first), so the ANONYMOUS behaviour already
matches the reference. Arming changes only the authenticated path, whose success
would WRITE the reference (enrollment, impersonation, activation) — so the
reference side is evidence-limited to the refusal + the shape. findWorkspaceInvitations
returns a plain `[WorkspaceInvitation]` list (no relay `edges`): the port's
selection.rs shape for it must be checked against that in the window.

**Decision 5 (confirmed):** the successful path of the five Family-B roots WRITES to
the reference (enroll / generate-codes / impersonate / activate), so no success frame
is capturable read-only. A Family-B pin may therefore assert ONLY the refusal frame
(`UNAUTHENTICATED "Missing authentication token"` + `subCode` + friendly text), and
those ports already answer it via the bearer gate at api.rs:669, so they stay guarded
and their existing pins are already correct — no rewrite.

## Pin rewrites (per coordinator decision 1–2) — flip-prove pending window

Resolved by public-listing + arming the three Family-A roots on `dispatch_public`
(mirroring `getAuthTokensFromLoginToken`) and rewriting BOTH committed tests to the
MEASURED reference frame. Not deleted, not weakened to a substring, no root dropped.
Old → new pin names (for the ledger's pin-list re-anchor):

- `the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them`
  → `the_login_token_auth_roots_are_public_listed_so_the_reference_resolver_runs_for_an_anonymous_caller`
  (handlers.rs:6296) — now asserts all seven auth roots are `is_public_metadata_root_field`,
  with the OTP/recovery/provisioning group justified by the live `Token invalid.` frame.
- `a_root_the_reference_guards_is_refused_anonymously_not_answered_with_a_stub`
  → `the_anonymous_otp_and_recovery_and_provisioning_roots_answer_the_reference_token_invalid_frame`
  (handlers.rs:7311) — probes the three Family-A roots through `dispatch_public` and
  asserts the port reaches `UNAUTHENTICATED "Token invalid."` (not the header guard's
  `Missing authentication token`), plus the captured `subCode`/`userFriendlyMessage`.

Arming lives in `handlers.rs`: `PUBLIC_AUTH_ROOT_FIELDS` (+getAuthTokensFromOTP,
+getAuthTokensFromTwoFactorAuthenticationRecoveryCode, +initiateOTPProvisioning), three
`dispatch_public` arms, and three resolvers that delegate `two_factor::get_auth_tokens_from_otp`,
`two_factor::redeem_recovery_code`, and `two_factor::initiate_provisioning` — the login-token
verify in every one is `workspace_id_from_login_token`, which yields `Token invalid.` for a
bogus token, so the anonymous probe refuses at the resolver exactly like the reference.

Under the active BUILD HOLD these pins are committed but NOT yet compiled/flip-proven;
the flip (temporarily re-guard one root → see the FAILED line name the pin → restore, record
its rc) runs in the window before the batch folds.


## Per-root status

| root | status | blocker / plan |
| --- | --- | --- |
| getAuthTokensFromSSOExchangeToken | ARMED ee6fa577 | verify + flip-prove in window |
| getAuthTokensFromOTP | ARMED (public + dispatch arm, this session) | delegates `two_factor::get_auth_tokens_from_otp`; flip-prove in window |
| getAuthTokensFromTwoFactorAuthenticationRecoveryCode | ARMED (public + dispatch arm, this session) | delegates `two_factor::redeem_recovery_code`; flip-prove in window |
| initiateOTPProvisioning | ARMED (public + dispatch arm, this session) | login-token verify → decode `sub` → `two_factor::initiate_provisioning`; flip-prove in window |
| signUpInWorkspace | ARMED (refusal ladder, 2026-12-05) | See `## signUpInWorkspace armed`. The blocker below stayed true — completing the join needs the auth lane's sign-up ownership — but the FRAME defect is closed: the arm now answers the reference's measured validation ladder instead of the `_ =>` fallthrough. Original blocker: `auth/service::sign_up` always CREATES a new workspace (service.rs:115/145), and `join_workspace_if_invited` is module-private (account_tokens.rs:474), so a `pub(crate)` wrapper cannot complete it. |
| generateTwoFactorAuthenticationRecoveryCode | Family B | bearer arm; success writes reference; port-only pin |
| generateTwoFactorAuthenticationBackupCodes | Family B | same |
| impersonate | Family B | adapter over workspace_lifecycle::impersonate (pub(crate), returns Json<Value>) |
| stopImpersonation | Family B | REST handler returns a cookie-bearing Response → needs reimpl + cookie threading (overlaps BLOCK B) |
| activateWorkspace | Family B | happy frame needs a workspace-seed fixture |
| findWorkspaceInvitations | PINNED (list shape) | selection.rs:4774 already declares `[WorkspaceInvitation!]!`; added `find_workspace_invitations_publishes_the_measured_list_shape_not_a_relay_connection` (selection.rs) asserting NON_NULL→LIST→NON_NULL→OBJECT `WorkspaceInvitation` on `__type("Query")`, matching the reference's `edges`-rejection. Flip-prove in window. |

## Coordinator RELAY — delivery REFUSED, coordinator must carry from main (2026-12-05)

The coordinator asked meta-converge to relay two instructions verbatim, assuming a
top-level lane channel permits cross-session forwarding. It does NOT here: this session is
itself delegated from the coordinator turn, and `send_message_to_chat_session` returned:

> 由其他会话委派的任务必须直接执行，不能继续向其他会话转发消息。
> ("a task delegated from another session must be executed directly; you cannot forward
> messages to other sessions")

No delivery was made to `83964a70` or `fa9e2d22`. The two texts are recorded below VERBATIM
so the coordinator can carry them from the main conversation.

### TO THE CORE-INTROSPECTION LANE `83964a70`:

> MC measured both reference planes with a signed, validation-only probe: the reference
> serves `recordPermissions`, `createFileUpload` and `completeFileUpload` on /metadata and
> NOT on core (`Cannot query field`), while the PORT registers all three on the core
> transport at `query/entry/graphql.rs:3940/:3942/:3943` (arms `:3988/:3994/:4014`, schema
> decl `:5177`). The reference's core is 534 roots (116 Query + 418 Mutation) against the
> port's 538 — four extra core roots. Drop the three that the reference serves only on
> /metadata, and make `search` match the reference's PUBLICATION: served, but hidden from
> the port's core `__schema`/`__type`. Do not edit the frontend yourself:
> `front-core/src/file_upload.rs` (Endpoint::Core) and `front-app/src/record_merge.rs` are
> front-ui's files and the caller move must happen there. Evidence:
> `rust/parity/meta-converge-2/op-extra-placement/reference-placement-signed.json`. The
> differ's mis-anchored `search` row (anchored at `metadata/builders.rs:96`, which is inside
> `RESERVED_METADATA_NAME_KEYWORDS` — naming keywords, not a type) is being fixed by the
> coordinator's scoped carve-out on `rust/tools/api-surface-diff.py`; the core lane owns the
> ROOT behaviour, the instrument owns the row's scoring.

### TO THE FRONT-UI LANE `fa9e2d22`:

> The file-upload and record-permission callers must move from the core transport to
> /metadata, because the reference serves those roots on /metadata only:
> `front-core/src/file_upload.rs` (Endpoint::Core) and `front-app/src/record_merge.rs`. You
> own those files; the core lane owns the server side. Keep your UI pins measuring the
> reference's real behaviour, and keep your deliverable carrying exactly ONE marker pair
> (or none) — the splice strips any markers a lane ships and wraps exactly one pair.

## BLOCK B — session cookie: RESOLVED as two pins + an origin gate (2026-12-05)

The reference's GraphQL carriers on `/metadata` emit ZERO `Set-Cookie`: `signIn`,
`getAuthTokensFromLoginToken`, `signOut` each answer 200 with the token in the body
and `setCookieCount=0` (`session-cookie/reference-cookie-behaviour.json`). The cookie
writer is therefore DROPPED — the port already never sets a cookie on this plane.

Two-sided evidence + the two pins:

- **(a) no-cookie-on-success** — `the_metadata_sign_in_success_response_carries_the_token_in_the_body_and_no_session_cookie`
  (metadata/api.rs tests). The carrier path builds every frame through
  `graphql_json_response`, which sets only CONTENT_TYPE, so a success answer can never
  carry a Set-Cookie. Matches reference-cookie-behaviour.json `setCookieCount=0`.
- **(b) disallowed-Origin refusal** — `the_sign_in_carrier_refuses_a_disallowed_origin_with_the_reference_forbidden_frame`
  (metadata/api.rs tests), backed by the new
  `carrier_origin_rejection` helper wired into the public-root branch
  (metadata/api.rs:662) for the `signIn` carrier only (the one measured carrier).
  Reference frame (`session-cookie/reference-origin-refusal-frame.json`):
  `data:null`, `code:FORBIDDEN`, `subCode:FORBIDDEN_EXCEPTION`,
  `userFriendlyMessage:"You do not have permission to perform this action."`,
  `message:"Request origin is not allowed to receive a session cookie"`
  (`auth/session.rs:23 SESSION_COOKIE_ISSUE_FORBIDDEN_MESSAGE`). The gate calls the
  auth-lane `is_request_allowed_to_receive_session_cookie` (pub) — no auth/** file is
  written. Re-probe with `python3 session-cookie/probe-origin-frame.py`.

Only `signIn` is gated: the disallowed-Origin frame was measured for that carrier;
the exchange carriers (`getAuthTokensFromLoginToken`, the family-A roots) take origin
as a GraphQL ARGUMENT (`assert_origin_serves_workspace` → "Workspace not found") — a
different check, not the session-cookie gate, so they are untouched. Flip-prove both
pins in-window (drop the gate → the refusal pin goes red).

## DIFFER op-extra fix — behaviour probe + anchor de-mis-anchoring (2026-12-05)

Scoped carve-out on `rust/tools/api-surface-diff.py`, ONLY the core op-extra/op-missing
scoring and its anchor derivation (coordinator decision 3, condition ii).

**Behaviour probe** — `reference_serves_core_root` (read-only `post`, never a write):
a port-only core root is scored op-extra only when the reference is PROVEN not to serve
it (a live `Cannot query field "<op>"`). A root hidden from `__schema` but actually served
(the `search` publication gap) is dropped. `core_op_extra_decision(derived, serves)` is the
pure gate (derived stays; served→drop; None/inconclusive stays). Live premise
(`op-extra-placement/reference-core-behaviour.json`, read-only :3001 sign-in then /graphql):

| root | reference /graphql answer | served? |
| --- | --- | --- |
| search | `Field "search" argument "limit" ... required` (no "Cannot query field") | YES → suppressed |
| recordPermissions | `Cannot query field "recordPermissions" on type "Query"` | no → stays |
| createFileUpload | `Cannot query field "createFileUpload" on type "Query"` | no → stays |
| completeFileUpload | `Cannot query field "completeFileUpload" on type "Query"` | no → stays |

→ op-extra family **4 → 3** (search removed), exactly one row. The other 19 rows + the
family counts are unchanged by design (the probe only suppresses a root the reference
serves); a full `measure-batch-ledger.sh` confirms the identical-inventory in-window.

**Anchor fix** — `line_for` returned the FIRST arbitrary literal hit for the op token
before the surface fallback, so a core op-extra row landed on an unrelated file (the
ledger showed `metadata/builders.rs:96`; on this tree the token `search` first hits my
own `selection.rs:18244`). Now a `core` op-missing/op-extra row short-circuits to
`ANCHORS["core_sdl"]` = `query/entry/schema.rs:254` (the core SDL declaration the port
builds), attributed by surface/family, never a stray literal. This is an ANCHOR-column
correction, not a row-count change.

**Selftest rc=0 (offline, Python-only, no build):** `--introspection-selftest` now also
asserts `core_op_extra_decision` suppresses a served-but-hidden root / keeps absent +
inconclusive + derived, and that `line_for(None,"search","op-extra","core") == core_sdl`
with no `builders.rs`. `--route-selftest --enum-selftest --dispatch-clear-selftest
--differ-fidelity-selftest` all still rc=0. (`--deprecation-selftest` is rc=1 on this
tip for a pre-existing registry-count drift — untouched by this change, condition ii.)

## BLOCK B — session cookie (prep)

metadata/api has zero `Set-Cookie`; every Family-A/B anonymous refusal above came
back `setCookie=no` (a refused call sets none, as expected). The reference's cookie
attributes can only be read from a **successful** auth answer, which needs valid
credentials — deferred to the window / creds check. `session::issue_session_for_token_pair`
is the writer already used by the REST `exchange_token` (auth/sso.rs).

## FMT + anchor refresh (commit `662ff48f`)

Ran `rustfmt --edition 2021 --check` (no `rustfmt.toml` → defaults) on the three owned
`.rs`: all **parse cleanly (stderr=0, no syntax error)** and, after one fmt pass, all
`--check` rc=0. Diff scope = my 3 files only (+17/−10, mechanical re-wraps). This locks
the gate's `cargo fmt --all --check` leg offline; clippy + flip still need the window.

Refreshed pin anchors (line numbers shifted after fmt — use THESE, not the pre-fmt ones):
| pin | file:line |
| --- | --- |
| login-token roots public+listed (rewritten) | `metadata/api/handlers.rs:6295` |
| anonymous OTP/recovery/provisioning → "Token invalid." (rewritten, async) | `metadata/api/handlers.rs:7311` |
| over-served roots publish reference type text | `metadata/api/selection.rs:18201` |
| search absent from metadata Query | `metadata/api/selection.rs:18241` |
| findWorkspaceInvitations list shape (not relay) | `metadata/api/selection.rs:18254` |
| signIn success: token in body, no Set-Cookie | `metadata/api.rs:1750` |
| signIn carrier refuses disallowed Origin | `metadata/api.rs:1783` |
| origin gate helper `carrier_origin_rejection` | `metadata/api.rs:1291` |

Flip-prove (bỏ guard/cổng → FAILED gọi tên pin → restore → ghi rc) và build-prove SSO arm
vẫn **PENDING** — cửa sổ build đóng (fleet cargo/rustc còn sống). Không đo, không bịa rc.

## Window-v2 pass (2026-12-05, coordinator relaxed rule)

Merged `origin/main` `a7c30417` → merge commit `c74a84d5`. merge-tree rc=0, zero CONFLICT;
`git grep` proves my 7 pins + `carrier_origin_rejection` + 2 differ fns survive in the merged
tree (the earlier "0" was the zsh `$VAR:rust` `:r`-modifier bug, not dropped work).

**BUILD PROVEN (offline-measurable rc):** `cargo clippy -p nudge-server --all-targets -- -D warnings`
→ `CLIPPY_RC=0`, 0 errors, 0 warnings, 52.92s. Compiles+lints the merged tree incl. all pin tests.
(Ran from `rust/`, `CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge`. The very first launch hit
`CLIPPY_RC=101` = `could not find Cargo.toml` because I ran from the worktree ROOT — an env event,
not a code verdict.)

**6 pure pins — baseline:** `cargo test -p nudge-server --lib -- <6 names>` → `running 6 tests`
(multi-filter OR works), **4 passed / 2 failed**. The 2 failures are NOT a product regression and
NOT a flip: my `json!` expected literals carried a leaf `"ofType": null` the introspection query
never selects (`{ kind name }` at the terminal node), so `left`==correct list shape, `right` had a
spurious key. Fixed all 4 leaf OBJECTs (recordPermissions/createFileUpload/completeFileUpload/
WorkspaceInvitation) → commit `7ffb0fa7`. Constraint NON_NULL→LIST→NON_NULL→OBJECT unchanged.

**7311 (async OTP/recovery/provisioning "Token invalid.") is DB+redis-gated:** early-returns without
`NUDGE_TEST_DATABASE_URL`, else `migrate_core` + `AppState::connect`. Local red-then-green needs
infra-db-1 + core migrate (+ redis the AppState dials). Plan: run against a recreated
`nudge_workspace_test` with the env exported (no harness alive), else defer its runtime flip to the
canonical batch gate which exports `NUDGE_TEST_DATABASE_URL`+`TEST_REDIS_URL`. It COMPILES green now.

**DIFFER (merged tree) — all rc=0, offline:** introspection / differ-fidelity / route / batch-route /
enum / dispatch-clear. `line_for(...,op-extra|op-missing,"core")` → `ANCHORS["core_sdl"]`; the
introspection selftest asserts `"builders.rs" not in search_anchor`. So item-3 (search row off
`metadata/builders.rs:96`) is PROVEN offline.

**WINDOW NOW:** usable fine (3001–4302 MiB) but swap rose to 8462 MiB (>7000 cap) → closed on swap;
no cargo while over-cap (OOM rc=143 risk + headroom). Waiter `b8ahxvz69` re-armed on the v2 rule.
When it fires: confirm 6/6 green (post-literal-fix) → product flips (set-cookie on
`graphql_json_response`; `carrier_origin_rejection`→None; rename `"getAuthTokensFromOTP"` in the
public list value-side, length held) → revert→green → 7311 DB run → push ONE proven tip.

## Final pass (2026-12-05, build window removed by the user)

**Flip suite on tip `e0780bc3`** (`origin/main` `4a5271da` merged) —
`cargo test -p nudge-server --lib -- --test-threads 4 <ors>`,
11 targeted flips between two baselines (log `/tmp/mc-flip-suite2.log`, one `test result:` line and
exactly one `---- <pin>` name per case, so no case is a compile event):

| case | perturbation | rc | pin that went RED |
| --- | --- | --- | --- |
| baseline | none | 0 | — (8 passed) |
| f1_uploadtarget | `FileUploadTarget` → `…Probe` in the product row | 101 | `the_over_served_metadata_roots_publish_the_reference_type_text_on_their_plane` |
| f2_signedurl | `FileWithSignedUrl` → `…Probe` | 101 | same pin |
| f3_list_otp | `"getAuthTokensFromOTP"` → `…Probe` in `PUBLIC_AUTH_ROOT_FIELDS` | 101 | `the_login_token_auth_roots_are_public_listed_so_the_reference_resolver_runs_for_an_anonymous_caller` |
| f4_list_sso | `"getAuthTokensFromSSOExchangeToken"` → `…Probe` | 101 | same pin |
| f5_api | set-cookie on the success carrier **and** `carrier_origin_rejection` → `None` | 101 | both Block-B pins (`…carries_the_token_in_the_body_and_no_session_cookie`, `the_sign_in_carrier_refuses_a_disallowed_origin_with_the_reference_forbidden_frame`) |
| f7_arm_otp | arm-side rename, list value untouched, length held | 101 | `the_anonymous_otp_and_recovery_and_provisioning_roots_answer_the_reference_token_invalid_frame` |
| f8_arm_recovery | arm-side rename | 101 | same pin |
| f9_arm_provisioning | arm-side rename | 101 | same pin |
| f10_arm_sso | arm-side rename | 101 | `sso_exchange_root_reaches_its_arm_and_carries_the_reference_refusal_frame` |
| f11_search | `"search"` dropped from `CORE_QUERY_ROOT_NAMES` | 101 | `search_is_absent_from_the_metadata_query_the_way_the_reference_places_it` |
| f12_invite | list→relay Connection shape in the product | 101 | `find_workspace_invitations_publishes_the_measured_list_shape_not_a_relay_connection` |
| final | restored | 0 | — (8 passed) |

The arm cases are the non-vacuity proof the coordinator asked for: the DB-gated pin early-returns
without the harness env, so it cannot go red from a fixture edit — renaming the arm it dispatches
through is what shows the pin is wired to `dispatch_public`.

**The 7311 pin's own string flip** (`/tmp/mc-attr.log`): `FLIP_FRIENDLY_RC=101` naming
`the_anonymous_otp_and_recovery_and_provisioning_roots_answer_the_reference_token_invalid_frame`,
then `RESTORED const_clean=0`.

**Attribution of the 5 `metadata::api` module failures** (run with my fix present: 400 passed / 5
failed against `nudge_ui_parity`). On a clean `HEAD` copy (`has_fix=0`, 2 dirty paths) the **same 5**
fail (`HEAD5_RC=101`, 2705 filtered), and every panic reads
`no encryption key matches the envelope key id` — signIn at `handlers.rs:7235`, renewToken at
`:7424`, generateApiKeyToken at `:8727`, the app-tarball upload at `service.rs:9972`, and the public
roots shape at `collections.rs:712` (which asserts the reference `["Token invalid."]` frame the guard
refusal replaces). The metadata-plane parity seed never provisions an `auth_config` signing key, so
the roots 500 before reaching the assertions my pins exist to protect. `metadata::api::tests` alone:
**27 passed / 0 failed**. Not weakened, not mine — resolved or reproduced by the canonical harness.

**Differ (7/7 selftests rc=0 on the tightened instrument).** New in this pass, from today's live
probe: the op-extra behaviour leg had a blind spot. An unauthenticated request to the reference core
plane answers `Authentication required` / `UNAUTHENTICATED` for **every** root, and the old probe read
any non-`Cannot query field` body as "served" — an expired ledger token would have silently cleared
`recordPermissions`, `createFileUpload`, `completeFileUpload` and `search` in one run. Extracted
`core_root_probe_verdict(op, body)`: only `Cannot query field "<op>"` is absence, a body made entirely
of guard/server codes is `None` (row survives), a selection- or argument-level complaint plus any
populated `data` is "served". The document now uses the loop's own operation keyword, so a Mutation
root is probed as `mutation { … }` instead of a query that could never route. Six pure-verdict cases
(including guard+absence in one body) joined `--introspection-selftest`, and the three metadata-
registered roots are asserted to anchor at `ANCHORS["core_sdl"]` rather than a `selection.rs` row.

**Ledger measurement (published artifact `rust/parity/backend/api-surface-diff-2026-12-05-d4539425-seeded-ledger.md`,
21 rows / 21 groups / 0 gaps): route-extra 18, root-op-extra 3.** The three remaining op-extra rows are
`core/Query recordPermissions` (`selection.rs:4245`), `core/Mutation completeFileUpload` (`:4300`),
`core/Mutation createFileUpload` (`:4329`). Measured today against the live reference: all three are
refused on `/graphql` (`Cannot query field … on type "Query"/"Mutation"`, authenticated) and all three
are recognised on `/metadata` — exactly the type text my pins assert. So **my pins close 0 of the 3 on
their own**; they are the metadata-home evidence, and the rows fall only when the core lane drops the
registrations at `query/entry/graphql.rs:3940/:3988/:5177`, `:3942/:3994/:5359`, `:3943/:4014/:5369`.
Expected movement after both folds: **21 → 18** rows, route-extra untouched at 18, gaps 0. The
`search` row that the carve-out targeted is already gone — the published 21-row ledger carries op-extra 3
(the 4 → 3 movement the coordinator asked to see), and the re-anchor keeps it off
`metadata/builders.rs:96`.

**Merged-tree final leg** (tip `9d50666c`, `origin/main` `7f8e79fc` folded; batch BI's harness was
alive, so this is the last cargo this lane starts): `cargo fmt --all --check` **rc 0**;
`cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` **rc 0** (zero `error` lines).

**The strengthened SSO pin needs the test env or it is a vacuous green.** Run plain, it reads
`1 passed … finished in 0.00s` because `handlers.rs:7759` early-returns without
`NUDGE_TEST_DATABASE_URL`. With `NUDGE_TEST_DATABASE_URL=…/nudge_ui_parity` +
`TEST_REDIS_URL`/`TEST_METADATA_REDIS_URL` exported (`/tmp/mc-ssoenv.log`): green **rc 0** (1 passed,
0.19s), then the product-side flip — the friendly const's CONTENT only — **rc 101**, `1 failed`, the
FAILED name is exactly this pin, panic `handlers.rs:7788:9` with
`left: "Authentication failed, please sign in again now."` vs
`right: "Authentication failed, please sign in again."`; restore → green **rc 0** again. An earlier
attempt at this flip dropped the statement's `;` and returned rc 101 with **no `test result:` line** —
a compile event, not a bite; it is not counted.

### Env fingerprints for the DB-gated rows (coordinator's auditability rule)

Every case in the table above ran under the exported test env, so a reader can tell an executed body
from an early return:

- `NUDGE_TEST_DATABASE_URL=postgres://postgres:…@127.0.0.1:5432/nudge_ui_parity`
- `TEST_REDIS_URL=TEST_METADATA_REDIS_URL=redis://127.0.0.1:6379/1`
- `CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge` (never the canonical `rust/target`)

The rows whose pins are gated on that env, with the `---- <pin>` line that proves the BODY ran
(a vacuous early-return prints no FAILED line and finishes in `0.00s`):

| row | pin | gate | FAILED line recorded | run time |
| --- | --- | --- | --- | --- |
| f7/f8/f9 | `the_anonymous_otp_and_recovery_and_provisioning_roots_answer_the_reference_token_invalid_frame` (`handlers.rs:7311`) | `NUDGE_TEST_DATABASE_URL` + redis | yes, one per case (`/tmp/mc-flip-suite2.log` lines 13/15/17) | 0.12–0.15s |
| f10 | `sso_exchange_root_reaches_its_arm_and_carries_the_reference_refusal_frame` (`handlers.rs:7758`) | `NUDGE_TEST_DATABASE_URL` + redis | yes (line 19) | 0.08s |
| final-leg SSO flip | same pin, product friendly const | same env, `/tmp/mc-ssoenv.log` | yes, `handlers.rs:7788:9` with left/right quoted | 0.18s |

The same pin run **without** the env prints `1 passed … finished in 0.00s` — a FALSE GREEN, and it is
the reason the merged-tree leg was re-measured with the exports above rather than reported from the
first pass.

### Parity signing-key adoption (2026-12-05, after batch BH published)

Five `metadata::api` db legs read `nudge_ui_parity`, whose current `core."signingKey"` row (key id `c4bba86f`, `1` rows in the table) was wrapped by whichever `APP_SECRET` booted the ledger server first. `auth/signing_keys.rs::load_or_create_current_key` decrypts that row and *refuses* rather than rotating, so any test process whose config cannot name that secret dies inside `AppState::connect`. `rust/tools/pg-shared.sh::nudge_app_secret_env` already adopts that secret for the ledger instrument; the test configs now adopt it the same way instead of re-wrapping the row. **No assertion changed, and `rust/tools/seed-parity-fixture.py` was not touched** — the carve-out for that file was withdrawn.

| leg | file | config helper it boots | without `APP_SECRET` | with the adopted secret |
| --- | --- | --- | --- | --- |
| `sign_in_and_login_token_exchange_round_trip_…` | metadata/api/handlers.rs:7226 | handlers.rs:7037 `auth_config` (mine) | 101 (red) | 0 (green) |
| `the_renew_token_root_rotates_the_pair_and_re…` | metadata/api/handlers.rs:7393 | handlers.rs:7037 `auth_config` (mine) | 101 (red) | 0 (green) |
| `the_auth_root_generate_api_key_token_mints_a…` | metadata/api/handlers.rs:8697 | handlers.rs:7037 `auth_config` (mine) | 101 (red) | 0 (green) |
| `the_app_tarball_upload_denies_a_scoped_calli…` | metadata/api/service.rs:9839 | service.rs:3970 `test_config` (mine) | 101 (red) | 0 (green) |
| `public_auth_and_analytics_roots_answer_the_r…` | metadata/api/collections.rs:630 | `metadata/api/test_support.rs:29` -> `query/runner/test_support.rs:27` (NOT mine) | 101 (red) | 101 (red) |

Env: `NUDGE_TEST_DATABASE_URL=…/nudge_ui_parity`, `TEST_REDIS_URL` and `TEST_METADATA_REDIS_URL` from `nudge_redis_url_live` (db 1), `APP_SECRET` adopted from `/tmp/acs-lane.env` (sha256 fingerprint `c4bba86f`, never the value). Adoption source is the same resolver the ledger tool uses, so the tests and the instrument agree on one secret.

```
negative control (no APP_SECRET) : rc=101  matched=5  failed=5  rustc_err[E…]=0  test result: FAILED. 0 passed; 5 failed; 0 ignored; 0 measured; 2705 filtered out; finished in 5.05s
adopted secret                   : rc=101  matched=5  failed=1  rustc_err[E…]=0  test result: FAILED. 4 passed; 1 failed; 0 ignored; 0 measured; 2705 filtered out; finished in 3.18s
metadata::api unit legs          : rc=0  failed=0  rustc_err[E…]=0  test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 2670 filtered out; finished in 0.01s
cargo fmt --all --check          : rc=0
cargo clippy -D warnings         : rc=0
```

Matched counts come from the `running N tests` line, not from the exit code: `running 5 tests` for the negative control, `running 5 tests` for the adopted run. The unit module reports **40 legs, not the 27 the brief expected** — `metadata/api.rs` carries 40 `#[test]`/`#[tokio::test]` attributes on this tip, so 27 is a pre-fold figure; 40/0 is what ran here.

The negative control is the non-vacuity proof: with the secret withheld the same legs are red for the same reason they were red before the fix, so nothing was softened to buy a green. Each row's `FAILED` name is printed above, which also shows the leg body executed rather than early-returning on a missing env var.

**Still red after the adoption:** `public_auth_and_analytics_roots_answer_the_reference_shape` — and this lane stops there. The attribution is a code path, not a guess: the leg dies at `metadata/api/collections.rs:712`, which is the *success* arm of `getLoginTokenFromCredentials` (the two refusal arms just above it at `:696` and `:704` pass because they never need a key), the pin prints only error codes so the envelope text never reaches its stdout, and `metadata/api/test_support.rs:29` builds this leg's state through `seeded_workspace` -> `query/runner/test_support.rs:27`, whose `test_config` still carries `fallback_encryption_key: None`. `state.rs:45-54` fixes `raw_keys` at `AppState::connect`, so no post-connect config change can reach it — which is why the carve-out belongs to whoever owns that file. The one-line shape to hand over is `fallback_encryption_key: std::env::var("APP_SECRET").ok(),` at `rust/crates/server/src/query/runner/test_support.rs:27`; with it, every metadata leg that boots through `test_support::fixture()` inherits the parity secret and this leg goes green with no assertion touched. Cross-check that it is the same defect: the sibling leg `sign_in_and_login_token_exchange_round_trip_through_the_public_dispatch` died on the literal `no encryption key matches the envelope key id` for the identical operation before the adoption and passes after it.

#### What actually closes the three `root-op-extra` rows

None of this lane's pins closes them (measured 0/3): the rows say the **port** serves roots the reference has no counterpart for, so they clear only when the core plane stops registering them. Checked against the pushed refs rather than a session claim — `325ec7f1` is contained in `origin/feature/core-introspection-2` = `8e0f5963`, which merges onto main's `9f44e9f7` with `merge-tree` rc 0 and 0 conflicts, and on that tip main's registrations at `query/entry/graphql.rs:3940`/`:3942`/`:3943`, the dispatch arms at `:3988`/`:3994`/`:4014` and the SDL `field_entry` lines at `:5177`/`:5359`/`:5369` are gone, replaced by absence pins (`assert!(!core_root_field("recordPermissions"))` at `:8922`). So the ledger's expected movement after that fold is 21 rows -> 18, and the remaining 18 are the auth `route-extra` family.


### The fifth leg closed on main's one-line (235718a8)

The handover above was applied by the coordinator, not this lane: main's `40f29c76` put
`fallback_encryption_key: std::env::var("APP_SECRET").ok(),` at
`rust/crates/server/src/query/runner/test_support.rs:27`. After merging that tip, the same two leg
sets were re-measured on the parity database with the SAME filters and the SAME assertions.

```
tree                            : 235718a8 (origin/main is an ancestor: YES)
parity core."signingKey" kid   : c4bba86f
secret adopted from            : /tmp/acs-lane.env (sha256 c4bba86f, value never printed)
negative control (no APP_SECRET): rc=101  running 5 tests  test result: FAILED. 0 passed; 5 failed; 0 ignored; 0 measured; 2706 filtered out; finished in 2.24s  rustc_err[E…]=0  envelope_lines=4
adopted secret                 : rc=0  running 5 tests  test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 2706 filtered out; finished in 2.06s  rustc_err[E…]=0  envelope_lines=0
metadata::api::tests           : rc=0  running 40 tests  test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 2671 filtered out; finished in 0.01s
cargo fmt --all --check        : rc=0
cargo clippy -D warnings (-j 1): rc=0
```

`5 FAILED` without the secret and `5 passed / 0 failed` with it: the leg set went fully green, so the fifth
cause was the foreign `test_config` exactly as attributed, and the negative control still shows five
named `FAILED` pins with `4` envelope refusals — the one-line did not soften anything either.
`envelope_lines` is the count of the literal `no encryption key matches the envelope key id` in the
leg set's stdout: `4` withheld, `0` adopted.

### Re-derived served/armed census on this tip (the `eleven` section above is stale)

```
served roots (ROOT_KINDS + STUB_ROOTS): 479
armed roots (dispatch | dispatch_public): 163
public-listed roots: 21
UNARMED served roots: 317
```

Four of the eleven auth carriers that `## The eleven` listed as served + unarmed on `9303c932` are now
armed (`getAuthTokensFromOTP`, `getAuthTokensFromTwoFactorAuthenticationRecoveryCode`,
`initiateOTPProvisioning`, plus this lane's `getAuthTokensFromSSOExchangeToken`). The seven still
served + unarmed are `signUpInWorkspace`, `generateTwoFactorAuthenticationRecoveryCode`,
`generateTwoFactorAuthenticationBackupCodes`, `impersonate`, `stopImpersonation`, `activateWorkspace`,
`findWorkspaceInvitations`. Of those, only `signUpInWorkspace` is a live frame-class defect: it is in
`PUBLIC_AUTH_ROOT_FIELDS` (`metadata/api/handlers.rs:1432`) so `api.rs` routes it to `dispatch_public`
*before* the bearer gate, but `dispatch_public` has no arm for it, so it falls through to `_ =>` instead
of answering the reference's validation-stage `BAD_USER_INPUT` / `email must be an email`. The five
bearer-guarded roots stay evidence-limited under Decision 5 (their success path writes to the
reference), and `findWorkspaceInvitations` is a shape question — the reference returns a plain
`[WorkspaceInvitation]` list with no relay `edges`.

## Decision 5 recorded as a CEILING, not a probe (coordinator, 2026-12-05)

Five roots stay armed-but-unmeasurable on the success path, and the reason is structural rather than
a missing capture: their success branch **writes to the reference**, which this project treats as
read-only (`AGENTS.md` — `twenty_ref` is never seeded, altered, or dropped). No read-only probe can
ever observe their happy frame, so the honest state is a labelled ceiling:

| root | why the ceiling exists | what the port's contract rests on |
| --- | --- | --- |
| generateTwoFactorAuthenticationRecoveryCode | enrolling a recovery code mutates the reference's `twoFactorAuthenticationMethod` rows | source-derived: the reference's DTO + the refusal frame in `reference-frames.json` |
| generateTwoFactorAuthenticationBackupCodes | generating codes rotates the reference's backup-code set | source-derived, same |
| impersonate | impersonation writes a session/audit trail on the reference | source-derived: adapter over `workspace_lifecycle::impersonate` |
| stopImpersonation | the happy frame needs a live impersonation session and a cookie-bearing response | source-derived; overlaps BLOCK B (cookie threading) |
| activateWorkspace | activation flips `workspace."activationStatus"` on the reference | source-derived; the happy frame needs a workspace-seed fixture |

Each row's contract is therefore **LABELLED source-derived**, the ledger row stays OPEN, and the row
states why it is unmeasurable. If a port-side dry-run endpoint is ever approved — a product decision
above both lanes — its answer becomes comparable to the captured reference behaviour and the ceiling
turns into a measurement. Until then none of these five may be reported as measured, and none may be
dropped. None of them is in `PUBLIC_AUTH_ROOT_FIELDS`, so an anonymous caller does not reach
`dispatch_public` at all: the public-listing branch at `metadata/api.rs:664` skips authentication only
for listed roots, and these five fall to the bearer path and already answer
`UNAUTHENTICATED "Missing authentication token"` — which is the reference's own anonymous frame
(`reference-frames.json`, Family B table above). The adapter anchor for `impersonate` is
`auth/workspace_lifecycle.rs:1238` (`pub(crate) async fn impersonate`).

## COORDINATOR RELAY — items the coordinator must carry from main (2026-12-05)

A delegated session cannot message other sessions (platform refusal — same class as the earlier
refusal recorded above), so these are recorded verbatim for the coordinator to deliver:

1. **To the `feature/front-ui` lane's deliverable:** delete the paragraph claiming a second lane
   `feature/front-ui-redo` / `85a68c56`. That object does not exist on this machine, and the next
   ui-parity splice would copy the claim back into the ledger.
2. **For the next batch's fold:** ~~it carries all five lane tips~~ — **corrected by measurement on
   2026-12-05: all five are already in `origin/main` `a0724978`.** `git merge-base --is-ancestor <tip>
   origin/main` answers YES for auth `8673c7ac`, core `8e0f5963`, MC `b92d8c58`, front-ui `5c7789ad` and
   census `a6d4f9b8`, so batch BJ/BK already folded them (`337ddfe5` "Fold front into main", `6879b681`
   "Fold core into main"). The only unlanded material is this lane's three local commits on top of the
   merge `229cd388`. The fold target for the next batch is therefore this branch's own fast-forward tip,
   not those five.
3. **The `21 → 3` expectation is already partly spent, and the published table no longer reads 21.** On
   `origin/main` `c78d9400` the divergence table is **18 distinct `rest-route-extra` rows** (the doc's own
   line says `Rows: **18** (18 API divergences, 0 data-derived), collapsed into **18 groups**`), all on
   `/auth/*` paths — `grep -E '^\| rest ' … | grep -v /auth` returns **nothing** — and their
   `port file:line` column points only at `auth/routes.rs:18` and siblings, `auth/account_tokens.rs:58`/`:62`,
   `auth/sso.rs:135`, `auth/two_factor.rs:1782-1787`, `auth/workspace_lifecycle.rs:1577-1581`. This lane's
   files contribute none: `grep -c` inside the block for `signUpInWorkspace`, `findWorkspaceInvitations`,
   `upsertWorkspaceCustomDomain`, `revokeUploadToken`, `abortFileUpload` = **0 for each**. So the 18 close
   only when the auth lane drops its REST registrations, and this tip is expected to move **0** rows.
4. **Ledger-integrity finding for the next splice (measured on `origin/main` `c78d9400`):** the file
   carries the api-surface block **twice** — `git grep -c 'BEGIN GENERATED api-surface-diff'` = **2**,
   `'END GENERATED api-surface-diff'` = **3**. Block A = `:6921`–`:6985` labelled
   `measured 2026-12-05-a0724978-seeded`; block B = `:14819`–`:14883` labelled
   `measured 2026-12-05-bed192b6-seeded`. They are 65 lines each and differ in only three lines: the run
   label, and `:6985`, where the api-surface **END is glued to the ui-parity BEGIN on one line** — the
   defect commit `a0724978` is titled for splitting. Consequences to handle before the next re-measure: a
   naive `awk '/BEGIN GENERATED api-surface-diff/,/END GENERATED api-surface-diff/'` reads **36** rows
   because the range re-opens at the second BEGIN (that is how I briefly mis-reported the count as 36), and
   a splice that matches only the first marker pair leaves block B stale at `:14819`. Grep marker LINES,
   not file occurrences, and delete or re-splice both pairs deliberately.



## signUpInWorkspace armed + findWorkspaceInvitations flip-proven (2026-12-05)

### (a) the arm

`sign_up_in_workspace` lives at `metadata/api/handlers.rs:2755`, dispatched from `dispatch_public` at
`:1483`, with `pub const SIGN_UP_IN_WORKSPACE_FIELD` at `:1408` replacing the bare literal in
`PUBLIC_AUTH_ROOT_FIELDS` (`:1433`). The measured ladder it reproduces, the captures behind each frame,
and the two rules (`is_valid_email_address` over `normalize_email`, literal-empty over trimmed-empty)
are in `signUpInWorkspace/README.md`.

### (b) the pin and its flip-proves

`the_sign_up_in_workspace_root_carries_the_reference_refusal_ladder` (`handlers.rs:10439`, helpers
`count_workspaces` `:10661`, `refusal_leg` `:10668`) — thirteen legs (four email, five password, four
that reach the gate) plus a workspace-row invariant.
DB-gated on `NUDGE_TEST_DATABASE_URL`; env fingerprint for the run: `DB_STATE=reachable` on the shared
`infra-db-1` container against `nudge_ui_parity`, redis from `nudge_redis_url_live` (no hardcoded
port), `APP_SECRET` adopted from `/tmp/acs-lane.env` (`ADOPT_SOURCE=/tmp/acs-lane.env`).

| leg set | rc | marker |
| --- | --- | --- |
| `metadata::api::` (both modules, the whole plane incl. this pin) | **0** | `test result: ok. 406 passed; 0 failed; 0 ignored; 2306 filtered out; finished in 34.99s` |
| pin alone, before any flip | 0 | `1 passed` |
| **C1** gate message → `"FLIPPED GATE MESSAGE"` | **101** | FAILED names the pin; assert at `handlers.rs:10684` fired on the `LEG password-equals-50` leg (`left: ("FORBIDDEN", "FLIPPED GATE MESSAGE")`) |
| **C2** strength rule disabled (`if false`) | **101** | FAILED names the pin; fired on the seven-character leg (`left: ("FORBIDDEN", …) right: ("BAD_USER_INPUT", "Password too weak")`) — so the strength legs are not reading the gate fallthrough |
| **C3** literal-empty → `trim().is_empty()` | **101** | FAILED names the pin; fired on the whitespace-email leg (`right: "email must be an email"`) — the trim-vs-literal distinction is pinned, not decorative |
| pin alone after restore | 0 | `1 passed`; `grep -c FLIPPED` = 0 on the file |
| `cargo fmt --all --check` | 0 | after one `cargo fmt --all` pass |

Each control is a single paren-balanced literal, applied and reverted on a saved copy of the file; no
assertion was weakened and no leg was deleted (the round-1 control attempt died on a compile error from
an unbalanced replacement of my own — `^error: unexpected closing delimiter` at `handlers.rs:2789`, no
`test result:` line — so it is recorded as a broken instrument, not a verdict).

#### (b.2) the row invariant rewritten after the merge, and three void rounds on the way

The table above was measured on `40f29c76` with the pin ending in a **process-global** workspace census
(`count_workspaces` `:10661`). On the merged tip `229cd388` that census went red by itself: the wide
block read `FAILED. 405 passed; 1 failed` with the panic at `handlers.rs:10654` saying
`left: 841 / right: 840` while **all thirteen frame legs passed** — a sibling's write, or an instrument
outside this module re-seeding the shared `nudge_ui_parity`, moved a count this root never owns. The
invariant is now per-address (`user_rows_for` `:10671`, `session_rows_for` `:10685`, assert at
`:10653`), reads with `.expect(...)` instead of `.unwrap_or_default()` so a failed query cannot masquerade
as zero, and the global count was deleted along with `count_workspaces`.

Three rounds produced **no verdicts** and are recorded so nobody reads them as one:

- **round 4** (`229cd388`): the red described above — an over-broad assertion, not a product bug.
- **round 5**: `error[E0283]: type annotations needed` at `handlers.rs:10673` (`sqlx::query_scalar` needs
  `<_, i64>` when its result feeds `rows +=`). All six legs read `rc=101` with **no `test result:` line**,
  so nothing ran. Compile-only evidence from that fix: `BUILD_RC=0`, `FMT_RC=0`.
- **round 6**: legs reported `1 passed; … finished in 0.00s` and the seed control stayed **green** — the
  classic false green for a DB-gated pin. My script had replaced round 4's env block with
  `. /tmp/acs-lane.env`, so `NUDGE_TEST_DATABASE_URL` was unset (body never executed) and
  `TEST_METADATA_REDIS_URL` was missing (the wide block's red was `metadata/api/events.rs:825`
  `.expect("test-workspace.sh configures metadata token Redis")`). That same file points
  `PG_DATABASE_URL` at `127.0.0.1:5444`, the host `AGENTS.md` forbids, which has no listener. I also ran
  these legs **while a canonical harness was live** (`GATE_LIVE_PIDS=33446 33705 33710`, printed by my own
  prologue) against a database the gate had just re-seeded (`WS_CENSUS` 840 → 903), which `AGENTS.md`
  prohibits. Killing it left flip C5 applied in the tree; `grep -c 'if false'` read 0 and **missed it** —
  the diff is what caught `"Password too weak X"`.

**Round 7, on `b368121c` + the rewrite, is the decisive run** (`/tmp/mc-r7.log`). It waits for
`test-workspace.sh`/`gate-batch.sh` to clear (waited 360 s, `cargo_builds=0 rustc=0`, `FREE_KIB=4371376`),
rebuilds the env through `pg-shared.sh` (`DB_STATE=reachable`, `REDIS_FP=redis://127.0.0.1:6379:1` from
`nudge_redis_url_live`, 4 exported names, `ADOPT_SOURCE=/tmp/acs-lane.env SECRET_FP=c4bba86f`,
`WS_CENSUS=903`, `JOIN_PROBE=22` sessions), then runs **the seed control first** and aborts unless it
turns red:

| leg set | rc | marker |
| --- | --- | --- |
| **SEED_CONTROL** — insert `core."user"(email)='a@b.co'`, one of the pin's own addresses | **101** | FAILED names the pin; panic at `handlers.rs:10653`, `assertion left == right … left: 1 right: 0` → **`DB_LEG_DECISIVE=1`**: the census leg executes and catches a row |
| `CTRL_PRECOUNT` / `CTRL_SEEDCOUNT` / `CTRL_POSTCLEAN` | 0 / 1 / 0 | the control's own row census, so the red is attributable to that one insert |
| pin alone, clean database | 0 | `1 passed … finished in 0.11s` |
| `metadata::api::` wide, pass 1 | **0** | `406 passed; 0 failed; … finished in 33.55s` |
| `metadata::api::` wide, pass 2 | **0** | `406 passed; 0 failed; … finished in 31.59s` — the `--test-threads 4` race is gone twice, on a database holding 903 workspaces |
| **C1** empties branch → `if false {` | **101** | panic at `:10712` (the code+message assert inside `refusal_leg`) |
| **C2** email rule → `is_valid_password` | **101** | panic at `:10712` |
| **C3** password rule → `password.is_empty()` | **101** | panic at `:10712` |
| **C4** `.with_sub_code("SIGNUP_DISABLED")` → `…_X` | **101** | panic at `:10717` (the `subCode` assert family) |
| **C5** `.with_user_friendly_message("Password too weak")` → `…_X` | **101** | panic at `:10724` (the `userFriendlyMessage` assert family) |
| pin after the flip suite | 0 | `1 passed … 0.16s`; `LEFTOVER_FLIP=0` for all three flip sentinels, `grep -c FLIPPED` = 0 |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy -j 1 -p nudge-server --all-targets -- -D warnings` | 0 | `ERROR_LINES=0 WARN_LINES=0` |
| census recount | 0 | `479 served / 164 armed / 21 public-listed / 316 unarmed`; watch: `signUpInWorkspace Mutation served armed public`, `findWorkspaceInvitations Query served unarmed auth-plane` |

Every flip target was checked unique (`matched=1` for all five) before it was applied. Two script-side
caveats: the log's `UNITSRC=0` line is a **malformed probe of mine** (it quoted the column name inside the
`information_schema` comparison, so it could only ever read 0 — `JOIN_PROBE=22` is the real evidence the
session join is live), and the first census attempt read `CENSUS_RC=1` because my script ran it from
`rust/` while the instrument resolves repo-root-relative paths; the numbers above are from re-running it at
the repo root. `RESTORE_MATCHES_HEAD=NO` is expected and is not a leftover: the tree intentionally carries
the uncommitted rewrite.

### (c) findWorkspaceInvitations shape, flip-proven

The shape pin `find_workspace_invitations_publishes_the_measured_list_shape_not_a_relay_connection`
(`metadata/api/selection.rs:18254`) is a pure introspection test (no DB, no bearer).

| leg | rc | marker |
| --- | --- | --- |
| baseline | 0 | `1 passed` |
| **F1** `[WorkspaceInvitation!]!` → `[WorkspaceInvitation!]` (outer NON_NULL dropped) | **101** | FAILED names the pin |
| **F2** → `WorkspaceInvitation!` (LIST dropped, i.e. a scalar-shaped root) | **101** | FAILED names the pin |
| after restore (`RESTORE_DECL=1`) | 0 | `1 passed` |

So the port publishes the reference's flat list, and the pin catches both a nullable list and a
non-list return. No product edit was needed here: `selection.rs:4774` already declared it.

### (d) census recount on this tip (measured, `python3 rust/parity/meta-converge-2/census-arms.py`)

```
served roots (ROOT_KINDS + STUB_ROOTS): 479
armed roots (dispatch | dispatch_public): 164
public-listed roots: 21
UNARMED served roots: 316
```

`--watch` on the two roots of this block:

```
signUpInWorkspace          Mutation  served  armed    public
findWorkspaceInvitations   Query     served  unarmed  auth-plane
```

Armed moved 163 → 164 and unarmed 317 → 316 by the instrument's own count; public-listed stayed 21
(the const change does not add a root). Six of the eleven auth carriers in `## The eleven` remain
served + unarmed: the five CEILINGS above plus `findWorkspaceInvitations`, whose shape is settled but
whose authenticated answer the read-only reference cannot give.

### (e) expected ledger effect — stated before any measurement

`git grep -c "signUpInWorkspace" origin/main -- rust/UI_PARITY.md` returns **1** hit and it is prose (a
list of reference roots), not a generated table row. Re-measured against the tip this branch actually
merged, `origin/main` = `a0724978`: the hit is at **`:13433`** (the `:13374` anchor was measured on
`cac6b5e3` and moved when batch BJ/BK landed), and `findWorkspaceInvitations` returns **3** hits —
`:13349`, `:13394`, `:14430` — all of them after the `END GENERATED api-surface-diff` marker at `:6985`
and after `END GENERATED ui-parity-diff` at `:7817`, so none is a differ row either.

The published table on that tip is **18 distinct rows**, not the 21 the brief assumed: the block's own
line reads `Rows: **18** (18 API divergences, 0 data-derived)`, all `rest-route-extra`, and their
`port file:line` column points at `auth/routes.rs:18` and its siblings plus `auth/account_tokens.rs:58`/`:62`
— the auth lane's registrations, not this lane's files. (Counted on one marker pair only; see relay item 4
for why a plain range grep reads 36.) So **no published differ row names either root, and this tip is
expected to close 0 rows.**
What it changes is the port's live behaviour for an anonymous `/metadata` caller — from
`UNAUTHENTICATED "Missing authentication token"` to the reference's validation-ladder frames — plus the
pins above. If the coordinator wants the fix visible in the ledger, the ask belongs to the differ's owner
(the rest-dispatch lane owns its batch legs): a per-root error-frame leg for the auth roots would turn
this from an unpinned behaviour difference into a scored row. Do not read the absence of a row as the
absence of a defect, and do not read this block as a row closure.

## Carrier gaps on the `initiateOTPProvisioning` loginToken carrier (2026-12-05)

The auth lane's `guards()` axis read **DROP 0 / CARRY-COOKIE 8 / CARRY-GUARD 1 / CARRY 19** and named
three refusals the REST `provision` route performs and this lane's metadata carrier did not. Two are
real and are implemented here; the third is real but points the other way, and the reference settles it.

### (a) gap (a) + gap (b): implemented, in `metadata/api/handlers.rs`

The carrier is `initiate_otp_provisioning_root` (`:2488`). It now reads:

- **impersonation** (`:2501`–`:2507`): the decoded login payload's `authProvider` is compared against
  `crate::auth::tokens::AuthProvider::Impersonation.as_str()` — the same enum the REST route compares
  (`auth/two_factor.rs:1601`), not a re-typed string — and answers
  `auth_graphql_error(&AuthError::forbidden(IMPERSONATION_LOGIN_TOKEN_MESSAGE))`. The message lives in
  a **private const** in `auth/two_factor.rs:53`, and `auth/**` is another lane's, so `:1790` carries the
  literal the way `recovery_enrollment_refusal()` (`:1779`) already carries its own.
- **recovery hold** (`:2529` pre-write, `:2537` post-write): the carrier reuses the existing local
  `enrollment_reserved_for_recovery` / `recovery_enrollment_refusal` pair rather than inventing a third
  predicate, mirroring `auth/two_factor.rs:1631` and `:1635` and the sibling authenticated carrier at
  `:1810`/`:1831`.

`grep -rn 'AuthProvider::Impersonation' metadata/api/handlers.rs` was **0 hits** before this change and is
**1** after; the whole metadata plane had no impersonation read at all, so this is the first.

### (b) the pin and what each leg can and cannot claim

`the_initiate_otp_provisioning_carrier_refuses_an_impersonation_token_and_a_recovery_hold` (`:9216`).
Four legs, one fixture workspace (`seed_sign_in_workspace`), all row invariants **workspace-keyed** so they
are race-safe at `--test-threads 4`:

| leg | assertion | source of the expectation |
| --- | --- | --- |
| control | a `Password` login token still provisions, `otpauth://` prefix, exactly 1 method row | reference `uri` shape, `carrier-gap-origin-frames.json` |
| impersonation | `data` null + `code FORBIDDEN` / the REST message / `subCode FORBIDDEN_EXCEPTION` / `userFriendlyMessage "You do not have permission to perform this action."`, row count unchanged | port REST route (`auth/two_factor.rs:1602` → `auth/error.rs:75` → `metadata/api.rs:106` → `handlers.rs:2111`) — **source-derived, not reference-measured** |
| recovery hold | `code INTERNAL_SERVER_ERROR` / the reservation message / `subCode RECOVERY_ENROLLMENT_RESTRICTED`, **and 0 method rows** | port REST route (`auth/two_factor.rs:1631`) — **source-derived** |

The recovery leg deliberately seeds the hold with **no** enrollment row. That is what makes it
non-vacuous in the direction that matters: the pre- and post-write guards answer the *identical* frame, so
a message-only assertion cannot tell them apart. Deleting the pre-write guard lets the write happen and
then refuses the response — the frame assertion stays green and the **row census goes red**. The pin
asserts the census for exactly that reason.

Neither refusal is reference-measurable: minting an impersonation login token on `twenty_ref` means
running its `impersonate` write path, and a recovery-held enrollment means running its recovery redeem
path. The reference is read-only, so both legs are labelled **source-derived** and stay open the way the
five bearer-guarded CEILINGS do. The pin's flip rcs are recorded below when the round lands.

### (c) gap (c) is real, but the reference points the other way

The brief's premise was that the REST route binds the token to a workspace and the carrier does not.
Measured against the reference (`initiateOTPProvisioning/carrier-gap-origin-frames.py`, 11 legs,
`WRITES_OCCURRED false`, censuses identical 1/4/0 before and after):

- the reference's `initiateOTPProvisioning` declares **`loginToken!` and `origin!` only** — there is no
  `workspaceId` argument to compare, so the REST comparison has no metadata-plane counterpart;
- `initiateOTPProvisioning` answers a `uri` for **all four** origins, including a foreign workspace label
  (`ws-ffff…`) and an unlabelled IP;
- `getAuthTokensFromLoginToken` **mints** an access token for a foreign label and for an unlabelled IP
  (own label is the baseline);
- `getAuthTokensFromOTP` answers the identical `BAD_USER_INPUT / INVALID_OTP` for all four origins, so its
  origin argument is inert on the refusal path too.

The port, by contrast, **refuses** a foreign labelled origin: `assert_origin_serves_workspace`
(`handlers.rs:3112`) answers `Workspace not found` when the label names another workspace, and the
existing pin at `:7337` asserts that refusal (`data.is_none()`, `code UNAUTHENTICATED`) while accepting a
bare host. So on this axis the port is **stricter than the reference**, not more permissive. Adding the
refusal the brief asks for would move `/metadata` further from the measured reference, and relaxing the
existing one is a live auth-guard change in `metadata/api/**` that this lane will not make unilaterally.
**No code change for gap (c); the decision is the coordinator's**, with the frames above as the evidence.

### (d) anchors corrected

`auth/two_factor.rs:1653`/`:1667` → **`:1631`/`:1635`** (measured: the predicate is defined at `:561`, the
two call sites are `:1631` and `:1635`) at `handlers.rs:1745`, `:1830` and inside the sibling pin's
message at `:9184`. `parity/metadata-stub-arms-2026-12-05/README.md:248` still carries the old pair and is
left as written; this section is the correction for it. The status-root comment also claimed a REST twin
at `two_factor.rs:1791` — `remaining_backup_code_count` is defined at `:933` and `handlers.rs:1858` is its
**only product caller** crate-wide, so the comment now says that instead.

### (e) expected ledger effect — stated before any measurement

The published api-surface block on the consolidated `rust/UI_PARITY.md` is **18 rows**, all
`rest-route-extra`, and none of them names `initiateOTPProvisioning` or any auth carrier root. This tip
adds no root and removes no route, so **expected row closure: 0**. What it changes is which refusals
`/metadata` answers for a login-token caller, which the differ does not score today — the same gap relay
item 3 records. Flip rcs: G1 (impersonation guard deleted), G2 (message const reworded), G3 (pre-write
recovery guard deleted), G4 (test-side `otpauth` prefix, the DB-liveness control that can only bite if the
control leg reached a live database) — **PENDING, round 8 in flight**; nothing here is claimed green until
`/tmp/mc-r8.log` carries the rc markers.

#### (e.1) re-checked against the consolidated file, `origin/main` = `931e18a9` (measured)

Read with the whole-line rule, not an awk range: **6** `BEGIN GENERATED` lines and **6** `END GENERATED`
lines, one pair per block, so the duplicate block relay item 4 reported is gone. The three remaining
in-line `END GENERATED` strings are prose (`:8207`, `:10969`, `:13589`) and sit after the real
`api-surface-diff` pair, so a range extraction can no longer re-open. Inside `:6921`–`:6985` there are two
tables: a two-row coverage table (`:6934` `/metadata` 477/477 operations, `:6935` core `/graphql`
534/534) and the divergence table whose **18** rows run `:6957`–`:6974`, every one of them
`rest` / `route-extra` / `rest-route-extra` naming an `/auth/*` path — no metadata root. Grep counts on
that tip: `initiateOTPProvisioning` 1 hit, `signUpInWorkspace` 1, `getAuthTokensFromOTP` 1,
`findWorkspaceInvitations` 3, `stopImpersonation` 2, `activateWorkspace` 4, and **0 of any of them inside
the block**. So relay item 3's and §(e)'s expected closure of **0 rows** is confirmed against 18, not the
superseded 36.

## `McpServerTool` + the `mcpServers` feature gate (2026-12-05)

Two metadata-plane divergences the tier-2 AI/agents/MCP census measured, implemented on the port and
pinned. Capture, frames and the not-claimed list live in
`rust/parity/meta-converge-2/mcp-type-gate/README.md`.

### (a) env fingerprint for every number below

Measured on the lane worktree `.worktrees/meta-converge`, base `HEAD = 24b71ff4`, dirty paths 5,
`arm64` / macOS `15.7.4`, `CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge`, `-j 1` throughout.
`nudge_pg_state` = **reachable** (`infra-db-1`, 127.0.0.1:5432), shared Redis `infra-redis-1` untouched,
no Redis opened by this lane. Gate BL harness was **live** for the whole of this block
(`pgrep -f 'test-workspac[e].sh' = 1`), so no leg touched `nudge_workspace_test`: the two database pins
ran against **`nudge_ui_parity`**, the ledger instrument's database, with `--test-threads=1`.

The carrier pin needs the secret that wrapped `nudge_ui_parity`'s single `core."signingKey"` row, and
`/tmp/nudge-server-ui-parity.env` is not it: `tools/pg-shared.sh`'s `nudge_app_secret_env` answers
`/tmp/acs-lane.env`. Without that, `issue_login_token` fails with
`no encryption key matches the envelope key id` — an environment event, not a code verdict, and the same
failure mode `measure-batch-ledger.sh:112` stamps as `ENV_APP_SECRET_MISMATCH`.

### (b) port change

| leg | file:line |
| --- | --- |
| `McpServerTool` in `TYPE_REGISTRY` | `rust/crates/server/src/metadata/api/selection.rs:2165` |
| `McpServer.tools` child type | `selection.rs:2162` |
| `OBJECT_FIELD_TYPES` text `[McpServerTool!]!` | `selection.rs:2995` |
| four `SCALAR_FIELD_TYPES` rows | `selection.rs:3486`–`:3489` |
| gate predicate (four roots) | `metadata/api/service.rs:2416` |
| refusal frame | `service.rs:2425` |
| null-data rule extended to the gated roots | `service.rs:2395` |
| guard raised at the stub choke point | `metadata/api/handlers.rs:330` (in `stub_root`, `:322`) |

The flag read reuses `crate::ai::flags::is_feature_enabled` (`crates/server/src/ai/flags.rs:10`), whose
absent-row fallthrough is `false` — the same condition the reference is in (zero `core."featureFlag"`
rows, counted read-only). No new constant was added to another subsystem's file.

### (c) pins and the counts actually measured

`cargo test -j 1 -p nudge-server --lib` against the fresh test binary
(`/tmp/nudge-target-meta-converge`, build `CHECK_RC=0`, `/tmp/mc-mcp-check-3.log`):

| pin | file:line | legs | result |
| --- | --- | --- | --- |
| `the_metadata_plane_declares_mcp_server_tool_the_way_the_reference_does` | `selection.rs:16701` | 8 facts over 5 asserts | `3 passed` (`/tmp/mc-pin-base-nodb.log`, `2717 filtered out`) |
| `the_mcp_tool_selection_errors_match_the_measured_reference_frames` | `selection.rs:16756` | 7 documents | included in the same run |
| `the_mcp_roots_declare_the_probed_reference_argument_shapes` | `selection.rs:16811` | 6 roots x args+type | included in the same run |
| `the_mcp_feature_flag_gate_covers_the_measured_roots_and_claims_no_more` | `service.rs:9617` | 8 asserts | `2 passed` (`/tmp/mc-pin-base-static.log`) |
| `the_upload_gate_accepts_the_reference_flag_sets` (extended) | `service.rs` db_tests | +3 | same run |
| `the_mcp_stub_roots_answer_the_flag_gate_then_their_declared_defaults` | `service.rs:9380` | 9 dispatch answers (4 refused, 4 default, 1 restored) | `1 passed … 8.58s` (`/tmp/mc-pin-db-mcp-2.log`) against `nudge_ui_parity` |
| `the_initiate_otp_provisioning_carrier_refuses_an_impersonation_token_and_a_recovery_hold` | `handlers.rs:9229` | 2 refusals + row census + recovery restore | `1 passed … 1.28s` (`/tmp/mc-pin-db-carrier-3.log`) |

The first run of the database pin failed for a fixture reason, not a code one: `create_workspace` does not
build the workspace schema, so `add_user_to_workspace` reported
`relation "workspace_8qnn….workspaceMember" does not exist` (`/tmp/mc-pin-db-mcp.log`). The pin now calls
`standard_objects::seed_standard_objects` the way the sibling agent-root pin does
(`service.rs:9334`), and the 8.58s is real dispatch work rather than the `0.00s` of an early return.

The two pins in `metadata::api::service::db_tests` are `#[test]` logic legs and genuinely ran; the
`#[tokio::test]` dispatch pin returns early without a live database, so it is recorded as **unmeasured**
rather than green — a DB-gated pin reporting `1 passed … 0.00s` is a false green.

### (d) flip set — literals uniqueness-verified, rcs pending

Each literal below occurs **exactly once** in its file (verified by an occurrence count, not by eye), so
`rust/parity/meta-converge-2/flip-once.py` applies it or refuses. The driver is `/tmp/mc-flip-suite.sh`;
it backs the three files up byte-for-byte and restores them after every leg (no `git checkout` touches the
lane's uncommitted work), and its baseline leg is `BASELINE_RC=0` with all six pins green
(`/tmp/mc-flip-mcp.log`).

| id | file | flip |
| --- | --- | --- |
| T1 | `selection.rs` | delete the `McpServerTool` `TYPE_REGISTRY` block (`:2164`–`:2168`) |
| T2 | `selection.rs` | rename that entry to `McpServerToolX` |
| T3 | `selection.rs` | `[("tools", "McpServerTool")]` → `[]` |
| T4 | `selection.rs` | the `tools` type text → `[McpServer!]!` |
| T5 | `selection.rs` | the `annotations` scalar row → `UUID!` |
| T6 | `service.rs` | drop `"syncMcpServerTools"` from the gate list |
| T7 | `service.rs` | reword `"Feature flag \"{key}\" is not enabled for this workspace"` |
| T8 | `service.rs` | the null-data rule ignores the root's own type text |
| T9 | `handlers.rs` | the guard asked about `"neverAGateRoot"` instead of the operation |
| T10 | `handlers.rs` | the impersonation comparison pointed at a provider no token carries |
| T11 | `handlers.rs` | the **pre-write** recovery reservation removed |
| T12 | `handlers.rs` | the **post-write** recovery reservation removed |

T10–T12 cover the carrier refusals committed in `24b71ff4`, which have never had a flip rc either.
**All twelve rcs are PENDING** (`/tmp/mc-flip-mcp.log` carries them when the suite ends), as is the wide
run and the type-tier re-measure. The arm census was re-measured on this tree and did **not** move:
`479 served / 164 armed / 21 public-listed / 316 unarmed` (`/tmp/mc-census-arms.txt`), because this block
adds a type and a guard without adding or removing a root.

### (e) finding: `24b71ff4` does not compile its test target

`cargo test --lib` on the committed tip fails with five errors inside
`the_initiate_otp_provisioning_carrier_refuses_an_impersonation_token_and_a_recovery_hold`
(`/tmp/mc-mcp-check.log`, `CHECK_RC=101`): `error.code.as_str()` at `handlers.rs:9302`/`:9371` of that
revision (`GraphQlError::code` is `&'static str`, and `str::as_str` is unstable — E0658), a
move-out-of-index for the `(extensions["subCode"], extensions["userFriendlyMessage"])` tuple (E0507), and
a temporary dropped while borrowed at `:9268` (E0716). The commit was pushed while the build window was
closed, so its pins never ran. This tip fixes all five, re-measures the anchors in
`initiateOTPProvisioning/README.md` (+13 lines from the guard edit), and only then runs the carrier legs.

### (f) expected ledger effect

**0 rows** of the published 18 (`rest-route-extra`, all `/auth/*`). The two rows closed here are census
rows in `rust/parity/coverage-census-2026-12-05/report.md:40-41`, not ledger rows — the same gap relay
item 3 records: the differ does not score a type's presence or a feature-flag refusal today.

### (g) ceilings this block adds

- `createMcpServer` / `updateMcpServer` gate state: **unobservable**. Validation outranks the guard on
  the reference, so an invalid-by-construction probe never reaches it, and a well-formed probe would
  insert a row only the gated `deleteMcpServer` could remove from a read-only database.
- `McpServerTool` field **order**: not pinnable across planes (reference declaration order vs the
  registry's alphabetical order); only the set and each type text are asserted.
- The port over-refuses a foreign labelled origin on the login-token carrier
  (`assert_origin_serves_workspace`, `handlers.rs:3125`) where the reference answers normally for all
  four host shapes (`initiateOTPProvisioning/carrier-gap-origin-frames.json`, 11 legs). Left in place:
  relaxing a live auth guard is a security call, not a parity call, and it is recorded as a divergence.

## CO-1 re-measured per class, the eleven types pinned, and the instrument blind spot (2026-12-06)

### (a) the reference rule is per-code, not blanket

The coordinator's challenge was correct as a method: the CO-1 sentence "the reference carries no
`extensions.subCode`" was generalised from ONE frame. Re-measured 2026-12-06 against the live reference
with a token whose aliveness was proven by payload (`__type(name:"Webhook")` returned `data.__type`, not
an HTTP status), key sets in
`rust/parity/meta-converge-2/co1-envelope-2026-12-06/ref-keysets-2026-12-06.md` (probes: the two scripts
beside it). READ-ONLY: every leg is introspection or an invalid-by-construction id, and
`findWorkspaceInvitations` counted **1 row before and 1 row after** the two mutation legs.

| class | reference keys | port keys | verdict |
| --- | --- | --- | --- |
| expired / garbage token (`UNAUTHENTICATED`) | code, subCode, userFriendlyMessage (OBJECT `z+7x/s`) | code, subCode, userFriendlyMessage (STRING) | slot set agrees, **type diverges** |
| `BAD_USER_INPUT` ("Unknown token error.") | code, subCode `INVALID_INPUT`, userFriendlyMessage (OBJECT `t7SpQO`) | code, subCode `INVALID_INPUT`, userFriendlyMessage (STRING) | subCode ≠ code on both planes; **type diverges** |
| `INTERNAL_SERVER_ERROR` refusal ("Invalid appToken", uuid-syntax) | code, userFriendlyMessage (STRING) | code, userFriendlyMessage (STRING) | agrees, **no subCode either side** |
| `GRAPHQL_VALIDATION_FAILED` (unknown field, missing arg, introspection-disabled) | code only | code only | agrees (pinned at `metadata/api.rs:1115`) |

So `metadata/api.rs:99-107` keeps its own stamp (and the object the string catalogue later flattens),
`:108-118` keep theirs, and only the fallthrough `_ => Self::internal(message),` at `metadata/api.rs:119`
stamps nothing. CO-1 removed the trailing unconditional `mapped.with_sub_code(error.code)` that sat after
the `match` — it did not remove any arm's stamp.

Anchor corrections for the relay: the coordinator's `metadata/api.rs:112` is the **UNAUTHENTICATED arm**
(`Self::unauthenticated(message).with_sub_code(error.code)`), which must keep its stamp; the blanket line
was after the match. Their `auth/account_tokens.rs:1553/:1556` anchor names no subCode site on this tip —
`grep -c 'sub_code\|subCode'` in that file is 0 and the file is not in this diff.

The flattening that produces the type divergence is `handlers.rs:2187-2202`: it reads the object's
`message` and re-renders it with `with_user_friendly_message(&message)`, and when no object exists it
fills the slot from `auth_friendly_message(error.code)`. Closing the class needs the reference's
catalogue ids (`z+7x/s`, `t7SpQO`), which are captures, not literals — recorded as a ceiling below.

### (b) pins

* `the_auth_envelope_carries_the_extension_key_set_the_reference_stamps_per_class`
  (`metadata/api/handlers.rs:9545`) — four legs: the `UNAUTHENTICATED` key set + `subCode == code` + the
  measured STRING (labelled DIVERGENCE with the reference's OBJECT verbatim), the `INVALID_INPUT` code
  vs subCode split + its own type divergence, the `INTERNAL_SERVER_ERROR` two-slot set with no subCode,
  and a mapped guard (`FORBIDDEN_EXCEPTION`) keeping its slot. Baseline `RC=0`, `1 passed`.
* `handlers.rs:8051` (the class-validator leg the coordinator pointed at as `:8055`) now asserts the
  whole key set `["code", "userFriendlyMessage"]`, measured live for both literals
  (`inviteHash: "short"` and `""`), not only the missing key.
* `handlers.rs:9931` (recovery-hold refusal) was re-pinned to **absence**: the reference frame for that
  refusal is a documented ceiling
  (`rust/parity/metadata-stub-arms-2026-12-05/legs-reference-arg-errors-root4.txt` item 3 — reaching it
  requires redeeming a recovery code in the reference), so the arm may not invent a subCode for a frame
  nobody captured. The `code` and the message still name the reservation.

### (c) flip proofs, all measured this batch

| flip | site | rc | what went red |
| --- | --- | --- | --- |
| F1 | `"Webhook"` registry entry → `"WebhookX"` | 101 | all four type pins |
| F2 | `("ObjectRecordEvent", "action", "DatabaseEventAction!")` stripped of `!` | 101 | the wrapper-chain pin |
| F3 | `&[("role", "Role")]` → `&[]` | 101 | the carrier-reachability pin |
| F4 | `CREATED`/`UPDATED` swapped in `DatabaseEventAction` | 101 | the enum-order pin + `the_enum_value_registries_keep_the_reference_value_declaration_order` |
| F5 | `("deleteWebhook", "Webhook")` added to `ROOT_FIELDS` | 101 | the gap-canary pin (see (e)) |
| blanket | `metadata/api.rs:119` → `Self::internal(message).with_sub_code(error.code)` | 101 | the new key-set pin, refusal leg: `left: ["code","subCode","userFriendlyMessage"]` |
| instrument | `"userFriendlyMessageKind"` removed from `ERROR_ENVELOPE_FIELDS` | 1 `SELFTEST_RC` | the exact kind leg message fired |

`FINAL_TREE=identical` / `RESTORED=ok` on every restore, `BASELINE_RC=0` before the blanket flip, and
`python3 tools/api-surface-diff.py --differ-fidelity-selftest` → `SELFTEST_RC=0` with the slot in place.
`cargo fmt --all --check` = 0 and `cargo clippy -j 1 -p nudge-server --all-targets -- -D warnings` = 0 on
this tree.

### (d) instrument change that the measurement justified

`envelope()` (`tools/api-surface-diff.py:5300`) normalised `userFriendlyMessage` to its inner text, so an
object on one plane and the same string on the other compared EQUAL — the exact class the 2026-12-06
capture shows. A `userFriendlyMessageKind` slot (`object` / `string` / `absent`) is now captured, added to
`ERROR_ENVELOPE_FIELDS`, and scored by three synthetic legs (object-vs-string fires, object-vs-object with
different text does not, and the three shape names are asserted).

### (e) the new gap this block found and did not silently close

`validate_selection` gates on `ROOT_FIELDS` membership: 358 rows, **0 of them wrapped** in `!`/`[...]`
(measured on `selection.rs:4258`-`:4829`). `createWebhook` / `deleteWebhook` are not in that table, so
declaring the `Webhook` type does NOT put its subtree under the validator — the port over-accepts
`mutation { deleteWebhook(id: "...") { zzzq } }` where the reference refuses unknown fields. Pinned as a
canary (`selection.rs:17409`) with a control on a tabled root (`mcpServers` → `McpServerTool` refusal),
and F5 above proves the canary goes RED the moment someone tables the carriers, so the row cannot rot.

### (f) a fixture bug in my own carrier pin, measured to the raise site

`the_seven_auth_carriers…` leg 2 was red twice, both times because my fixture could not exist:
`user_workspace_id: None` hits `auth/workspace_lifecycle.rs:833-836`, which reuses
`IMPERSONATE_VIA_API_KEY_MESSAGE` for a missing user-workspace row, and after that
`workspace_lifecycle.rs:1256-1259` refuses an unprivileged caller before `load_target_party`
(`workspace_lifecycle.rs:705-726`) can answer the reference's target-lookup refusal. Fixed by the
scenario's missing state (`user_workspace_id: Some(workspace_id)` plus
`UPDATE core."user" SET "canImpersonate" = true`), not by moving the assertion.

### (g) environment class separated, and what is parked

Exporting `TEST_REDIS_URL` / `TEST_METADATA_REDIS_URL` from `nudge_redis_url_live` (no literal port) moved
the module from `411 passed / 8 failed` to `418 passed / 1 failed`; the remaining failure is (f), whose
fix is unproven until the leg re-runs. Parked at the coordinator's instruction until the canonical gate is
finished: that re-run, T12, and any other `nudge-server` db_test. Evidence already recorded against the
attribution: `grep -c '^HARNESS_LOCK_WAIT'` = 0 in `gate-BM`, `gate-BM3`, `gate-BM4`; `3D000` = 0 in all
three; the three blamed db legs appear 0 times in `gate-BM4-harness.log`, which carries only 2
`test result:` lines because it failed fast on
`record_index::tests::the_frozen_column_rules_are_live_and_carry_the_measured_ladder`
(`crates/front-app/src/record_index.rs:6850`) against `style.css:337` `width: fit-content`, changed by
`3d45db52` without updating that pin.

### (h) ceilings this block adds

* `userFriendlyMessage` **catalogue ids** for `INVALID_INPUT` (`t7SpQO`) and any other arm: the ids are
  only observable through the reference's translation catalogue, so the port's flattening stays a
  divergence with both frames captured, not a fix invented from prose.
* The recovery-hold refusal frame on the reference (see (b)).
* `Role`'s field set: the reference token expired mid-campaign earlier, so `Webhook.role` is declared and
  resolved through the existing `Role` entry (`selection.rs:598`) but its field-by-field set against the
  reference stays open.

## 2026-12-06 (i) the eleven declarations, measured against the capture rather than against prose

The coordinator's `rust/parity/metadata-missing-types/ref-type-shapes.json` is not on `origin/main`
(`7994ad3b`): it exists only in the gate worktree at `f579f0e1`. A byte copy now rides with this lane at
`metadata-types-2026-12-06/ref-type-shapes.json` so the pin's evidence survives the fold.

`metadata-types-2026-12-06/diff-shapes.py` parses the tables the port ships out of
`crates/server/src/metadata/api/selection.rs` and diffs each of the eleven against that capture. It reads
`TYPE_REGISTRY` (`:35`), `UNION_REGISTRY` (`:2731`), `OBJECT_FIELD_TYPES` (`:2936`),
`SCALAR_FIELD_TYPES` (`:3317`), `ROOT_FIELDS` (`:4258`), `ROOT_TYPE_TEXTS` (`:4831`) and
`ENUM_VALUES` (`:8161`), so the comparison is against the same literals the validator uses. Control run:

    PARSED registry_types=260 enum_types=110 object_type_owners=47 scalar_type_owners=88
    SCOPED=11 SHAPE_DIVERGENT=0 REACHABLE=3 CARRIERLESS=8
    ROOT_REACHABLE=1/11 Webhook

Every reference field is present, no port-only field was added, each field's stored wrapper chain equals
the reference's (`NON_NULL<LIST<NON_NULL<String>>>` -> `[String!]!`), each relation target is tabled, and
every non-scalar type a reference field names resolves somewhere: `DatabaseEventAction` and
`MetadataEventAction` in `ENUM_VALUES`, `Role`, `RowLevelPermissionRule`, `RowLevelPermissionPredicate`
and `RowLevelPermissionPredicateGroup` in `TYPE_REGISTRY`. `McpServerTool`'s four fields match too, the
twelfth name in the block.

Shape and reachability are counted apart on purpose. The eight in `CARRIERLESS_TYPES` are declared with
the reference's exact shape and nothing returns them: `Webhook` is the only one a client can arrive at
through a root (`createWebhook`/`updateWebhook`/`deleteWebhook` in `ROOT_TYPE_TEXTS`, `:4842`).
`ObjectRecordEvent` and `ObjectRecordEventProperties` have tabled parents, but those parents are
themselves carrierless, which is why the reachability number is computed transitively from the root set
instead of by counting relations. Adding the missing carrier rows is the eleven-carrier-arm item already
deferred in this file, not a shape problem.

`sabotage.py` breaks one property per leg against copies of the source and requires the instrument to
name it: `S1-field-dropped`, `S2-nonnull-lost`, `S3-type-untabled`, `S4-relation-target-untabled`,
`S5-enum-deleted`, `S6-root-carrier-deleted`, `S7-all-webhook-roots-deleted` all BITE
(`SABOTAGE_FAILED=0`, `shape-diff-sabotage.txt`). S6/S7 move `ROOT_REACHABLE` while
`SHAPE_DIVERGENT` stays `0`, which is what keeps the two claims from being read as one.

An earlier hand-written version of the same instrument reported `NOT DECLARED` for all eleven. Two bugs,
both silent: it searched `&[` after the const's name and landed on the type annotation
(`const TYPE_REGISTRY: &[RegistryEntry] = &[`), and its tuple regex demanded the compact one-line form so
rustfmt's multi-line entries with a trailing comma never matched. Both mutations were caught and fixed
before the run above; the lesson is that a parse failure and an absent contract look identical, which is
the same trap as a failed query returning an empty list.

Pure-unit leg on the tip, no database touched: `the_metadata_plane_declares_the_eleven_object_types_the_census_found_absent`,
`the_declared_object_types_answer_the_reference_wrapper_chain_per_field`,
`the_new_object_types_reach_the_registry_through_their_carrier_fields`,
`the_event_action_enums_answer_the_reference_labels_in_the_reference_order`,
`the_metadata_plane_declares_mcp_server_tool_the_way_the_reference_does`,
`the_auth_envelope_carries_the_extension_key_set_the_reference_stamps_per_class` ->
`test result: ok. 6 passed; 0 failed; 2722 filtered out`, `PURE_RC=0`, `ERROR_LINES=0`.

## 2026-12-06 (j) the carrier chains, measured on the reference, then folded

`diff-shapes.py` proves shape; it cannot prove a type is served. The instrument reported
`SHAPE_DIVERGENT=0` but `ROOT_REACHABLE=1/11` (only `Webhook`) and `CARRIERLESS=8`, so the question
became: does the reference itself reach those eight from a root, or are they declared-but-unreachable
there too? `mc-ref-carriers.py` answers it read-only against `http://127.0.0.1:3001/metadata` with the
token's liveness proved by payload (`__type(name:"Webhook")` returns `{name: Webhook, kind: OBJECT}`;
an expired token would return an errors frame, not data).

Measured, not assumed:

- reference metadata schema: **730 types introspected, 377 with fields, 419 reachable from a root**;
  query roots **162**, mutation roots **299**, subscription roots **5** — the same three root counts the
  published backend census holds, which is the cross-check that the capture came from a live schema.
- **all eleven targets are reachable in the reference** (`REF_REACHES[*]=yes`), each through one named
  parent slot. So the port's eight carrierless rows are a real gap, not a reference-side artefact.
- the parents: `EnqueueJobsResult.jobs -> [EnqueuedJob!]!`, `EventLogQueryResult.pageInfo ->
  EventLogPageInfo!`, `EventSubscription.metadataEvents -> [MetadataEvent!]!`,
  `EventSubscription.objectRecordEventsWithQueryIds -> [ObjectRecordEventWithQueryIds!]!`,
  `MarketplaceAppRole.{objectPermissions,fieldPermissions}`, and roots `Query.webhooks`,
  `Query.webhook`, `Query.getPermissionFlags`, `Mutation.upsertRowLevelPermissionRules`.
- `ROOT_TYPE_TEXTS` is the **only** table that gives a root its introspected type
  (`selection.rs:13414`); `ROOT_FIELDS` is the validation table and `operation_kind::ROOT_KINDS` is only
  the name list. That is why a root can be dispatched by the handler (`handlers.rs:140` `list_webhooks`,
  `roles.rs:18` `get_permission_flags`) and still introspect with no type.

Two instrument bugs died before the number was believed: an operation written without `query{ }` reads
`Syntax Error: Unexpected Name "__schema".` and looks like an empty schema, and a hand-counted nested
selection was brace-unbalanced (`Syntax Error: Unexpected "}".`) — the selection is now built by
`type_sel(depth)` rather than counted.

`mc-carrier-gap.py` diffs the captured slots against the port's tables. Control:
`MISSING_REF_CARRIER_SLOTS=13`. After this commit's fold it is **3**:

- added to `OBJECT_FIELD_TYPES`: the four parent field rows above (the parents already named those
  fields in `TYPE_REGISTRY`, so no registry edit was needed);
- added to `ROOT_TYPE_TEXTS`: `("webhooks","[Webhook!]!")`, `("getPermissionFlags","[PermissionFlag!]!")`,
  `("upsertRowLevelPermissionRules","UpsertRowLevelPermissionRulesResult!")`;
- re-measured: `ROOT_REACHABLE` **1/11 -> 9/11**, `CARRIERLESS` **8 -> 2**.

The three that remain are deliberate, not overlooked:

1. `MarketplaceAppRole.fieldPermissions` / `.objectPermissions` — the port does not table
   `MarketplaceAppRole` at all, and the reference reaches it through `MarketplaceAppDetail.roles`, which
   the port does not table either. Closing these two is **two more type declarations beyond the 11+1
   spec**; their reference shapes are captured (`ref-parent-shapes.txt`) so the brief can be written
   without another probe.
2. `Query.webhook` (singular) — the reference types it **nullable** (`webhook -> Webhook`), and a
   nullable `ROOT_TYPE_TEXTS` row flips `root_declares_nullable_data` (`selection.rs:13607`), which
   `handlers.rs:325` and `service.rs:2435` read to choose the error envelope. The port dispatches it
   (`handlers.rs:141 get_webhook`), so the row is truthful — but the behaviour change needs the DB legs,
   so it waits for the harness window instead of riding in blind.

No reference mutation was probed for this section: the frame for `mutation { deleteWebhook(id:"…"){ zzzq } }`
would require a write-shaped operation on a read-only host, so the `ROOT_FIELDS` strengthening that
would make those subtrees validated stays recorded as an open row rather than being asserted from prior
knowledge.

New pure pin: `the_paths_the_reference_walks_to_the_new_types_answer_the_reference_chain_when_introspected`
walks `__type(name:"<owner>"){fields{name type{…}}}` through `introspection_type_answer` — the function
the served introspection calls — for all seven slots and renders the wrapper chain back to the shorthand
(`introspected_type_text`), so a dropped `!` or `[]` fails by name, not by count.

Module-wide pure run on the working tree (`/tmp/mc-module-pure.log`, no `NUDGE_TEST_DATABASE_URL`,
`GATE_AT_START=0`, `GATE_AT_END=0`): `419 passed; 1 failed`. The failure is
`metadata::api::events::tests::redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation` panicking
at `events.rs:825` on `TEST_METADATA_REDIS_URL: NotPresent` — a harness-env leg, the file is byte-identical
to `origin/main`, and it is outside this lane's diff. It is green under the canonical harness, which
exports that variable; it is recorded here so a future reader does not mistake it for a product red.

Leg markers after the fold (`/tmp/mc-carrier-legs.log`): `FMT_WRITE_RC=0`, `FMT_CHECK_RC=0`,
`PURE_RC=0` with `test result: ok. 7 passed; 0 failed; 2722 filtered out` (the filter list grew from six
names to seven, so the new pin is in the count), `CLIPPY_RC=0`, `ERROR_LINES_TOTAL=0`.

## 2026-12-06 (k) the fold proven non-vacuous, and the sabotage suite re-anchored

Flip proof on the new pure pin (`/tmp/mc-flip-carrier.log`, tree restored from a copy — the working
diff was uncommitted, so `git checkout --` was never used):

- deleting `ROOT_TYPE_TEXTS ("webhooks","[Webhook!]!")` (29 chars) ->
  `the_paths_the_reference_walks_to_the_new_types_answer_the_reference_chain_when_introspected`
  panics at `selection.rs:17425`, `test result: FAILED. 0 passed; 1 failed; 2728 filtered out`,
  `FLIP_RC[webhooks-row]=101`;
- deleting `OBJECT_FIELD_TYPES ("EnqueueJobsResult","jobs","[EnqueuedJob!]!")` (50 chars) -> same pin,
  same line, `FLIP_RC[jobs-row]=101`;
- `RESTORED_BYTE_IDENTICAL=1`, and the post-restore diff is still exactly `+66` in `selection.rs`.

`sabotage.py` had to be re-anchored after the carrier rows landed, and the reason is worth recording:
legs S6/S7 asserted the literal `ROOT_REACHABLE=1/11`, which was true before the fold and false after
it, so two real detections read as NO-BITE. The expectations are now **property** assertions read back
from the control run — the mutation must strictly lower root-reachability and strictly raise the
carrierless count while `SHAPE_DIVERGENT=0` holds — so they survive the next fold. One further correction
in the same pass: the helper also demanded `rc == 1`, but the instrument exits on shape divergence only
(the carrier claim is gated by the Rust pin, not by the script), which made all four carrier legs read
NO-BITE. Final suite, `shape-diff-sabotage-after.txt`: `CONTROL rc=0 match_rows=11 root_reach=9/11
carrierless=2`, S1–S9 all **BITES**, `SABOTAGE_FAILED=0`, `SAB_AFTER_RC=0`.

Carrier gap re-measured against the reference capture (`carrier-gap-after.txt`):
`MISSING_REF_CARRIER_SLOTS` **13 -> 3**, with the residue named in section (j) — the two
`MarketplaceAppRole.*` slots that need two more type declarations, and `Query.webhook` whose reference
type is nullable and therefore couples to `root_declares_nullable_data`.

## 2026-12-06 (l) the first real run of the carrier leg, and the four reference frames that settled CO-1

`/tmp/mc-bm7-legs.log` was the first time `the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults`
ever ran against a database: `RECREATE_RC=0`, `DBLEG_RC=101`, `FMT_CHECK_RC=0`, `CLIPPY_RC=0`, `PURE_RC=0`,
`ERROR_LINES=0`. The red is a code verdict, not an environment event: no gate was live when the leg started
(`GATE_AT_START_harness=0`), the failure line is `handlers.rs:9741`, and `GATE_AT_END_harness=2` records that BM7
took the harness while the leg set was still running.

The failing assert was my own:

```
assertion `left == right` failed: the reference names the refusal by its subCode:
{"message":"User not found in workspace or impersonation not enabled",
 "extensions":{"userFriendlyMessage":"User workspace not found.","code":"INTERNAL_SERVER_ERROR"}}
  left: Null   right: "USER_WORKSPACE_NOT_FOUND"
```

That expected value was copied from the port's error constructor (`auth/workspace_lifecycle.rs:491`
`AuthError::new(500, "USER_WORKSPACE_NOT_FOUND", …)`), i.e. it was **source-derived, not a reference frame** —
the exact thing CO-1 was about. So the frame was measured instead of argued, read-only, on the reference's
flat plane (`/tmp/mc-ref-impersonate{,2,3}.py`, `/tmp/mc-ref-frames.log`, `/tmp/mc-ref-frames2.log`).

### The eight reference frames behind every carrier pin now in the test

| document (payload invalid by construction) | `extensions` keys | `code` | `subCode` | `userFriendlyMessage` |
| --- | --- | --- | --- | --- |
| `impersonate(userId: nil)` | code, subCode, ufm | `UNAUTHENTICATED` | `USER_WORKSPACE_NOT_FOUND` | string `"User workspace not found."` |
| `stopImpersonation` | code, subCode, ufm | `FORBIDDEN` | `FORBIDDEN_EXCEPTION` | string `"You do not have permission to perform this action."` |
| `resendWorkspaceInvitation(appTokenId: nil)` | code, ufm | `INTERNAL_SERVER_ERROR` | **absent** | string `"There is an issue with your invitation. Please try again."` |
| expired-token guard | code, subCode, ufm | `UNAUTHENTICATED` | `UNAUTHENTICATED` | **object** `{id: "z+7x/s", message: "You must be authenticated to perform this action."}` |
| `verifyTwoFactorAuthenticationMethodForAuthenticatedUser(otp:"000000")` | code, subCode, ufm | `BAD_USER_INPUT` | `INVALID_OTP` | string `"Invalid verification code. Please try again."` |
| `generateTwoFactorAuthenticationBackupCodes(otp:"000000")` | code, subCode, ufm | `BAD_USER_INPUT` | `STEP_UP_AUTHENTICATION_REQUIRED` | string `"Set up two-factor authentication before generating backup codes."` |
| `generateTwoFactorAuthenticationRecoveryCode(userId: nil, otp:"000000")` | code, subCode, ufm | `BAD_USER_INPUT` | `STEP_UP_AUTHENTICATION_REQUIRED` | string `"Set up two-factor authentication on your own account before generating a recovery code."` |
| `findWorkspaceInvitations` | — (no error) | — | — | `data` is a **list** of invitation rows |

This is the per-frame rule stated with frames rather than adjectives: `subCode` is present for a named class
and **absent** for `INTERNAL_SERVER_ERROR`; `userFriendlyMessage` is a string everywhere except the
authentication guard, where it is an object with an `id`. Two of the eight frames carry no `subCode` and one
carries the object form, so neither "always stamp it" nor "never stamp it" reproduces the reference — which
is why the writer keeps `with_sub_code` per class.

The reference was not written to. Row census around every probe, identical before and after:
`users=76 user.updatedAt_max=2026-11-30 13:58:34.076169+00 userWorkspace=69
userWorkspace.updatedAt_max=2026-11-30 13:58:34.095841+00 workspaces=67 appTokens=2634`.
`activateWorkspace` was deliberately **not** re-probed on the reference: its payload
(`displayName: "Carrier Test"`) is not invalid by construction, so firing it would be a violation even if it
turned out to refuse.

### The port side, measured on a lane server rather than through a db_test

BM7 held the harness, so the port frames came from this lane's own server booted against `nudge_ui_parity`
on `:3097` (`/tmp/mc-boot-port.sh`, `/tmp/mc-port-frames.log`) — never `nudge_workspace_test`, never
`test-workspace.sh`. Booting needed the tracked secret picker: `nudge_app_secret_env` in `pg-shared.sh`
returned `/tmp/acs-lane.env`; signing in with the secret in this lane's own env file answers
`no encryption key matches the envelope key id`, which reads as a product bug and is not one.

Before the fix, three of the eight frames diverged:

| document | reference | port | delta |
| --- | --- | --- | --- |
| `impersonate` | `UNAUTHENTICATED` + `subCode=USER_WORKSPACE_NOT_FOUND` | `INTERNAL_SERVER_ERROR`, no `subCode` | class name dropped by `from_auth_error`'s catch-all |
| the three 2FA frames | `BAD_USER_INPUT` + `subCode=INVALID_OTP`/`STEP_UP_AUTHENTICATION_REQUIRED` | `INTERNAL_SERVER_ERROR`, no `subCode`, ufm `"An error occurred."` | same catch-all |
| `findWorkspaceInvitations` | a list of rows | `{"id":null,"email":null,"roleId":null,"expiresAt":null}` | the carrier returned the REST **envelope** |
| `stopImpersonation`, `resendWorkspaceInvitation`, expired-token | — | — | already byte-identical |

`from_auth_error` had arms for `UNAUTHENTICATED`, `FORBIDDEN_EXCEPTION|USER_ALREADY_EXISTS`,
`USER_NOT_FOUND|WORKSPACE_NOT_FOUND`, `INVALID_INPUT` and the two `TWO_FACTOR_*` codes, so
`USER_WORKSPACE_NOT_FOUND`, `INVALID_OTP` and `STEP_UP_AUTHENTICATION_REQUIRED` fell through to
`_ => Self::internal(message)` and lost their names — `grep -c with_sub_code` still reads 7 in `api.rs`
because the fix **adds classes to that table**, it does not strip the stamping. The coordinator's count was
right and the reading of it was not: the seven sites are per-class arms, and the bug was three missing arms,
not one blanket stamp.

### Live type census on the served schema, not the source tables

`PORT_TYPE_CENSUS introspectable=12/12` — every one of the eleven plus `McpServerTool`, read back with
`query{ __type(name: "X"){ name kind fields { name } } }` against `:3097`:
`EnqueuedJob` 2 fields, `EventLogPageInfo` 2, `MarketplaceAppRoleFieldPermission` 5,
`MarketplaceAppRoleObjectPermission` 6, `MetadataEvent` 5, `ObjectRecordEvent` 6,
`ObjectRecordEventProperties` 4, `ObjectRecordEventWithQueryIds` 2, `PermissionFlag` 10,
`UpsertRowLevelPermissionRulesResult` 3, `Webhook` 10, `McpServerTool` 4
(`annotations, description, inputSchema, name`), and `PORT_FIELD McpServer.tools -> [McpServerTool!]!`.

### The same eight documents after the fix, and a correction to section (h)

`/tmp/mc-after-measure.log`: `BUILD_RC=0`, `CLIPPY_RC=0`, boot on the new binary (`LISTENING_after=2s`),
`TOKEN_RC=0`, `AFTER_RC=0`. Re-measured on `:3097` (`port-frames-after.log` tracked here as
`/tmp/mc-port-frames-after.log` → `rust/parity/.../metadata-types-2026-12-06/`), then diffed row for row
against the tracked capture by `mc-frames-two-sided.py` → `frames-two-sided.txt`:

```
impersonate_nil_user: MATCH keys=['code','subCode','userFriendlyMessage'] code=UNAUTHENTICATED
stopImpersonation_not_impersonating: MATCH ... code=FORBIDDEN
resendWorkspaceInvitation_nil_appToken: MATCH keys=['code','userFriendlyMessage'] code=INTERNAL_SERVER_ERROR
verify2fa_bad_otp: MATCH ... code=BAD_USER_INPUT
generate2fa_backup_codes_bad_otp: MATCH ... code=BAD_USER_INPUT
generate2fa_recovery_code_nil_user: MATCH ... code=BAD_USER_INPUT
findWorkspaceInvitations: MATCH keys=[] code=None        # data = {"findWorkspaceInvitations": []}
TWO_SIDED_FRAME_FAILS=0
```

Product changes, each one anchored to a frame in the table above:
- `metadata/api.rs`: `USER_WORKSPACE_NOT_FOUND` joins the `USER_NOT_FOUND | WORKSPACE_NOT_FOUND` arm, and
  `INVALID_OTP | STEP_UP_AUTHENTICATION_REQUIRED` join the `INVALID_INPUT` arm. Both were falling to
  `_ => Self::internal(message)`, which is why the frames carried no `subCode` at all.
- `metadata/api/handlers.rs`: `auth_friendly_message` gains `INVALID_OTP`; a new `step_up_refusal(error,
  friendly)` (the same shape as the existing `sso_exchange_refusal`) overrides the step-up text per calling
  root, because the reference stamps two different friendly messages under one class; and
  `find_workspace_invitations_root` / `activate_workspace_root` unwrap their REST envelopes.

Correction to section (h): it recorded that "two frames carry `userFriendlyMessage` as an OBJECT
(`z+7x/s`, `t7SpQO`) where the port ships a STRING". Measured on the served plane, that is only true of the
**resolver-level** `auth_graphql_error` re-render. A request that arrives with an unverifiable bearer takes
the guard path and the port emits the object, byte-for-byte the reference's frame:

```
port  : top_keys=['errors'] message="Token invalid."
        extensions={"code":"UNAUTHENTICATED","subCode":"UNAUTHENTICATED",
                    "userFriendlyMessage":{"id":"z+7x/s","message":"You must be authenticated to perform this action."}}
ref   : identical
```

`metadata/api.rs:1671 a_rejected_bearer_token_keeps_the_descriptor_shaped_friendly_message` and
`:1688 an_unverifiable_jwt_shape_carries_the_reference_error_occurred_descriptor` already pin that object,
so the residual is the string rendering inside a carrier, not the served envelope. Leg 8's comment in the DB
test was reworded for the same reason: the port's *no bearer at all* frame
(`message: "Missing authentication token"`, string friendly message) has no reference counterpart, because
the reference's middleware refuses before any resolver runs — it is a port-internal frame, not a divergence.

## 2026-12-06 (m) DT-1: the 43 edges, counted on three trees, and the measured coverage they bought

Three inventories of `const ROOT_TYPE_TEXTS` were in circulation and they disagreed because two of them
parse only single-line tuples. A trailing-comma/newline tolerant parser
(`\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,?\s*\)` over whitespace-collapsed text) gives, for the 52 roots in
`rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json`:

| tree | naive single-line | tolerant entries | multi-line tuples | roots of the 52 with no edge |
| --- | --- | --- | --- | --- |
| `origin/main` `316c2363` | 362 | 423 | 61 | 46 |
| `f02715a0` (BM8's fold, local) | 364 | 426 | 62 | 43 |
| this branch `0d375482` | 469 | 469 | 62 | 0 |

The `364` and `44` are therefore the same artifact: the folded table holds 426 entries and 43 of the 52
roots lacked an edge. `upsertRowLevelPermissionRules` is one of the 62 multi-line tuples, so a one-line grep
misses it; my first insert duplicated it and `0d375482` removed the duplicate.

Dangling-name check against the port's own `TYPE_REGISTRY` (the caution was to resolve each target type, not
trust the mutation name): `origin/main` already carried 7 names with no declaration — `Boolean`, `Int`,
`String`, `UUID`, `JSON`, plus `ValidationRule` (used by `createValidationRule`, `deleteValidationRule`,
`updateValidationRule`) and `Webhook`. The fold brought `Webhook` into the registry (7 → 6 dangling). My 43
edges reach 20 distinct types, of which 17 are declared; `Role` (23 field rows) and `Object` (28) are among
them. Two names I introduced have no declaration: `AccessGroupPropagationProgress` and `FieldConnection`.

`rust/tools/dto-field-parity.py` run twice over the same reference half, with `selection.rs` the only
variable (`eacf0afb` = before the edges, `0d375482` = after), measured not derived:

```
before  dtoFields 3815/4522 (84.4%)   dtoTypes 349/395 (88.4%)
after   dtoFields 4472/4522 (98.9%)   dtoTypes 388/395 (98.2%)
```

The denominators are identical across the pair, so the edges only added matches; none of the gain came from
shrinking what the columns count. The whole residue the instrument reports after the edges is 7 pairs /
50 fields / 3 type names, all in one class, `4-port-names-a-type-absent-from-the-registry`:

| reference type | pairs | fields | reached by roots |
| --- | --- | --- | --- |
| `ValidationRule` | 5 | 45 | create/delete/updateValidationRule, validationRules, validationRulesReadingField |
| `AccessGroupPropagationProgress` | 1 | 3 | accessGroupPropagationProgress |
| `FieldConnection` | 1 | 2 | fields |

`FieldConnection` is `pageInfo: PageInfo!` + `edges: [FieldEdge!]!`; all three shapes are in the tracked
`dto-reference-metadata-2026-12-06.json` (`AccessGroupPropagationProgress` 3 fields, `FieldConnection` 2,
`ValidationRule` 9), so declaring them needs no token mint, and `FieldEdge`/`PageInfo` are already in the
port's registry (`selection.rs:703`, `:542`) — the port even carries the same two-field shape under a
different name, `ObjectFieldsConnection` (`:740`).

DT-1b landed on this branch: the three `TYPE_REGISTRY` entries plus 14 `OBJECT_FIELD_TYPES` rows carrying
the reference's own type texts (`// rows: 580` → `594`), and
`served_roots_render_the_return_type_the_reference_names` pinning eleven of the new edges through
`__type(name: "Query"|"Mutation")` at full wrapper depth. Re-measured with the same instrument over
this file: `dtoFields 4522/4522 (100.0%)`, `dtoTypes 395/395 (100.0%)`, and the rule's added-pair census is
empty (`0 pairs over 0 type names, 0 fields`), i.e. no root is now charged for naming a type the registry
lacks. `cargo fmt --all --check` is 0 on the workspace.

## 2026-12-06 (n) the seven-carrier test's evidence trail, relocated out of the Rust body

`metadata::api::handlers::tests::the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults`
carries no inline comments; this is what those comments held, keyed by root rather than by line.

- `impersonate` privilege: the service refuses on the caller's own privilege before it resolves a target
  (`auth/workspace_lifecycle.rs:1256-1259`), so the `UPDATE core."user" SET "canImpersonate" = true` in the
  fixture is what lets that leg reach `load_target_party` and answer the reference's target-lookup refusal.
- The `frame` helper returns `(error, data)` because `payload.data` distinguishes three dispatcher framings:
  no `data` key at all = a validation failure, `data: null` = a resolver refusal on a non-null carrier root,
  `data: {…}` = an answer naming the root.
- `stopImpersonation`: the reference answers the not-impersonating refusal read-only; the stub default was
  `canRestoreImpersonatorSession: false` delivered inside `data`.
- `impersonate` refusal frame measured on the reference: `code UNAUTHENTICATED`, `subCode
  USER_WORKSPACE_NOT_FOUND`, `userFriendlyMessage "User workspace not found."`, `data: null`. The port
  already reached the REST target lookup before `9f00efb5` — the refusal string is the service's own — what
  it lacked was the envelope: `metadata/api.rs:111` is the arm mapping `USER_WORKSPACE_NOT_FOUND` to
  `unauthenticated(…).with_sub_code(…)`, and without it the class falls through to `INTERNAL_SERVER_ERROR`
  with no `subCode`. Measured: 0 occurrences of that name in `38f3f06b:…/metadata/api.rs`, 1 on HEAD.
- `findWorkspaceInvitations`: a query, so its success shape is observable on both planes. The reference
  answers a LIST (measured: its parity workspace holds one invitation); this workspace has none, so the
  parity claim is the empty list rather than the object-of-nulls the REST `{"invitations": […]}` envelope
  projected into.
- `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`: the reference's refusal is `INVALID_OTP`, and
  the service only reaches the TOTP comparison once a method whose secret decrypts exists
  (`auth/two_factor.rs:754-766`); with no row it refuses `INVALID_CONFIGURATION` first. The fixture runs
  `initiate_provisioning`, which is what the REST enrollment route does before it verifies. The method stays
  `PENDING`, so `has_any_verified_method` remains false and the recovery-code legs do not move. The stub
  default was `success: false`.
- `generateTwoFactorAuthenticationRecoveryCode`: the reference frame was captured through an ADMIN caller,
  and `assert_actor_has_security_flag` reads `roleTarget → role.canUpdateAllSettings`
  (`auth/two_factor.rs:1336-1357`). The sign-in workspace is seeded with no `core.role` rows at all, so the
  fixture inserts a `canUpdateAllSettings = true` role plus a `roleTarget` row in the shape
  `metadata/api/test_support.rs:52` and the product's own INSERT at `roles.rs:566` use; without it the
  carrier refuses `FORBIDDEN` before the step-up guard runs.
- `activateWorkspace`: answers the workspace it activated; the reference returned the principal's own
  workspace id for the same document.
- The no-principal leg: a carrier without a principal answers the port's own no-bearer frame, and a
  validation failure still outranks the guard. The reference cannot produce that frame through a resolver —
  its middleware rejects first with `message: "Token invalid."` and the object-shaped friendly message, which
  `a_rejected_bearer_token_keeps_the_descriptor_shaped_friendly_message` pins on this plane.

## 2026-12-06 (o) the scope audit: what my branch changed in the instrument, and the old-tool/new-tool A/B

`git diff --numstat 316c2363..HEAD -- rust/tools/` → `275 16 rust/tools/api-surface-diff.py`, and
nothing else under `rust/tools/`. The per-change inventory with function and line range, and the
A/B artifacts, are in `scope-audit-2026-12-06/` (`DIFFER-SCOPE.md`, `new-tool-*`, `old-tool-*`).

The denominator answer, measured rather than argued. A `def`-body census between the two file
versions says exactly ten names differ, and eight of them are on the error/write-guard path:
`build_index` (one new anchor), `line_for` (which anchor an `error-subCode` row cites), `envelope`
(one new compared slot), `fidelity_selftest` (new self-legs), `main` (new artifact key, the `byField`
tuple by name), `mutation_could_persist`, `assert_cases_cannot_persist`, `run_error_battery`. The
other two flags (`mint_expired_token`, `union_name_unknown_type`) are my parser attributing the
module-level `REFUSED_BEFORE_PERSISTENCE` / `SUB_CODE_RULE` blocks that were inserted before the next
`def`; neither function body changed a line. Every function that counts the reference side is
byte-identical: `compute_coverage` (md5 `19fa754d` on both — this is what produces
`dtoFields.referenceDeclared` and `dtoTypes.referenceDeclared`), `collect_reference_routes`,
`collect_port_routes`, `rest_metadata_routes`, `route_count_trust`, `coverage_log_lines`,
`enum_coverage_blocks`, `framing_cors_coverage`, `reference_handler_for`, `reference_serves_core_root`,
`ref_wild_prefixes` and the four token helpers. 16/16 identical.

A/B method and result. Two symlink farms over the same worktree — `selection.rs` md5 `c8a7995f7f89`
in both, `dto-reference-metadata-2026-12-06.json` md5 `4cdf1756e164` in both — differing only in
`rust/tools/api-surface-diff.py` (`HEAD` = 7617 lines `a6522815aa2f1e20`, `316c2363` = 7358 lines
`9bb481b70671621b`). In each: `dto-field-parity-capture.py --side port` then `dto-field-parity.py`,
both honouring `REPO_ROOT` so the tracked artifacts were not written. Pure Python: no cargo, no
database, no reference traffic, safe while a canonical leg was live.

| column | new-tool | old-tool |
| --- | --- | --- |
| `dtoFields` | 4522/4522 (100.0%) | 4522/4522 (100.0%) |
| `dtoTypes` | 395/395 (100.0%) | 395/395 (100.0%) |
| replay artifact leaves | 177 | 177 (0 differing, 0 added, 0 removed) |

So the instrument movement on these columns is zero; the 3815 → 4472 → 4522 movement in section (m)
is `selection.rs`. What my branch CAN move is the error family only: three new legs
(`invitation-refusal`, `invitation-cast-refusal`, `sign-up-gate`), one new compared slot
(`userFriendlyMessageKind`, so `byField` gains a key), and a new `subCodeRule` artifact section. Not
covered by this A/B, stated plainly: the full live battery needs a reference token and a live port
server and the minted token is expired, so `error-*` row counts were not re-measured old-vs-new;
BM9's `measure-batch-ledger.sh` run is the one that produces them.

## 2026-12-06 (p) two reds on my own tip, one of them caused by my own edge

`/tmp/mc-prove2.sh` ran in the first free window (`harness=0 batch=0`), `-j 1` into
`/tmp/nudge-target-meta-converge`. `CLIPPY_RC=0`; two legs red; nothing pushed.

**1. `metadata::api::selection::tests::validation_errors_carry_the_reference_positions`** —
`PIN_RC=101`, `assertion left == right failed: expected exactly one refusal for
mutation{trackAnalytics(type:5)}` with `left: 2`, `right: 1`. Cause is mine, and it is a real
behaviour change from the DT-1 work, not a flake: the `("trackAnalytics", "Analytics!")` edge means
the root now resolves to an object type, so the document violates two rules at once — the
argument-type refusal at column 30 (the case's subject) and the missing-sub-selection refusal. The
reference's own shape makes two refusals correct: `Analytics` is an OBJECT whose only field is
`success: Boolean!` (`dto-reference-metadata-2026-12-06.json`). Fix is the scenario's missing state,
not the assertion: the document becomes `mutation{trackAnalytics(type:5){success}}`, still expecting
one refusal at column 30. The missing-sub-selection class is already pinned by the neighbouring
case `("query{currentUser}", 1, 7)`, and `Analytics.success` is declared at `selection.rs:62` and
`:3384`, so the sub-selection is valid rather than a way of silencing a check.

**2. `the_seven_auth_carriers_reach_the_rest_services_instead_of_the_stub_defaults`** — `LEG_RC=101`,
now at `handlers.rs:9903`, four legs past BM8's panic point. The `metadata/api.rs:108-111` envelope
arm did move the test: the recovery-code step-up guard at `:9885` passes and the failure is the next
leg. The observed frame is not an envelope problem either —
`duplicate key value violates unique constraint "IDX_ROLE_TARGET_UNIQUE_ASSIGNED_USER_WORKSPACE"` —
so the carrier reached the service and the service aborted:

- `IDX_ROLE_TARGET_UNIQUE_ASSIGNED_USER_WORKSPACE` is a partial unique index on
  `core."roleTarget" ("workspaceId", "userWorkspaceId") WHERE "isSystemSideEffect" = false`
  (`rust/baseline/core-2.61.0.sql:4691`, identical in the port's own migration
  `rust/crates/server/migrations/core/20260101000100_core_baseline.sql:3418`).
- The seeded workspace is in `PENDING_CREATION` (measured in `nudge_workspace_test` after the leg:
  one workspace row, `activationStatus = PENDING_CREATION`), so `activate_workspace` takes the
  creation branch and its insert at `auth/workspace_lifecycle.rs:1175` runs unconditionally — while
  the principal's `(workspaceId, userWorkspaceId)` pair already has a non-side-effect target (the
  settings-role grant at `handlers.rs:9851`; leftover row measured: label `ADMIN`,
  `isSystemSideEffect = f`, same pair).
- Reference evidence, read-only on `twenty_ref`: 0 pairs carry two non-side-effect targets, and
  5 of its 77 `Admin` roles carry no target at all (`SELECT … GROUP BY` over `core."role"` LEFT JOIN
  `core."roleTarget"`). The flag cannot be the escape hatch: all 76 reference `roleTarget` rows have
  `isSystemSideEffect = false`. So the reference's invariant is "one target per pair, and an Admin
  role may be untargeted", which is the skip-the-insert shape, not a retarget.

So the product answer is at `auth/workspace_lifecycle.rs:1175-1187`: the activation insert gains
`AND NOT EXISTS (SELECT 1 FROM core."roleTarget" t WHERE t."workspaceId" = $1 AND
t."userWorkspaceId" = $3 AND t."isSystemSideEffect" = false)`. A principal who already holds a
non-side-effect role target keeps it and activation completes instead of returning a raw database
error. No assertion, expected value, or `#[ignore]` was touched; the pin still requires
`error.is_none()` for the activation leg.

Deviation I want on record: the fixture's ordering (grant a settings role, then activate) is the
combination that exposed this, and it is a state a real deployment reaches — an admin pre-assigning a
role to a member of a workspace that has not finished activation. Before this commit the port 500s on
that sequence; the reference's data shows it cannot.

### (q) The third CO-1 class: the carriers built their own frame

Measured on `0816c58a`, the carrier leg advanced past the `roleTarget` fixture red and died at the
next assertion (`handlers.rs:9921` pre-strip numbering):

    left:  {"message":"Missing authentication token","extensions":{"code":"UNAUTHENTICATED"}}
    right: {"message":"Missing authentication token","extensions":{"code":"UNAUTHENTICATED",
            "subCode":"UNAUTHENTICATED",
            "userFriendlyMessage":"You must be authenticated to perform this action."}}

The right-hand side is the reference's own captured answer for `/metadata` with no credential
(`impersonate/reference-frame.json`, and `../error-transport/ref.json` result[71],
`token_state: none`). The plane already had a mapper that produces exactly that frame, pinned at
`metadata/api.rs:1655`, but fourteen carrier sites constructed `GraphQlError::unauthenticated(...)`
directly instead of routing through it, so they carried the message and dropped both extensions.
`0ce7b7ae` replaces those fourteen sites with one helper that calls the mapper:
five `GraphQlError::unauthenticated(MISSING_AUTHENTICATION_TOKEN)` (mine) and nine
`GraphQlError::unauthenticated("Missing authentication token")` (the earlier carriers). No assertion
was touched, and the HTTP label is unchanged because `from_auth_error` answers the same
`Self::unauthenticated` variant — the early return at `metadata/api.rs:91` only adds extensions.

A/B on the same test, same tree, one variable (the frame construction):

| state | result |
| --- | --- |
| before `0ce7b7ae` | `LEG_RC=101`, panicked at `handlers.rs:9921` on the frame above |
| after `0ce7b7ae` + `8d76f87b` | `CARRIER_RC=0`, `test result: ok. 1 passed; 0 failed; 2756 filtered out; finished in 1.10s` |

Fixing the frame moved the leg forward and exposed an assertion the run had never reached: the
`impersonate(input: { userId: "x" })` document, which the reference refuses at validation with
`Unknown argument "input" on field "Mutation.impersonate".` (captured twice in
`carrier-arm-2026-12-05/ref-carrier-arm-frames.json`, `argShapeProbe` and `fieldShapeProbe`, ahead of
the required-argument errors). The port's wire path produces the same frame — `metadata/api.rs:631`
validates any `is_validated_root` field and returns `error_payload` before dispatch — but the test
helper `dispatch_auth_root` hands the parsed field straight to `dispatch`, so that leg was asserting
a route behaviour through a path the route never takes. `8d76f87b` runs the leg through the served
validator and the served payload builder; the expected message, the expected `code`, and the
no-`data` requirement are unchanged.

Comment strip for the same fold: 39 added comment lines removed from `handlers.rs`, their content
moved to `carrier-anchors-2026-12-06.md`. The `///` count went 96 to 59, which is exactly the
`316c2363` baseline, so no comment that predates this branch was touched and none of my own survived.

Still open at the time of writing, because a canonical harness took the window at 20:57:55Z
(`WINDOW harness=2 batch=1`, so the db driver refused to run) — the first two are closed in sections
(r) and (s) below:

- the whole `metadata::api` module pass over these fourteen carrier sites (pins leg and clippy are
  measured green: 288 passed / 0 failed, `CLIPPY_RC=0`);
- flip legs for the new helper, so the frame pin is proven non-vacuous the way the other CO-1 pins are;
- the `stopImpersonation` restore-session ceiling and the `INVALID_CONFIGURATION` reference frame.

## r) The module pass, and why its first red was not a code verdict

First run on the pushed tree `f6ed7760`, window measured open (`harness=0 batch=0`, `DBLOSS=0`, so
not the lane-races-a-gate class): `META_RC=101`, `415 passed; 7 failed`. Every one of the seven is my
driver's environment, not the code:

- four legs (`sign_in_and_login_token_exchange…`, `…password_reset_link…`, `…send_invitations…`,
  `the_seven_auth_carriers…`) panicked with `Connection refused (os error 61)` because
  `query/runner/test_support.rs:22` reads `TEST_REDIS_URL` and falls back to the literal
  `redis://127.0.0.1:6397` when it is unset; the same run recorded `LISTENER_6397=0`, so nothing
  binds that port.
- three legs (`events.rs:825`, `service.rs:12816`, `service.rs:12956`) failed on
  `VarError::NotPresent`: `metadata::api::events.rs:824` and `metadata/api/service.rs:4043` do
  `.expect("test-workspace.sh configures metadata token Redis")` on `TEST_METADATA_REDIS_URL`.
  Four plus three is exactly seven.

The canonical harness exports both names at `rust/tools/test-workspace.sh:216-217`; my first driver
exported only `NUDGE_TEST_DATABASE_URL`. Control re-run with the two names read through
`pg-shared.sh`'s `nudge_redis_url_live` (the shared `infra-redis-1`, no redis of my own, no literal
port), same tree, same filter, `-j 1`:

    META2_RC=0   test result: ok. 422 passed; 0 failed; 2335 filtered out; finished in 53.81s
    REFUSALS=0   NOTPRESENT=0   DBLOSS=0   LISTENER_6397=0

so the whole `metadata::api` module, including the fourteen rewritten carriers, passes on the pushed
tree. `CLIPPY_RC=0` (`-j 1 -p nudge-server --lib -- -D warnings`) and `FMT_RC=0` (`cargo fmt --all
--check`) hold on the same commit.

## s) Flip legs: the frame pin and the validation pin both bite

Three single-value flips, each reverted before the next, `CLEAN_TREE=0` after the suite:

| flip | changed value | result | what it proves |
| --- | --- | --- | --- |
| F1 | `missing_token_refusal` body back to a bare `GraphQlError::unauthenticated("Missing authentication token")` | `FLIP_RC=101`, panic `handlers.rs:9865` | the subCode reaches the carriers only through the mapper |
| F2b | `metadata/api.rs:93` `"subCode": "UNAUTHENTICATED"` to `"XNAUTHENTICATED"` | `F2B_CARRIER_RC=101`, `F2B_MAPPER_RC=101` (39 passed / 1 failed) | the carrier frame is literally produced at that line, and the plane's own mapper pin is non-vacuous for the value too |
| F3 | `metadata/api/selection.rs:12977` `"Unknown argument"` to `"Unknownd argument"` | `FLIP_RC=101`, panic `handlers.rs:9887` | the rewritten leg reads the product message, it is not a canned string |

F2b's panic shows the flipped value inside the served frame (`left: … "subCode": String("XNAUTHENTICATED")`)
against the literal expectation (`right: … "subCode": String("UNAUTHENTICATED")`), so the assertion is a
literal comparison rather than something derived from the helper it tests. A control run after the
revert gives `CONTROL_REVERT_RC=0`, `test result: ok. 1 passed; 0 failed`.

Two mis-reads in my own first pass, recorded because they cost a cycle each:

- `COMPILE_ERR=1` on F1 and F3 was cargo's own `error: test failed, to rerun pass` notice, not an
  `error[E…]` line. The counts became meaningful only after grepping `^error\[E`.
- The first F2 attempt asserted one occurrence of `"subCode": "UNAUTHENTICATED",` and failed with
  `anchor count=3` (the early return, the `"UNAUTHENTICATED"` arm at :101, and a test's expected json at
  :1663). The python aborted, nothing was written, and the `FLIP_RC=0` it printed was a run of the
  unflipped tree — a clean-tree control, not a no-bite verdict. The corrected driver checks
  `git diff --name-only` before reading any rc.

## t) The recovery-guard leg: what actually fixed it, and the collision I found after

The coordinator's red was `FORBIDDEN` / `FORBIDDEN_EXCEPTION` where the reference answers
`BAD_USER_INPUT` / `STEP_UP_AUTHENTICATION_REQUIRED`. No commit of mine reorders anything: the port's
order matches the reference. `eacf0afb` fixed it as a **fixture arm**, and the coordinator's diagnosis
of the path is right about which check answered, wrong about it being a product defect:

| what | where |
| --- | --- |
| the permission gate that refused first | `auth/two_factor.rs:1337` `assert_actor_has_security_flag`, reading `roleTarget -> role.canUpdateAllSettings` at `:1348` |
| the step-up guard that was never reached | `auth/two_factor.rs:811` `assert_fresh_step_up`, raising the class at `:823` (missing OTP) and `:833` (no verified method) |
| the class-to-frame mapping | `metadata/api.rs:114` — `INVALID_INPUT \| INVALID_OTP \| STEP_UP_AUTHENTICATION_REQUIRED => user_input`, subCode kept |
| the arming the leg now does | `metadata/api/handlers.rs:9792-9812` — insert an `ADMIN` role with `canUpdateAllSettings = true` and target it at the caller |
| the pins | `metadata/api/handlers.rs:9775` and `:9832` (both assert the `STEP_UP_AUTHENTICATION_REQUIRED` subCode); `:9752` is the sibling `INVALID_OTP` leg armed by `initiate_provisioning` |

The sign-in fixture workspace had no role rows, so the carrier refused before the guard. A non-admin
caller still gets `FORBIDDEN` from the port, and that is what the reference does for a non-admin caller
too — the reference frame was captured through an admin.

After that, re-reading my own arming block for the fold turned up a hazard the parity database cannot
show. `core."role"` carries `IDX_ROLE_LABEL_WORKSPACE_ID_UNIQUE UNIQUE (label, "workspaceId")`
(`migrations/core/20260101000100_core_baseline.sql:2332`) and `core."roleTarget"` carries
`IDX_ROLE_TARGET_UNIQUE_ASSIGNED_USER_WORKSPACE ON ("workspaceId","userWorkspaceId") WHERE
("isSystemSideEffect" = false)` (:3418, with `isSystemSideEffect boolean DEFAULT false` at :1626).
My inserts were bare, so they pass only on a workspace that has no `ADMIN` role and no assigned target
yet — which is exactly the parity fixture, and the opposite of `nudge_workspace_test`, where a
workspace created through the app path already has both. On the harness database the leg would have
failed with `23505`, the same class `03fb8957` removed from `activate_workspace`. Both inserts are now
idempotent:

    ON CONFLICT (label, "workspaceId") DO UPDATE SET "canUpdateAllSettings" = true RETURNING id
    ON CONFLICT ("workspaceId", "userWorkspaceId") WHERE "isSystemSideEffect" = false
        DO UPDATE SET "roleId" = EXCLUDED."roleId"

`assert_actor_has_security_flag` asks `SELECT EXISTS(...)` and does not filter on
`isSystemSideEffect`, so repointing the one assigned target at the settings-capable role grants the
flag either way and keeps the row shape the reference has (the census showed 0 of 76 reference targets
flagged as a system side effect). Compile proof while a canonical leg was live: `-j 1`, own target
dir, `--no-run` so no db test executed — `COMPILE_ERRORS=0`, `Finished test profile in 17.51s`. The
leg itself is not re-measured until the window opens.

## u) The 44 edges are all in, and the two "missing" ones are a parse artifact

Re-derived on the coordinator's own folded tree `f3491290`, not on my working copy. Three ways of
reading the same file:

| parser | entries seen | `upsertRowLevelPermissionRules` | `accessGroupPropagationProgress` |
| --- | --- | --- | --- |
| same-line regex (what `root-type-edges-verified-2026-12-06.json` reports as `table_entries: 406`) | 406 | absent | absent |
| regex tolerant of a newline and a trailing comma | 469 | `UpsertRowLevelPermissionRulesResult!` | `AccessGroupPropagationProgress!` |
| the tracked instrument (`const_block` + `tuples_at_depth`, `tools/api-surface-diff.py:635`) | 469 | present | present |

The 63-entry difference is formatting: those tuples are written across four lines with a trailing
comma after the type, which a per-line match cannot see. The two contested edges sit at
`selection.rs:4926-4929` and `selection.rs:5513-5516` in that tree, verbatim:

    (
        "upsertRowLevelPermissionRules",
        "UpsertRowLevelPermissionRulesResult!",
    ),

so no lines need adding and the DTO columns will not move from a fix that is already there. On the
same instrument parser: `origin/main 316c2363` = 423, my tip = 469, the fold = 469 (+46 roots, all 44
queue rows covered, 0 base-name mismatches, `type_name_not_found_in_port` is empty and correctly so —
`AccessGroupPropagationProgress`, `FieldConnection`, `ValidationRule` are all edge targets in the
table). The `364` and `406` figures in the queue and the verification artifact are the same
same-line parse run at two different moments; neither is what the scorer reads.

One real caveat the parse cannot dissolve: two of the added edges point at `JSON`
(`getAvailablePackages`, `getToolInputSchema`, the literal at `selection.rs:72`). `JSON` is a scalar,
so those two roots contribute type units but no field units, and the missing-field figure cannot
close to zero by edges alone.

## v) What each new differ leg scores

`+275/−16` against the merge base (`git diff --numstat $(git merge-base origin/main HEAD)..HEAD --
rust/tools`); the `+259/−16` figure is the same region measured against the folded tree.

| addition | what it reads | what a row means |
| --- | --- | --- |
| `ERROR_ENVELOPE_FIELDS` (:5355) + `envelope_field_diffs` (:5360) | the ten measured keys of one refused call's frame: `http`, `code`, `subCode`, `extensionKeys`, `userFriendlyMessage`, `userFriendlyMessageKind`, `httpExtension`, `hasData`, `contentType`, `hasLocations` | a row `error-<field>` in the `<plane>/error` group, identity `<case>/<field>`, reference value vs port value — one row per field that differs, so a red names the key, not the request |
| `SUB_CODE_RULE` (:5626) + `sub_code_rule_record` (:5629) | `(code, subCode is not None)` for both sides of every leg that scored an envelope, including the agreeing ones | not a row: an aggregate written to the JSON artifact as `subCodeRule` (:5037) — `legsCompared`, `legsAgreeing`, `byReferenceCode`. It answers "when the reference stamps a subCode, does the port stamp one for the same code", which a row list of differences cannot show |
| `REFUSED_BEFORE_PERSISTENCE` (:5550) + `refusal_proof_missing` (:5561) | a named ref-anchored capture per excused write root, checked for the needles that prove the refusal and the non-write (`signUpInWorkspace` → `"code": "FORBIDDEN"`, `"subCode": "SIGNUP_DISABLED"`, `"changed": false`) | not a row: a pre-flight `SystemExit` (:5685) so an excused root cannot survive the removal of the capture that excuses it. `mutation_could_persist` (:5583) consults the same table |
| `assert_excused_roots_are_exercised` (:5692) | the full battery case list | not a row: a `SystemExit` when a root is on the exemption table but no case exercises it, so an exemption cannot silently widen the write guard |
| selftests (:3101-3106, :3239-3305) | synthetic pairs, no live traffic | both directions of the envelope comparison must report exactly `["subCode","extensionKeys"]`, an object-vs-string friendly message must report a kind delta, an object-vs-object control must not, and a cross-code pair must agree on the rule table |

No row kind was added or dropped, `CORE_ROOT_FIELDS` is still 3 and `UNION_REGISTRY` is still 0, so
the published percentages remain comparable run to run.

## w) recordPermissions: the root was a stub, and the two refusal phases answer different frames

The census lane measured the resolver as dead and handed it over. The cause is dispatch order:
`metadata/api/handlers.rs` reaches `name if super::service::stub_root(name).is_some() => stub_root(ctx)`
before any core helper, and `recordPermissions` was declared only in `STUB_ROOTS`
(`service.rs:14018`), so the stub answered `[]` for every document and the cap plus the two UUID
coercions in `query/entry/graphql.rs:4015-4031` had no caller. The fix follows the house idiom for an
implemented root: keep the `STUB_ROOTS` declaration (the 477-root pin in `operation_kind.rs:255` and the
introspection legs quote it) and add an explicit arm ahead of the fallback — `handlers.rs:292`.

**Reference frames, captured two-sided** (`record-permissions-2026-12-06/ref-frames.json`, probed with a
lane-minted token that returned 10 `objects` rows before any leg was written):

| leg | reference |
| --- | --- |
| `interleaved-4` | 4 entries, grouped by object in first-appearance order, not document order |
| `duplicate-target` | 1 entry for a repeated `(objectMetadataId, recordId)` pair |
| `empty-list` | `[]` |
| `at-limit-100` | 100 entries, all four flags `false` |
| `cap-101` | http 200, `Too many permission targets`, `BAD_USER_INPUT`, `"data":null` |
| `bad-object-uuid` / `bad-record-uuid` / `two-bad-uuids` | http 400, `Invalid UUID: '<raw>'`, `GRAPHQL_VALIDATION_FAILED`, extensions `{value, http:{status:400}, userFriendlyMessage}`, one error per bad field |
| `numeric-object-id` | http 400, `UUID must be a string`, same frame without `value` |
| `cap-and-bad-uuid` | http 400 — the coercion runs before the cap |
| inline literal, quoted | http 200, `Invalid UUID: '<raw>'`, `INTERNAL_SERVER_ERROR`, extensions `{userFriendlyMessage}`, no location, only the first bad value |
| anonymous | http 200, `Missing authentication token`, `UNAUTHENTICATED` + `subCode`, `"data":null` |
| real pair | **all four flags `true`** for an object/record the admin token can read |

Two claims in the handover needed correcting against that capture. The reference does not answer
all-false "including a real seeded object/record pair" — the all-false reading belongs to targets that
resolve to nothing, so a consumer cannot treat it as the fixed answer; and the refusal is not one
frame: the variable path is refused pre-execution at http 400 with no `data` key, while an inline
literal is refused inside execution at http 200 with `"data":null`. Because the served status is
chosen by `metadata/api.rs:639-668` from the gate outcome, only the first belongs in
`selection::validate`; a UUID guard raised in my dispatch arm would have answered 200 and read as a
green leg against a 400 reference.

**What the port now does.** `selection.rs` carries the strict form rule (`is_canonical_uuid`) and the
variable-frame builder (`uuid_variable_refusal`), reached through the registry: the two
`RecordTargetInput` fields now declare kind `"UUID"` (`selection.rs:10743-10744`), which is the shape
the walker already uses for `E:`/`I:` markers. `handlers.rs:2611` (`record_permission_target_form`)
carries the inline refusal with the execution-phase frame, and `service.rs:2431`
(`record_permission_null_data_root`) makes every refusal of this root propagate `"data": null`, which
is what all three measured refusal codes do. The emission order in `graphql.rs:4018-4047` changed from
document order to the reference's object grouping (stable sort on first-appearance object rank, so
records keep their own order inside a group).

**Pins.** `metadata::api::selection::tests::a_record_permissions_uuid_target_refuses_before_the_operation_runs`,
`metadata::api::handlers::tests::an_inline_record_permissions_target_refuses_in_the_resolver_phase`,
`metadata::api::handlers::tests::the_record_permissions_cap_refusal_keeps_the_reference_descriptor`
— all three non-db, all three ran in `-j 1` against `/tmp/nudge-target-meta-converge` on 2026-12-06 and
passed. `metadata::api::handlers::tests::the_metadata_record_permissions_root_resolves_each_target_the_reference_groups`
is db-backed: it returns early when `NUDGE_TEST_DATABASE_URL` is unset, so its `ok` outside a harness is
NOT a verdict. Grep that name in the batch harness log for the leg lines (grouped order, dedupe, empty
list, the 100/101 cap, the inline frame, the anonymous frame). Flip legs are measured in
`record-permissions-2026-12-06/FLIPS.md`: the marker and the inline message flips both bite
(`RC=101`, panics at `selection.rs:19294` and `handlers.rs:11736`), while the dispatch-arm and
`MAX_TARGETS` flips do not bite on the non-db set — those pins call the helpers directly, so the arm and
the cap boundary belong to the db leg above.

**Left deliberately open, for the census lane to score.** (1) The strict form rule is scoped to
`RecordTargetInput`, the one input type captured two-sided; the reference's rule is a scalar rule, so
`recordSharing`/`setRecordShare`/`removeRecordShare` (same DTO) and the roots with a bare `UUID!`
argument probably refuse too, but none of those legs were probed. Widening means adding the `"UUID"`
kind marker row by row as each is measured. (2) The port's general variable-coercion frames lack the
reference's `http`/`userFriendlyMessage` extensions (visible in `missing-both`, `null-item`,
`unknown-field`); my four legs build the reference extensions directly instead of going through
`push(from_var = true)`, so no existing leg's expectation moved. (3) The inline non-string case cannot
be observed: an unquoted value there is a parse error before any scalar runs. (4) A permission-denied
leg for a real pair needs a member whose role cannot read the object, which cannot be produced on the
read-only reference without writing — that is a CEILING with the reason named, not a row to close.

## (x) The FO tier: the authored metadata field lists now publish declaration order

**What the tier measured** (`rust/parity/coverage-census-2026-12-05/field-order/`, rows
`FO-1..FO-16`, tally line at `README.md:73`): `pairs_divergent=294` of `pairs_walked=474` - 190
`OBJECT.fields` of 249 resolvable and 104 `INPUT_OBJECT.inputFields` of 225 - with
`member_set_diffs=2` (those two differ by members, not order) and `non_alphabetical=1`. 293 of the 294
port lists were alphabetical; the reference list is alphabetical in 0 of them. The census README
already ruled out a runtime sort on this path (`field_path_sort_sites=0`): `type_fields_answer` emits
`fields.to_vec()` and the path to the wire has zero `.sort` calls, so the divergence lives in how the
tables are written.

**The reorder, three passes.** Pass 1 rewrote 288 lists by moving whole lines/blocks inside an
entry's own array (182 `TYPE_REGISTRY`, 97 `INPUT_TYPES`, 9 `REF_ABSENT_TYPES`), matching an entry
by its name line. It was conservative by construction: an entry was touched only when its name
multiset equalled the reference's, so no position was ever guessed. Two passes were then forced by
the new pin, which is the point of having a pin instead of a script log:

- 15 entries are written on ONE line - `("ObjectEdge", &["cursor", "node"], &[("node", "Object")]),` -
  so a name-line matcher never saw them. `ObjectEdge`, `FieldEdge`, `IndexEdge`, `RolePermissionFlag`,
  `AuthToken`, `AgentChatEvent`, `AppKeyValue`, `AutocompleteResult`, `BillingPartnerCode`, `EditSso`,
  `File`, `GettingStartedWorkflow`, `InviteSuggestion`, `SendInvitations`, `SetupSso`.
- 1 entry is a name line followed by a COMPACT tuple array -
  `&[("filename", "String!", true, ""), ("id", "UUID!", true, "")]` (`FileAttachmentInput`). Pass 1
  rebuilt compact arrays from every quoted string on the line, so its own multiset check failed and
  it skipped the entry. Rewriting whole items instead of names covers both shapes.

**Two pins that quoted the old order were retargeted, not weakened.**
`a_signed_type_answer_publishes_object_field_deprecation_on_the_wire` asserted the deprecated pair
list starting with `isCustom=`; the reference's `View` list puts `openRecordIn` at index 11 and
`isCustom` at 36, so the frame now names that order.
`the_metadata_plane_declares_mcp_server_tool_the_way_the_reference_does` asserted
`annotations description inputSchema name` under the comment "the registry's is alphabetical, so only
the set is comparable across the two planes" - CC-2 measures the reference declaring
`name description inputSchema annotations`, and the registry now agrees, so the comment is gone and
the assertion is an ordered one. A set-only comparison that is only true because the port is wrong is
not a contract.

**The tier's first in-tree contract.**
`the_metadata_registry_publishes_field_lists_in_the_reference_declaration_order` reads two tracked
reference captures with `include_str!` - `ref-field-order.json` (480 names, the half the ledger
instrument scores) and `rust/parity/metadata-missing-types/ref-type-shapes.json` (11 more types, whose
`fields` carry `name` in declaration order) - into one universe, and for every tabled type whose name
multiset matches, asserts the registry's order equals the reference's. `McpServerTool` is in neither
capture: it was registered on the port after the FO window closed, so its order comes from an explicit
`SUPPLEMENTAL_ORDER` row citing CC-2's measurement. That row is what makes the pin bite on the MCP
type; without it the name-multiset guard simply skipped the entry and the flip walked past.
The pin counts what it compared (`object_comparable >= 150`, `input_comparable >= 80`) and how many of
those comparisons carry a real obligation (`order_witnesses >= 200` non-alphabetical lists), so an
empty or unparseable capture turns the leg red instead of quietly vacuous.

| leg | measured |
| --- | --- |
| `metadata::api::` module | 428 passed, 0 failed |
| the three order legs, `--exact --test-threads=1` | each `1 passed; 0 failed` (`RUNNING=1`) |
| `cargo fmt --all --check` | 0 diffs |
| flip suite | 5 flips, every witness leg `rc=101` with exactly one test running - `rust/parity/meta-converge-2/field-order-2026-12-06/FLIPS.md` |

**The root tier is a different mechanism, and FO-4/FO-5's anchor is wrong.** `Query.fields` and
`Mutation.fields` are not read from `TYPE_REGISTRY`: `type_fields_answer` asks
`operation_kind::roots_of_type_name`, and that function ends in `names.sort_unstable()`
(`rust/crates/server/src/metadata/api/operation_kind.rs:194`). So the root-order divergence is a
runtime sort, exactly the thing the README says the type path is NOT. Reordering tables cannot close
FO-4/FO-5, and the authored fix needs an explicit root declaration order: `ROOT_KINDS` carries only
50 query and 86 mutation names (the reference has 163 and 309 - the rest come from
`service.rs::STUB_ROOTS`), and `SUBSCRIPTION_ROOTS` is the one root list whose set already equals the
reference's (`eventLogsLive exportRecords logicFunctionLogs onAgentChatEvent onEventSubscription` vs
the reference's `onEventSubscription logicFunctionLogs onAgentChatEvent eventLogsLive exportRecords`).

**A lane must not run those two modules against the shared Redis.** A whole-lib non-db sweep came
back `2505 passed; 10 failed`. Three fail on `VarError::NotPresent` (env-gated db legs, expected with
no harness URL). The other seven - `workflow::queue::tests` (5) and `webhook::service::tests` (2) -
were attributed by replaying them on the same tree: each of the five named legs run alone reads
`rc=0` with `1 passed`, and both modules run with `--test-threads=1` read `9 passed; 0 failed` and
`20 passed; 0 failed`. Same bytes, different verdict only when they run in parallel against
`redis://127.0.0.1:6379`, because the legs `DEL` process-wide queue keys. The canonical harness is
unaffected (it exports its own private redis), so this is lane discipline, not a product row.

**What actually moves the FO rows.** The emitter reads the two tracked halves, not the source, so a
registry reorder changes no ledger state until both halves are re-walked. `FO-15` scores the delta
between the two `capturedAt` stamps, which is why the re-capture must walk both sides in one run -
that is now tracked as `rust/tools/capture-field-order.py` (probe-then-refuse: a side whose
`__type(name:"Person")` answers no field names aborts before anything is written, so a dead token
cannot erase an intact half).

**What stays OPEN, with the reason.** `FO-12`/`FO-13` (`CreateViewInput` +3 members,
`UpdateViewInput` +1) diverge by MEMBERS, so they were never reorder candidates. `FO-11`
(`UserWorkspace.fields`) is the list that is neither the reference's order nor alphabetical, and its
name multiset does not match the reference's either, so the reorder skipped it. And of the comparable
lists, 17 object and 25 input lists are alphabetical because the reference's own declaration order IS
alphabetical there - those carry no obligation, which is why the pin floors on non-alphabetical
witnesses rather than on the list count.

## (y) The three root lists: an authored order in `operation_kind`, and the sort that no longer runs

**Why the registry fix could not reach them.** `selection.rs` owns the field order for everything in
`TYPE_REGISTRY`, and section (x) made that emission preserve authoring order. The three roots are not in
that table at all: `type_fields_answer` (`selection.rs:13559`) branches on the name and hands
`Query`/`Mutation`/`Subscription` to `operation_kind::roots_of_type_name`. So the first re-capture after
the six-input fix left exactly three divergent pairs and reported `FO-2` unchanged at 3 of 249 - the
residue was never a registry problem. `roots_of_kind` built its list by filtering `ROOT_KINDS` plus
`service::STUB_ROOTS`, then ending in `names.sort_unstable(); names.dedup();`, which is the only place in
the metadata plane that still invented an order at request time.

**The authored table.** `operation_kind::ROOT_DECLARATION_ORDER` is a `&[(&str, &[&str])]` of **477
names** - 163 `Query`, 309 `Mutation`, 5 `Subscription` - generated from the reference capture and left
in rustfmt's expanded form so a future re-flow is a diff, not a re-wrap. `roots_of_kind` now keeps the
serve set exactly as it was (a table name the port does not serve is skipped; a served name missing from
the table falls to the tail in its old alphabetical order), and emits the intersection in table order
first. The table was checked against the capture it came from: `Query` 163, `Mutation` 309, `Subscription` 5
names, **order-equal and set-equal on all three** (477 total, both halves reporting the same lengths). So
the alphabetical tail contributes nothing for any root, and an untabled served name would have shown up as
an ordering mismatch rather than hiding.

**The pin, and the guard that makes the deleted sort a claim.** One test now compares all three root
lists against the capture: each must be non-empty, member-set equal, and byte-for-byte in the captured
order, and each carries `assert_ne!(alphabetical, served)` so the `sort_unstable` returning would go red
on its own rather than quietly re-aligning the first three assertions.

**What the flip showed (Suite 6, `field-order-2026-12-06/FLIPS.md`).** Swapping two adjacent names inside
the `Query` row produced `rc=101` with `0 passed; 1 failed; 2768 filtered out`, panicking at
`selection.rs:17355` - the root leg, not one of the registry legs the earlier suites already witnessed.
The restored base is green on the same pin, so the red is the authored value and nothing else.

**The measured walk after the change** (third re-capture, both halves in one run):
`FO_TALLY rows=15 CLOSED=11 OPEN=4 pairs_divergent=0 pairs_walked=474 member_set_diffs=2
non_alphabetical=0`, `FO_XCHECK shared=474 ref_only=6 port_only=0 window_delta_s=7 anchors_missing=(none)`,
`FO_MOVEMENT closed_to_open=0 open_to_closed=9 untracked_new=0 tracked_absent=1 closed_to_ceiling=0`.
The order metric across the three walks: **294 -> 9 -> 3 -> 0** divergent pairs, on the same 474 shared
pairs and the same instrument, with each step attributable to one authored edit.

**What the zero does and does not cover, for the coordinator's CC-30 row.** `pairs_divergent` is the
field-order comparison the FO instrument makes between the two planes' `/metadata` answers for every
shared type name - object `fields` and input `inputFields`, roots included. It is 0 with
`non_alphabetical=0` and `selection_sort_sites=12` (the remaining sort sites are in the projection and
field-path code paths, which the same walk scores through `field_path_sort_sites=0`). It does **not**
cover the two `member_set_diffs`, which are `CreateViewInput`/`UpdateViewInput` carrying different
members (`FO-3`, `FO-12`, `FO-13`) and the record-aggregate path (`FO-14`) - those stay OPEN by mechanism,
not by residue of this unit. The tradeoff accepted here: the table is a snapshot of a reference capture,
so a reference upgrade that reorders root names surfaces as a red pin in this test instead of a silent
divergence, which is the behaviour the tier was created to get.

## (z) CC-31: unions answer `possibleTypes`, and the schema list stopped double-bookkeeping two names

**What the row claimed and what the code actually did.** The census lane filed CC-31 as two failures of
one subsystem: the port answered `possibleTypes` with zero members for all three declared unions, and two
of the three names appeared twice in `__schema{types}`. Both read straight off the source.
`introspection_type_answer` had branches for `kind`/`name`/`enumValues`/`fields`/`inputFields` and fell
through to `Value::Null` for everything else, so a `possibleTypes` selection on a union answered null -
the list existed only behind `union_member_types`, which no answer path called. And `schema_type_universe`
pushed a `UNION` row for every `UNION_REGISTRY` entry and an `OBJECT` row for every `TYPE_REGISTRY` entry
with no cross-check, while `WidgetConfiguration` and `PageLayoutWidgetPosition` are in both tables. That
is the whole of the 620-over-618 the row counted: 618 unique names plus those two.

**The change.** `possibleTypes` now answers from `union_member_types` for `kind == "UNION"`, each member
as its own `{name, kind:"OBJECT"}` node, in registry order; a non-union selection of the field still
answers null. The universe loop skips a `TYPE_REGISTRY` name that is a declared union, so the list agrees
with what the single-type lookup already resolves (`resolve_introspected_type` has always preferred
`UNION_REGISTRY` over `TYPE_REGISTRY`, which is why only the LIST was wrong, not the lookup).

**The pin** (`a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe`) walks
all three unions through the answer path and asserts the reference's own captured member counts -
`CommandMenuItemPayload` 2, `PageLayoutWidgetPosition` 3, `WidgetConfiguration` 29, values the census lane
measured on the reference at 01:44:21Z and recorded in its CC-31 row, so the expectation is the other
side's answer rather than a copy of my table. It also asserts an OBJECT (`PageLayoutWidget`) carries the
`possibleTypes` KEY with a null value - indexing a `Value` answers null for a missing key, so presence is
the part that discriminates - and that `__schema.types` lists no name twice while each union appears once
with `kind=UNION`.

**Flips, both biting, one test each.**

| flip | authored value changed | leg that went red | panic anchor |
| --- | --- | --- | --- |
| f1 | the `possibleTypes` answer branch deleted | the union list leg | `selection.rs:19422` "a union answers a possibleTypes list" |
| f2 | the universe `union_names.contains(name) { continue }` skip deleted | the duplicate-name leg | `selection.rs:19499` `left: 620` vs `right: 618` |
| base | none (restored from snapshot) | - | `1 passed; 0 failed` |

f2 is the measurement of the row's own number: the port's list is **618 rows over 618 unique names** after
the skip, and 620 without it. f1 and f2 fail different assertions, so the two halves of the row are each
witnessed by a leg rather than by the same one twice.

**What this unit does NOT claim yet.** The port side is now pinned against the reference's captured
counts, but a fresh live two-sided walk has not been taken since the change: the docker daemon went down
at 19:38 local (reference :3001, `infra-db-1` :5432 and `infra-redis-1` :6379 all closed, `docker info` =
"Docker Desktop is unable to start"), so no re-capture exists and CC-31 stays OPEN in the ledger until the
instrument reads both halves. The numbers above are what the coordinator needs to flip it once the
reference answers again.

## (aa) CC-28: the six spec meta types now resolve, and the one name the port is short of stays named

**What the row measured.** All six GraphQL spec meta OBJECTs (`__Schema`, `__Type`, `__Field`,
`__InputValue`, `__EnumValue`, `__Directive`) appear in the port's aggregate `__schema{types}` walk, but a
per-type probe `__type(name:"__Type")` returned `{"data":{"__type":null}}` on the port while the reference
resolved all six with field lists of 6 / 11 / 7 / 6 / 4 / 7. The differ cannot see this class because it
excludes `__`-prefixed names on both sides, which is exactly why it survived as its own row.

**The cause was one missing probe, not a missing table.** `META_TYPES` already holds every one of the six
with its field names and type references, and `schema_type_universe` pushes them as OBJECT rows - that is
why the aggregate list had them. But `resolve_introspected_type` consulted `ENUM_VALUES`, `SCALAR_TYPES`,
the roots, `UNION_REGISTRY`, `TYPE_REGISTRY`, union members and `INPUT_TYPES`, and never `META_TYPES`, so
every per-type lookup answered `None` and `introspection_type_answer` returned null before it could reach
a field list. The fix is the missing probe plus one branch in `type_fields_answer` that takes the entries
from `meta_fields`; the `declared` chain needed its own case because meta types are not in
`OBJECT_FIELD_TYPES`, and the existing `introspected_type_ref_answer` does the rest - `__Type.fields`
carries `type { kind name ofType { kind } }` through the same path the object plane already uses.

**The pin** (`every_spec_meta_type_resolves_as_an_object_and_answers_its_own_field_list`) asks kind, name
and `fields { name type { kind name ofType { kind } } }` for the five types whose counts the row records -
`__Schema` 6, `__Type` 11, `__InputValue` 6, `__EnumValue` 4, `__Directive` 7 - and requires every field to
answer a non-null type node with a kind, which is the leg the earlier lane flagged as the port's weak
point (`rust/parity/meta-converge/LEDGER-ROWS.md:336`: `member_answer`'s catch-all answered null for
`__Field.type`).

**`__Field` is the honest remainder.** The row measured the reference at **7** fields; the port's table has
6 (`name`, `description`, `args`, `type`, `isDeprecated`, `deprecationReason`). No tracked artifact holds
the reference's seventh NAME - `rust/parity/core-intro-2/search-publication/ref-core-schema-full.json`
carries kind only, and the union captures carry none - and the reference cannot be asked while the daemon
is down. So the pin asserts the port's six with the message naming the gap instead of asserting the
reference's seven and being wrong, and instead of quietly dropping the type from the loop. That leg turns
red the moment the seventh name is registered, which is the marker to close CC-28 rather than a claim that
it is closed.

**Three flips, each biting its own leg** (line numbers quoted on the restored tree; a flip that deletes
lines reports the panic a few lines earlier in its own copy):

Measured in one run (`/tmp/mc-cc28-flips2.sh`, ended 13:17:23Z), taking each anchor from the restored tree:

| flip | authored value changed | message the pin failed on | flipped-tree anchor |
| --- | --- | --- | --- |
| g1 | META_TYPES probe removed from `resolve_introspected_type` (3 lines) | "__Schema resolves as the OBJECT the reference gives it" | `selection.rs:19586` |
| g2 | the `meta_fields` branch in `type_fields_answer` made unreachable | "__Schema must answer a field list" | `selection.rs:19598:36` |
| g3 | one authored name deleted from `__EnumValue`'s field list | "__EnumValue answers the field count the reference reports" | `selection.rs:19598:13` |
| base | none (snapshot restored, `same=yes`) | - | `1 passed; 0 failed` |

Every leg, including the count leg, lives inside the same `#[test]` fn, so all four rows report one test
and the flip can hide behind no other leg.

g1 and g2 separate the two halves of the row - resolving the name and answering its fields - and g3 shows
the count leg tracks the authored list rather than any list the code happens to produce. Each red reported
`0 passed; 1 failed; 2770 filtered out`, so no leg leans on a compile error.

**Suite state:** `metadata::` 517 passed / 1 failed, the failure being
`redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation` (`NotPresent` at `events.rs:825`) which
cannot pass while `infra-redis-1` is unreachable; `cargo fmt --all --check` and `cargo clippy -p
nudge-server --all-targets -- -D warnings` both clean.

## 2026-12-06 (bb) union member ORDER, a leg I wrote that could not fail, and the `__Field` premise the live reference corrected

Docker came back at 13:20:04Z (`PORT_5432=open PORT_6379=open PORT_3001=open`, containers
`twenty-ref infra-db-1 infra-redis-1 nudge_test_redis_84448`), so CC-31 and CC-28 finally got the live
two-sided walk their rows ask for. Instrument `/tmp/mc-cc3128-probe.py`, artifacts
`rust/parity/meta-converge-2/cc31-28-2026-12-06/{ref-probe.json,port-probe.json}`, both halves stamped in
one run. The reference token was lane-minted and probed before anything was written
(`PROBE_QUERYROOT|count=162`, `PROBE_UNION|kind=UNION|possible=29`).

### CC-31: the counts closed at `f2df4b8a`, the order did not

| union | reference | port (before this commit) | set equal | order equal |
| --- | --- | --- | --- | --- |
| `CommandMenuItemPayload` | 2 | 2 | yes | **no** |
| `PageLayoutWidgetPosition` | 3 | 3 | yes | **no** |
| `WidgetConfiguration` | 29 | 29 | yes | **no** |

The aggregate leg closed as the row demanded: `ref_len=730 ref_uniq=730`, `port_len=618 port_uniq=618`,
`dup_free_ref=True dup_free_port=True` - the port's list was 620 entries over 618 names before `f2df4b8a`
and is 618 over 618 now, so `__schema{types}` length equals the unique-name count on both planes. After the
re-order the same walk reads `equal_members_order_and_count=True` for all three
(both halves stamped `2026-12-06T13:33:01Z`, `WINDOW_DELTA_S=0`).

Same sets, different order, is the field-ORDER class showing up where the FO tier never looked:
`UNION_REGISTRY` was authored alphabetically and `union_member_types` serves registry order. The fix is the
decision the root tier already made - author the reference's declaration order, never sort at request time -
applied to all three member lists. 34 names moved and no field list was retyped: `/tmp/mc-union-reorder.py`
splits each member tuple as a depth-balanced block, re-emits the blocks in captured order, and asserts the
region's string-literal multiset is identical before and after. The diff is `78 insertions / 78 deletions`,
which is what an order-only edit looks like.

Two other orders had to stay put, and the reason is worth keeping:
`union_fragment_suggestion` (`selection.rs:12766`) calls `names.sort_unstable()` on the "Did you mean to use
an inline fragment on ..." candidates, which is why the reference's *message* reads
`Canvas, Grid, VerticalList` while its *possibleTypes* reads `Grid, VerticalList, Canvas`. The two orders are
independent, so removing the sort would break the message pin; `a_union_rejects_a_plain_subfield_with_the_reference_inline_fragment_suggestion`
(`selection.rs:18888`) is green unchanged and proves the reorder did not reach it. The set-style pin in
`query/entry/graphql.rs:7776` sorts both sides before comparing, so it is order-blind by construction.

### A leg I wrote that could not fail, and the flip that said so

The first loop asserted `assert_ne!(served, sorted(served))` directly after
`assert_eq!(served, *declared)`. Because `declared` is not alphabetical for any of the three unions, the
equality fixes `served` and the anti-sort leg can never fire. The proof is the flip itself: reinstate a
request-time sort inside `union_member_types` and the pin goes red on the **equality** message
(`left: ["ObjectMetadata…", "Path…"]`), not on the anti-sort one - so the leg was decorative and was
rewritten to decide something: `assert_ne!(*declared, sorted(declared))`, i.e. the expectation is a real
declaration order rather than an alphabetical list renamed.

| leg | product edit | result |
| --- | --- | --- |
| order-possible-types | swap the first two `PageLayoutWidgetPosition` member blocks | `rc=101`, `0 passed; 1 failed; 2770 filtered out`, equality leg |
| order-registry-names | swap the two `CommandMenuItemPayload` blocks | `rc=101`, 1 test, registry pin `selection.rs:19370:9` |
| order-possible-types-2 | same swap, read by the answer-side pin | `rc=101`, 1 test, `selection.rs:19532:13` |
| anti-sort (D) | `names.sort_unstable()` added inside `union_member_types` | `rc=101`, 1 test, panicking on the equality message at `:19536` **as counted on the flipped tree** - the insertion is above the tests module, so the same assert is `:19532:13` on the committed tree. It is the equality leg, not the anti-sort one, which is what makes the class covered |
| expectation-alphabetized (E) | registry block AND expectation alphabetized together, so `served == declared` holds | `rc=101`, 1 test, `left != right` on the expectation leg only (`:19538` restored-tree) |
| base | snapshot restored (`same=yes`) on both suites | `2 passed; 0 failed; 2769 filtered out` |

Suite 2 initially read `rc=101` on all three legs with **no `test result:` line** - that was a compile error
of mine (`E0277: can't compare &[&str] with [&str]` from comparing `&&[&str]` to `&[&str]`), not three flips
biting, so the suite was rebuilt with a `PRECOMPILE|rc=0` gate and a `ran=<n>` marker on every leg. Both
suites are `cc31-28-2026-12-06/flip-logs/suite-1-order-flips.sh` and
`suite-2-anti-sort-and-expectation.sh` (copied in beside the logs; they had been `/tmp/mc-cc31o-flips{,2}.sh`).

**Correction to the message of `66689d8c`, which is already pushed and will not be amended**: it describes the
suite as "removed union, removed member, added member, swapped order, alphabetized registry, alphabetized both".
That list is wrong - it is a recollection of the CC-23-era membership flips, not this suite. What actually ran is
the table above: three order swaps read by two pins, the in-function sort (D), and the registry-plus-expectation
alphabetization (E). The count legs (union/member removal) belong to the earlier pin and are cited in §(y)/§(aa);
they were not re-run for this commit, so this commit's evidence is the five order legs plus two green bases.

### CC-28 closes six-for-six, and the `__Field` "7" was wrong

`ref_kind=OBJECT` and `port_kind=OBJECT` for all six spec meta types with the field lists equal in name AND
order: `__Schema` 6==6, `__Type` 11==11, `__Field` 6==6, `__InputValue` 6==6, `__EnumValue` 4==4,
`__Directive` 7==7, `CC28_FIELD_GAP|only_ref=[]`.

That corrects two things I wrote. CC-28's row (`coverage-census-2026-12-05/ledger-rows.md:454`) says the
reference gives `__Field` **7** fields, and my own §(aa) carried it forward as "the seventh name is
un-capturable on a read-only reference". The live reference answers **six** -
`name, description, args, type, isDeprecated, deprecationReason` - under three query shapes
(`fields{name}`, `fields(includeDeprecated:true){name isDeprecated}`, and one that also walks `args{name}`),
all three returning the same six. So there is no residual `__Field` gap and no CEILING to file; §(aa)'s
caveat is withdrawn here, and the published block stays the coordinator's to splice.

### CC-3 and CC-27, measured in the same window

`mcpServers` (census CC-3, "reference answers FORBIDDEN, port answers `[]`") is now parity, measured on four
documents with both planes walked in one process at 13:33:03Z: `FORBIDDEN` + `data: null` on both for the
list and the nested selection, `FORBIDDEN` + `data: {mcpServer: null}` on both for the singular root, and the
control document answering `GRAPHQL_VALIDATION_FAILED` with the `data` key absent on both - which is also the
proof the token was alive. Seven fields compared per document (`code`, `message`, `hasSubCodeKey`,
`userFriendlyMessage`, `errorCount`, `hasDataKey`, `dataValue`), `mismatch=none` on all four. The flag state
is a measured row too: `core."featureFlag"` in `nudge_ui_parity` has 0 rows matching `%MCP%`, which is the
fallthrough `service.rs:2456` is written against. Artifact:
`rust/parity/meta-converge-2/cc3-mcp-gate-2026-12-06/`.

CC-27's residue got a number instead of a narrative (`cc27-residue-2026-12-06/port-null-type-inventory.json`,
same `FIELD_Q` selector and the same null rule as the census instrument): over the 200 bucket types the port
still answers **873** field types with no name anywhere in the `ofType` chain - 156 types fully unresolved
(782 edges), 43 partial (91 edges), 8 of the 49 `Mutation` returns (`deleteOneRole`, `deleteView`,
`deleteViewFilterGroup`, `deleteViewSort`, `destroyView`, `destroyViewFilterGroup`, `destroyViewSort`,
`updateWorkspaceMemberSettings`). `spec_meta_per_type_absent` is 0 of 6, closed by CC-28. The mechanism works
where it was authored - `Webhook` 9 of 10 fields typed, `PermissionFlag` 10 of 10, `ObjectRecordEvent` 6 of 6
- and where it was not, `McpServer` answers 13 fields with 0 typed and `AgentChatChannel` 9 with 0. So this is
an authored-table job of a known size, not an open design question.

One self-correction from the same window, so nobody re-files it: I read "live reference 299 mutations /
162 queries vs the authored 309 / 163" as a new root divergence. It was my own selector - I asked
`fields{name}`, the capture asks `fields(includeDeprecated:true){name}`, and the reference's own capture
stamps `Mutation {withDeprecated: 309, withoutDeprecated: 299}` / `Query {withDeprecated: 163,
withoutDeprecated: 162}`. Three host labels on the live reference agree. The authored root tables are right.
