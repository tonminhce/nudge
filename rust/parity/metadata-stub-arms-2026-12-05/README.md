# Arming the auth carriers in the authenticated metadata dispatcher

Lane `feature/meta-converge-2`, 2026-12-05. Owner of `metadata/api/**`.

## What is actually missing

The 19 roots listed in `rust/parity/batch-aw/auth-me-309/carrier-map-v2.txt` are all **declared**
(`STUB_ROOTS` in `metadata/api/service.rs`, first row `agentChatChannelRoles`, last `onEventSubscription`)
and all **arg-specified** (`ARG_SPECS` in `metadata/api/selection.rs`, which agrees with the
reference's own argument names, types and requiredness for all 19). What is missing is an arm in
`dispatch(ctx)` (`metadata/api/handlers.rs`), so every one of them reaches the fallthrough

```rust
name if super::service::stub_root(name).is_some() => stub_root(ctx).await,
```

and answers the stub value instead of doing the work.

Two arm censuses were measured on this tip, because the numbers quoted in the lane briefs come from
parsers that stop early on this file:

| what | count | how |
| --- | --- | --- |
| STUB_ROOTS entries | 341 | `StubRoot {` tokens inside the `pub const STUB_ROOTS: &[StubRoot] = &[` block, `service.rs:13174`; 341 unique names, 0 const-named, 114 Query + 222 Mutation + 5 other |
| `name: "..."` literals in the whole file | 367 | the 26 outside the block are test fixtures (`transpile_create_object`, `normalize_create_action_entities`) |
| dispatch arms at indent 8 | 126 (66 guarded) covering 135 distinct name literals | line scan from `match operation_name {` to the closing `};` |

The same 341 / identical name set is on `origin/main` and on the auth lane's tip `12f724b7`, so a
count of 357 comes from a boundary the parser chose, not from a tree difference.

Arming keeps the row: `roots_of_kind()` unions `ROOT_KINDS` with `STUB_ROOTS` names
(`metadata/api/operation_kind.rs`), so deleting a declaration would file new op-missing and
type-missing rows while changing no answer.

## Protocol per root

1. `capture-reference-shapes.py` → `legs-reference-shapes.txt`: the reference's args, return type and
   return-type field shape, from live `__schema` introspection (the port's `return_type` in
   `STUB_ROOTS` agrees with it for all 19).
2. `capture-reference-answers.py` → `legs-reference-answers.txt`: the reference's actual answer to the
   documented call, bearer in both `Authorization` and the `token` cookie, body limited to
   `query`/`variables`. Every mutation argument is invalid by construction and the row census is
   captured before and after (`2435` unchanged in all three runs).
3. One arm in `dispatch(ctx)`, guarded `if !ctx.is_query` for mutations, delegating to the
   `crate::auth::*` code the REST route already uses, so the metadata answer and the REST answer
   cannot drift.
4. One db pin per root: the port-side answer for the reference's own call, plus an independent
   counter (a row census, or the reference's exact error identity for the refusal leg). The stub
   cannot produce either, so the pin is non-vacuous by construction.
5. Flip = delete the arm, leaving the declaration. The root must return to answering the stub value.

## Queue, ordered by the auth lane's `ci_legs`

| ci_legs | root | reference answer to the probe | arm delegates to |
| --- | --- | --- | --- |
| 1 | `deleteTwoFactorAuthenticationMethod` | `BAD_USER_INPUT`/`INVALID_INPUT` "Two-factor authentication method not found" | `auth::two_factor::delete_method` |
| 1 | `revokeApiKey` | `{"data":{"revokeApiKey":null}}` for an id with no row | `auth::api_keys::revoke_api_key` |
| 1 | `generateApiKeyToken` | `INTERNAL_SERVER_ERROR` "API Key with id \<uuid\> not found", friendly "API key not found." | `auth::api_keys::generate_api_key_token` |
| 1 | `generateTwoFactorAuthenticationRecoveryCode` | `BAD_USER_INPUT`/`STEP_UP_AUTHENTICATION_REQUIRED` | `auth::two_factor::generate_recovery_code_for_target` |
| 1 | `initiateOTPProvisioningForAuthenticatedUser` | real data: `{uri: "otpauth://totp/…"}` | `auth::two_factor::initiate_provisioning` |
| 2 | `initiateOTPProvisioning` | `UNAUTHENTICATED` "Token invalid." | login-token verify + `initiate_provisioning` |
| 2 | `verifyTwoFactorAuthenticationMethodForAuthenticatedUser` | `BAD_USER_INPUT`/`INVALID_OTP` "Invalid OTP" | `auth::two_factor::validate_strategy` |
| 2 | `deleteWorkspaceInvitation` | `{"data":{"deleteWorkspaceInvitation":"error"}}` | `auth::account_tokens::delete_workspace_invitation` |
| 2 | `activateWorkspace` | real data: the `Workspace` node with `activationStatus: ACTIVE` | `auth::workspace_lifecycle::activate_workspace` |
| 3 | `twoFactorAuthenticationBackupCodeStatus` | real data: `{remainingBackupCodeCount: 0}` | `auth::two_factor::remaining_backup_code_count` |
| 3 | `stopImpersonation` | `FORBIDDEN`/`FORBIDDEN_EXCEPTION` "Not currently impersonating" | needs a cookie-free core fn (the REST handler takes `HeaderMap`) |
| 3 | `getAuthTokensFromSSOExchangeToken` | `BAD_USER_INPUT`/`INVALID_INPUT` "Invalid SSO exchange token" | `sso::flow::consume_sso_exchange_token` + `auth::tokens::*` |
| 4 | `getAuthTokensFromOTP` | `UNAUTHENTICATED` "Token invalid." | `auth::two_factor::get_auth_tokens_from_otp` |
| 4 | `getAuthTokensFromTwoFactorAuthenticationRecoveryCode` | `UNAUTHENTICATED` "Token invalid." | `auth::two_factor::redeem_recovery_code` |
| 4 | `generateTwoFactorAuthenticationBackupCodes` | `UNAUTHENTICATED` for an anonymous call; its only argument `otp` is optional, so a bearer call is a real enrollment write | `auth::two_factor::generate_backup_codes_for_target` |
| 6 | `createApiKey` | `NOT_FOUND`/`ENTITY_NOT_FOUND` "Could not find flat entity in maps" | `auth::api_keys::create_api_key` |
| 6 | `signUpInWorkspace` | `FORBIDDEN`/`SIGNUP_DISABLED` "New workspace setup is disabled" (that instance's config) | no port function signs into an existing workspace; the body has to be written |
| 8 | `impersonate` | `UNAUTHENTICATED`/`USER_WORKSPACE_NOT_FOUND` | `auth::workspace_lifecycle::impersonate` |
| 12 | `sendInvitations` | real data: `{success: true, errors: []}` | `auth::account_tokens::send_invitations` |

The argument names, types, requiredness and plane in this table are the reference's own, read from
live introspection in `legs-carrier-required-args.txt`; 18 of the 19 are mutation roots and
`twoFactorAuthenticationBackupCodeStatus` is a **query** root, so its arm belongs on the other side of
the `ctx.is_query` guard from the rest of the queue.


`signUpInWorkspace` and `stopImpersonation` are the two that cannot be a pure delegation: the first
has no equivalent product code, the second consumes `HeaderMap` and returns an axum `Response`. They
get their arms last and their shape from the reference, not from the REST route.

## Status of root 1, `deleteTwoFactorAuthenticationMethod`

Arm and pin landed in `6b9c4738`. Measured on that tree: `FMT_RC=0`, `CLIPPY_RC=0` with
`CLIPPY_ERRORS=0`, and `DB_RC=0` / `test result: ok. 1 passed; 0 failed` with
`DB=nudge_ui_parity DB_STATE=reachable` (`logs-arm-legs-root1.log`).

**The flip is verified as of this run** (`logs-arm-flip-root1.log`, driver rc 0):

```
APPLIED=arm_removed chars=146
DB_UP_RC=0 DB=nudge_ui_parity DB_STATE=reachable
FLIP_RC=101 COMPILE_ERRORS=0 LEG_HIT_LINES=1
FLIP_RESULT=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2689 filtered out
RESTORE_MATCH=1
RESTORE_RC=0
RESTORE_RESULT=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2689 filtered out
```

Both legs printed a `test result:` line, so this is a code verdict and not the environment event the
first attempt was: that run read `FLIP_RC=143` with `(signal: 15, SIGTERM)` while compiling and no
`test result:` line in either `.flip` or `.restore` (kept as `/tmp/mc-arm-flip-previous.log`).

Provenance, so the two copies are not confused: this completed log was renamed to
`logs-arm-flip-root1.log` to match the numbered roots 2–8. On the path, `54e20bfb` recorded the
18:18Z kill (0 `test result:` lines, SIGTERM); the clean 19:29–19:30Z re-run — commit `0b61544f`,
already an ancestor of the branch tip — rewrote the same file to the `FLIP_RC=101` / `RESTORE_RC=0`
evidence above (blob `bfb02e31`). A reader holding the SIGTERM copy is on a rev before `0b61544f`.

What the pin asserts independently of the flip: a method row owned by the bearer answers
`{success: true}` **and** `count(*)` over `core."twoFactorAuthenticationMethod"` for that id drops
to 0 afterwards, and an id no row owns answers the reference's verbatim refusal triple
(`BAD_USER_INPUT` / `subCode INVALID_INPUT` / "Two-factor authentication method not found" with the
bare-string descriptor "Invalid input provided."). The `stub_root` fallthrough can produce neither
the row removal nor that message, since it never reads the table.

## Public/auth name split: 4 of 4 legs bite

`flip-readd-name.sh` mutates only the `PUBLIC_AUTH_ROOT_FIELDS` literal in `handlers.rs:1404`
through `readd_name_mutate.py`, never the assertion, and drives
`the_six_unarmed_public_auth_roots_split_as_the_reference_guards_them` in both directions — the two
roots the reference guards get added back, the four the reference leaves public get dropped. Measured
in `logs-readd-name-flip.log`:

| marker | value |
| --- | --- |
| `BASE_RC` | 0, `test result: ok. 1 passed; 0 failed; … 2689 filtered out` |
| mutants | 4 |
| legs with `RC=101 COMPILE_ERRORS=0 WANT_HITS=1` | 4 |
| `RESTORE_MATCH=1` | 4, each followed by `RESTORE_*_RC=0` and `test result: ok. 1 passed; 0 failed` |
| `WORKTREE_CLEAN` | 1 (`git diff --name-only` over `handlers.rs` empty after the last restore) |

Both directions panic from a different line of the pin: an added-back name fails the
`answers an unauthenticated caller with {"code":"UNAUTHENTICATED"…}` witness at `handlers.rs:5701`,
a dropped name fails the `reaches its resolver on the reference without any credential` witness at
`:5714`. A pin that only checked list membership in one direction would stay green under both
mutants, which is why the assertion is set-equality and not containment.

The first pass of this driver stranded a product mutation: it restored from the snapshot and *then*
called the instrument's `undo`, which deleted `"signUpInWorkspace",` a second time, so the restore
leg measured a mutated file. The `undo` call is gone and a `RESTORE_MATCH=0` now exits 4 instead of
continuing. That pass is kept verbatim as `logs-flip-chain-2026-12-04-c-run1-aborted.log`
(`C_READD_DRIVER_RC=143`, `RESTORE_MATCH=0 drop-sign-up-in-workspace-from-public`) — read the table
above, not that file, for the verdict; its `A_*` framing re-check and root-1 `B_*` sections are
already superseded by the tracked logs beside it.

## Root 2, `revokeApiKey`

Arm in `dispatch`, fn `revoke_api_key_root`, pin
`the_auth_root_revoke_api_key_revokes_the_row_it_names`. The order of the three refusals is measured
(`legs-reference-arg-errors.txt`), not assumed:

| measured leg | reference frame | what it fixes |
| --- | --- | --- |
| `input.id` omitted, bearer **and** anonymous | 400, errors-only, `GRAPHQL_VALIDATION_FAILED` `Field "RevokeApiKeyInput.id" of required type "UUID!" was not provided.` | the shape check runs before any credential test |
| `id: "not-a-uuid"`, bearer | 200, `data.revokeApiKey: null`, `INTERNAL_SERVER_ERROR` `invalid input syntax for type uuid: "not-a-uuid"`, userFriendly `An error occurred.` | the cast error is the database's own text, carried beside a null data slot |
| `id: "not-a-uuid"`, anonymous | 200, `data.revokeApiKey: null`, `UNAUTHENTICATED` `Missing authentication token` | the credential check precedes the cast |
| an id owning no row, bearer | 200, `{"data":{"revokeApiKey":null}}`, no error frame at all | the arm maps the auth layer's `API_KEY_NOT_FOUND` to the null node instead of an envelope |

`revokeApiKey` returns the nullable `ApiKey` (`selection.rs:4453`), and the unarmed stub already answers
`null`, so the null legs corroborate but cannot decide the arm. The counter that does is the row
census: the seed inserts `revokedAt IS NULL`, the pin asserts the returned node carries a real
`revokedAt` string, and `SELECT "revokedAt" IS NOT NULL` for that id only flips through the auth
layer's `UPDATE` — which the `stub_root` fallthrough never issues. A second seeded key proves the
refused anonymous call writes nothing.

One divergence recorded rather than asserted around: the reference's anonymous frame also carries
`subCode: UNAUTHENTICATED` and `userFriendlyMessage: "You must be authenticated to perform this
action."`, which `GraphQlError::unauthenticated` does not emit. That belongs to the metadata
error-extension family in `errors.rs`, the same writer the ledger's contentType rows point at, so the
pin asserts the `(code, message)` pair this root actually answers.

Legs (`logs-arm-legs-root2.log`): `FMT_RC=0`, `CLIPPY_RC=0` with `CLIPPY_ERRORS=0`, `DB_RC=0` and
`test result: ok. 1 passed; 0 failed; … 2690 filtered out` under `DB=nudge_ui_parity
DB_STATE=reachable`.

Flip (`logs-arm-flip-root2.log`, driver rc 0):

```
APPLIED=arm_removed chars=75
DB_UP_RC=0 DB=nudge_ui_parity DB_STATE=reachable
FLIP_RC=101 COMPILE_ERRORS=0 LEG_HIT_LINES=1
FLIP_RESULT=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2690 filtered out
RESTORE_MATCH=1 blob=97f27ecd0fd8e25b3d5ec99bfd649b57076b15ec
RESTORE_RC=0
RESTORE_RESULT=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2690 filtered out
```

The mutant panics on `the node is the row the carrier was handed, not a stub placeholder` with
`left: Null` — the unarmed root projects the stub's null, so the node legs and the row census both
depend on the arm existing. `RESTORE_MATCH` is now a blob-hash comparison against the pre-flip
`git hash-object` of the file rather than a `diff` of the snapshot against the copy the script itself
just wrote, which could only ever report 1.

## Root 3, `generateApiKeyToken`

Same guard order as root 2 for the credential (`legs-reference-arg-errors-root3.txt`): an anonymous
`apiKeyId: "not-a-uuid"` answers `UNAUTHENTICATED`, so the token check runs before any parsing. Two
things differ from `revokeApiKey`, and both are measured rather than carried over:

* this root validates the uuid itself — `BAD_USER_INPUT` `apiKeyId must be a UUID` with
  `userFriendlyMessage: "An error occurred."` — where `revokeApiKey` leaks
  `invalid input syntax for type uuid: …` as an `INTERNAL_SERVER_ERROR`;
* the key lookup precedes the `expiresAt` parse: `expiresAt: "tomorrow"` on a key the workspace does
  not own answers the not-found frame. The port's REST route (`auth/routes.rs:216`) parses the date
  before calling, so the arm cannot simply mirror the route; it carries an unparseable date as `None`
  through the minting validation and refuses it only once the key itself is good, which keeps the
  measured order and still leaks no token (the pin asserts the refusal carries no token string).

`API_KEY_NOT_FOUND` maps to `INTERNAL_SERVER_ERROR` with the lookup's own sentence and
`userFriendlyMessage: "API key not found."`, and the rendered frame carries a null `data` node rather than
a node slot because `ApiKeyToken!` is non-null (`selection.rs:4983`), unlike root 2's nullable `ApiKey`.
That claim has to be asserted on `payload.to_json()` and not on `payload.data`: `ResponsePayload::to_json`
(`handlers.rs:102-105`) inserts `data` as `self.data.unwrap_or(Value::Null)`, so the transport renders
`None` and `Some(Null)` as the same bytes. The first version of the pin compared `payload.data` and went red
on a tree that already matched the reference frame — an assertion about the port's internal representation
dressed up as a parity leg.

The independent counter here is not a row census: `generateApiKeyToken` writes nothing. The pin takes
the returned string and verifies it with the server's own key ring through
`jwt.verify_typed(token, TokenType::ApiKey)`, then pins `jti` to the api key id the caller named and
`workspaceId` to the workspace the credential resolved to. A stub placeholder is not a signature the
service accepts, and the revoked-key leg asserts the refusal carries no token in the data slot.

## Root 4, `initiateOTPProvisioningForAuthenticatedUser`

This root takes no argument (`legs-carrier-required-args.txt`, `required=0`), so the argument-error family
roots 2 and 3 were designed from does not exist here: any bearer call that survives validation IS the
enrollment write. `legs-reference-arg-errors-root4.txt` therefore captures only the four shapes that
cannot reach a resolver — the anonymous credential frame, an unknown argument, a missing subselection, and
an unknown subfield — with the five-table core census on either side (2439 before, 2439 after). The happy
path is already in `legs-reference-answers.txt`: the reference answers
`data.initiateOTPProvisioningForAuthenticatedUser.uri` = an `otpauth://totp/…` string carrying
`secret`, `period`, `digits`, `algorithm`, `issuer`, plus `__typename`, and the `unknown-subfield` leg
proves the node has no `secret` field, so the metadata plane must not leak the secret either.

Two things about the arm are worth recording because they were not obvious from the reference:

* the anonymous refusal is the same `UNAUTHENTICATED`/`Missing authentication token` pair as roots 2 and 3,
  but a token that carries no user is the REST route's `"Token invalid."` sentence
  (`auth/two_factor.rs:1588`) — two different refusals, and only the first is measurable here, because a
  valid-but-userless token means minting a credential into the reference;
* the REST route wraps the write in `assert_enrollment_not_reserved_for_recovery` on both sides
  (`auth/two_factor.rs:1653`, `:1667`). That predicate is module-private, and `auth/**` is another lane's
  files, so the arm cannot call it. Arming this root without it would be a bypass: the reservation exists
  to stop a password-holder from replacing the authenticator issued with a redeemed recovery code, and
  `initiate_provisioning` upserts the PENDING method, so a metadata call would overwrite it. The arm
  therefore carries the predicate itself (one `EXISTS` on a VERIFIED method, one on the soft-deleted
  `TWO_FACTOR_AUTHENTICATION_RECOVERY_CODE` app token created after the membership) and the pin plants that
  state and asserts both the refusal and that the pending secret is unchanged. This is a duplicate of an
  authorization rule, not a re-implementation of it, and it should collapse into one public helper once the
  auth lane exposes one — tracked as an open cross-owner item, not a closed question.
* the first leg run was red on `__typename`, and that red is a product gap rather than a bad expectation.
  `project` (`service.rs:2298`) answers a requested `__typename` from the node's own `__typename` slot, so a
  root that returns only `json!({"uri": …})` projects `null` where the reference names the type
  (`legs-reference-answers.txt:24`: `"__typename":"InitiateTwoFactorAuthenticationProvisioning"`).
  The other armed roots already carry the slot in their node (`handlers.rs:2605`, `:2836`, `:2853`), so the
  arm now returns it too. The type name is the port's own declared return type
  (`selection.rs:5019`/`:5023`, `InitiateTwoFactorAuthenticationProvisioning!`), not a string copied from the
  reference frame.

`logs-arm-legs-root4.log*` and `logs-arm-flip-root4.log*`:

| marker | value |
| --- | --- |
| legs | `FMT_RC=0 CLIPPY_RC=0 CLIPPY_ERRORS=0`, `DB_STATE=reachable`, `REDIS_URL_RESOLVED=redis://127.0.0.1:6379` |
| `DB_RC` / `DB_RESULT` | 0 / `test result: ok. 1 passed; 0 failed; … 2692 filtered out` |
| `APPLIED` | `arm_removed chars=163` |
| `FLIP_RC` / `COMPILE_ERRORS` / `LEG_HIT_LINES` | 101 / 0 / 1 |
| flip panic | `handlers.rs:8471` — "an anonymous carrier call is refused, not stubbed" |
| `RESTORE_MATCH` / `RESTORE_RC` | 1 (`blob=cc6457fd7389b45805ef452209ed57e8e82b1969`) / 0 |

The flip bites at the very first leg: with the arm removed the name falls through to
`stub_root(ctx)`, so an anonymous call answers a node instead of the credential refusal. That is the
non-vacuity proof for this root — the pin cannot pass on a stub.

## Roots 5 to 7, and why the queue order moved

`census-arms.py` reads arms out of `HEAD`, so the count is the committed state: **ARMED 7/19** at
`64974b97` (6 at `bfd2a090`, 4 at `8a838861`, 5 at `9dd8afbc`). Three more carriers were measured before
writing code, and one of them is not armed yet:

* **root 5 `activateWorkspace`** — `legs-reference-arg-errors-root5.txt`. The reference requires
  `data: ActivateWorkspaceInput!`, refuses an unknown input field, and refuses an anonymous caller with the
  same `UNAUTHENTICATED`/`Missing authentication token` pair as roots 2 to 4. Its happy frame is in
  `legs-reference-answers.txt`, and a read-only follow-up (`currentWorkspace { displayName activationStatus }`
  → `"My Workspace"`, `ACTIVE`) proves the earlier capture neither renamed the parity workspace nor changed
  its status: the reference answered the already-active branch. Arming it is deferred rather than skipped:
  the only port implementation is `auth/workspace_lifecycle.rs:1015` (`pub(crate)`), whose active branch
  still calls `seed_standard_objects` and `ensure_workspace_member`, so a pin that asserts a node has to
  drive a whole workspace creation through the test database. That is a bigger fixture than a carrier arm
  deserves and it belongs to the auth lane's state machine, so the evidence is captured and the arming is
  queued behind the cheap carriers.
* **root 6 `twoFactorAuthenticationBackupCodeStatus`** — the one query carrier in the list
  (`legs-reference-arg-errors-root6.txt`): the reference answers
  `{remainingBackupCodeCount, __typename}` on the query plane and refuses the mutation plane. Its count is
  the predicate in `auth/two_factor.rs:939` — undeleted, unredeemed tokens issued against the user's
  currently VERIFIED method — so the arm delegates to that public helper instead of re-writing the SQL, and
  the pin moves the count 0 → 3 → 2 → 1 by revoking, deleting and re-scoping rows. Because the carrier is a
  query, the arm is guarded `if ctx.is_query`; `flip-arm.sh` now tries both guard directions, so a query
  root cannot escape the flip on the guard word.

  Root 6's markers (`logs-arm-legs-root6.log*`, `logs-arm-flip-root6.log*`), run on the lane target with
  `-j 2`; arm at `handlers.rs:276`, helper at `:1818`, pin at `:8699`:

  | marker | value |
  | --- | --- |
  | legs | `FMT_RC=0 CLIPPY_RC=0 CLIPPY_ERRORS=0`, `DB_STATE=reachable`, `REDIS_URL_RESOLVED=redis://127.0.0.1:6379` |
  | `DB_RC` / `DB_RESULT` / `DB_FAILED` | 0 / `test result: ok. 1 passed; 0 failed; … 2693 filtered out` / 0 |
  | `APPLIED` | `arm_removed chars=154` (the query-guard shape) |
  | `FLIP_RC` / `COMPILE_ERRORS` / `LEG_HIT_LINES` | 101 / 0 / 1 |
  | flip panic | `handlers.rs:8812` — "an anonymous status call is refused, not stubbed" |
  | `RESTORE_MATCH` / `RESTORE_RC` | 1 (`blob=f82a6cecb35b34bad650ac087df89c7c94bfbc4e`) / 0 |

  Two notes on what that flip does and does not prove. Removing the arm sends the name to `stub_root`, which
  answers `{"__typename": "TwoFactorAuthenticationBackupCodeStatus"}` for a non-null object return, so the
  credential leg is what the driver catches first. The count legs are non-vacuous for a different reason:
  `stub_root_value` (`service.rs:14886`) has no branch that can produce 3, 2 or 1, and the root's own scope
  comes from a join on the VERIFIED method that a placeholder cannot reproduce.

  `dispatch_auth_root` also stopped hardcoding `is_query: false` and now derives the flag from the parsed
  operation kind, which is what lets a query carrier go through the same helper. Every existing call site
  passes a `mutation { … }` document, so their behaviour is unchanged.
* **root 7 `deleteWorkspaceInvitation`** — `legs-reference-arg-errors-root7.txt`. The root returns a scalar,
  so there is no node to shape: what the arming must match is the pair of answer values (`"success"`,
  `"error"`), the database sentence for a non-uuid id (INTERNAL_SERVER_ERROR with
  `userFriendlyMessage: "An error occurred."`), and the credential pair. `auth/account_tokens.rs:1581`
  already answers exactly `success`/`error` and scopes the delete by `workspaceId`, so the arm calls it
  directly.

  Two decisions the capture does not settle, recorded rather than hidden:

  * The check order is required-argument → credential → uuid parse. The reference proves the first two are
    in that order (`LEG no-arg` answers the validator sentence as both bearer and anonymous) but only probes
    a malformed id while authenticated, so credential-before-cast is the unmeasured branch. It is the one
    that cannot leak a column type to a caller with no token; the port's own HTTP validator reaches
    `GRAPHQL_VALIDATION_FAILED` before either check anyway (`selection.rs:6476` declares `appTokenId: String!`
    required and `:12643` renders the same sentence), so the resolver-level checks are the direct-dispatch
    fallback.
  * The pin's cross-workspace leg cannot be a bare random `workspaceId`. My first reading of
    `20260101000100_core_baseline.sql` stopped at the `CREATE TABLE core."appToken"` block (:646), which
    declares no keys, and concluded a synthetic workspace id was legal. The pin went red on
    `code 23503 … FK_d6ae19a7aa2bbd4919053257772 … Key (workspaceId)=(…) is not present in table
    "workspace"` (kept as `logs-arm-legs-root7-red-fk.log*`): the keys are added in the `ALTER TABLE ONLY`
    section, at `:4530` for `userId` and `:4860` for `workspaceId`, both `ON DELETE CASCADE`. The leg now
    seeds a real foreign workspace beside its custom application (`workspaceCustomApplicationId` is NOT
    NULL, and the check constraint `onboarded_workspace_requires_default_role` refuses an onboarded status
    without a `defaultRoleId`, so the fixture stays `PENDING_CREATION`), which is also what makes the
    surviving-row assert meaningful: the token really exists in another workspace rather than nowhere.
  * The `error` answer for a row that does not exist is the leg that separates the arm from the stub:
    `stub_root_value` (`service.rs:14886`) fills `String!` with `""`, so an un-armed carrier cannot produce
    either word.

  Root 7's markers (`logs-arm-legs-root7.log*`, `logs-arm-flip-root7.log*`), on the lane target with
  `-j 2`; arm at `handlers.rs:279`, helper at `:1852`, pin at `:8968`:

  | marker | value |
  | --- | --- |
  | legs | `FMT_RC=0 CLIPPY_RC=0 CLIPPY_ERRORS=0`, `DB_STATE=reachable`, `REDIS_URL_RESOLVED=redis://127.0.0.1:6379` |
  | `DB_RC` / `DB_RESULT` / `DB_FAILED` | 0 / `test result: ok. 1 passed; 0 failed; … 2694 filtered out` / 0 |
  | `APPLIED` | `arm_removed chars=101` (the one-line `if !ctx.is_query => …,` shape after `cargo fmt`) |
  | `FLIP_RC` / `COMPILE_ERRORS` / `LEG_HIT_LINES` | 101 / 0 / 1 |
  | flip panic | `handlers.rs:9098` — "an anonymous delete is refused, not stubbed" |
  | `RESTORE_MATCH` / `RESTORE_RC` | 1 (`blob=6441aac93c91c80e0b953f52e3342c50ebdd3de2`) / 0 |

  The two red legs before this green one were both fixture premises, not product behaviour: the FK above,
  then `23514 … onboarded_workspace_requires_default_role` when the fixture workspace was created `ACTIVE`.
  Nothing was weakened to get past either; the assertions are the ones the capture dictated.

## Root 8, `createApiKey`: what the capture moved in my own file

`legs-reference-arg-errors-root8.txt` is twelve inert legs, and the census says `2443` on both sides, so
nothing was written to the reference. Three things came out of it that are not the arm.

* **`CreateApiKeyInput` was declared in the wrong order, in `metadata/api/selection.rs`.** The reference's
  `__type(name: "CreateApiKeyInput").inputFields` is `name, expiresAt, revokedAt, roleId`; the port declared
  `expiresAt, name, revokedAt, roleId`. That order is not cosmetic: `selection.rs:12540` walks the declared
  fields and reports the first missing required one, so a caller sending `input: {}` gets
  `Field "CreateApiKeyInput.expiresAt"…` from the port where the reference answers
  `Field "CreateApiKeyInput.name"…`. The table feeds the validator, `__type.inputFields`, and the SDL, and
  nothing in the tree pins that order — the only test naming the type looks fields up by name
  (`selection.rs:18125` through `member_entry`), and `grep -rln "input CreateApiKeyInput"` finds no SDL
  golden. Re-sorting it is a one-line-parcel change in my own file, and the pin now asserts the `name`
  sentence so a re-sort back is a red leg rather than a silent regression. A wider `metadata::api::` run
  follows the single pin precisely because this table is shared.
* **The role frame is now reproduced; the ordering gap is what remains.** For a blank name plus an unknown
  role the reference answers `NOT_FOUND`/`ENTITY_NOT_FOUND` ("Could not find flat entity in maps") because it
  resolves the role before the name rule, and for a malformed date it answers the Postgres cast sentence as
  `INTERNAL_SERVER_ERROR` because it coerces `"tomorrow"` into a NaN timestamp and lets SQL refuse it. The
  port's `auth/api_keys.rs:193` checks the name first and parses the date before the lookup. My first version
  of this arm asserted the auth helper's own `BAD_USER_INPUT`/"Role not found in this workspace" as if that
  were the parity target; the capture says the reference gives one frame for both a word in the uuid slot and
  a uuid owning no row, so the arm now re-frames the helper's refusal into `NOT_FOUND`/`ENTITY_NOT_FOUND`
  through `role_lookup_error()` and the pin asserts the reference's pair. What the arm still cannot match is
  *which rule fires first* — reaching the reference's order would mean duplicating `core.role` lookup SQL in
  the metadata plane, the thing root 6's note warns about — so the blank-name leg asserts the port's frame and
  names the ordering divergence in its message.
* **The success frame is not captured on the reference, deliberately.** `createApiKey` writes an `apiKey`
  row and a `roleTarget` row, and the standing constraint for this lane keeps the reference read-only, so
  the return shape comes from introspection instead: `ApiKey` declares `id, name, expiresAt, revokedAt,
  createdAt, updatedAt, role`, while `CreatedApiKey` (`auth/api_keys.rs:187`) carries only `id`, `name`,
  `expires_at`. The armed node therefore answers those three plus `__typename`, and the other four fields
  are a located gap in the auth plane's helper rather than something this arm can invent. The pin covers it
  from the port's own side: it reads the inserted row back and asserts the `roleTarget` binding exists, so
  the arm is proven to have resolved the carrier and written, not just shaped a reply.

Markers (`logs-arm-legs-root8.log*`, `logs-arm-flip-root8.log*`), lane target with `-j 2`; arm at
`handlers.rs:280`, helper at `:1892`, pin at `:9328`:

| marker | value |
| --- | --- |
| legs | `FMT_RC=0 CLIPPY_RC=0 CLIPPY_ERRORS=0`, `DB_STATE=reachable` |
| `DB_RC` / `DB_RESULT` / `DB_FAILED` | 0 / `test result: ok. 1 passed; 0 failed; … 2695 filtered out` / 0 |
| `APPLIED` | `arm_removed chars=75` |
| `FLIP_RC` / `COMPILE_ERRORS` / `LEG_HIT_LINES` | 101 / 0 / 1 |
| flip panic | `handlers.rs:9413` — "the absent CreateApiKeyInput is refused" |
| `RESTORE_MATCH` / `RESTORE_RC` | 1 (`blob=fe634f3dc2492ffcd47c64a8da4885f2956cf3ab`) / 0 |

That first flip predates the role-frame correction above. Once `create_api_key_root` re-framed the helper's
`INVALID_INPUT` into `role_lookup_error()` and the pin switched from asserting the port's
`BAD_USER_INPUT`/"Role not found in this workspace" to the reference's `NOT_FOUND`/`ENTITY_NOT_FOUND`/"Could
not find flat entity in maps", the arm and pin were re-measured (`logs-arm-flip-root8b.log*`, same lane
target): `APPLIED=arm_removed chars=75`, `FLIP_RC=101 COMPILE_ERRORS=0 LEG_HIT_LINES=1`, panic
`handlers.rs:9503` — "the absent CreateApiKeyInput is refused", `RESTORE_MATCH=1`
(`blob=f333eedd6f9e84e8975f6f37034ed19e7c190d92`, the same blob root 9 restores to) `RESTORE_RC=0`. The
createApiKey leg is green inside the root-9 wide run's 398 as well.

Three earlier red runs were mine and none of them were product behaviour: clippy caught a `format(` typo,
`.as_str()` on a field that is already a `&str`, and an unescaped `{}` inside an `assert_eq!` message; the
cleanup then bound a `String` where the column is `uuid`, which Postgres refused as `42883`. The pin is the
same assertions throughout — only the fixture code changed.

### The wider run, and the false premise I wrote three lines above

The `metadata::api::` collateral run did find one red, and it was **not** the reorder.
`service::db_tests::a_workspace_still_being_created_passes_the_gate_before_the_flag_is_read` panicked with
`42804 column "activationStatus" is of type "workspace_activationStatus_enum" but expression is of type
text`: the fixture used `SET "activationStatus" = $2`, and Postgres types an untyped parameter as `text`
where a literal in the same slot is inferred as the column's enum. The same file already writes the
`twoFactorAuthenticationMethod` status with `$2::core."…_enum"` (`handlers.rs:8598`, `:8836`), so the cast
was missing rather than unknown, and the fix is the cast. My first note in this section said the red
"predates this change and is not a consequence of the reorder, so it is reported rather than folded into a
root commit" — the second half was wrong: the line is in a file I own and it was reachable from the batch,
so the honest move was to fix it and re-measure, not to route it as a report.

`git log -S` on that statement gives `64faff06 Back up the metadata lane's in-flight slice at the pause —
UNVERIFIED`, and `64faff06` is **not an ancestor of `origin/main`**. That is why no published gate ever
printed it: the test exists only on this branch, under a commit whose own subject says it was not verified.

Markers (`logs-wide-metadata-api.log*`, `run-wide-metadata-api.sh`): `FMT_RC=0` after the fix, `CLIPPY_RC=0
CLIPPY_ERRORS=0`, `DB_STATE=reachable`, `REDIS_URL_RESOLVED=redis://127.0.0.1:6379`, `WIDE_RC=0`,
`RESULT_LINES=3`, `DB_RESULT=test result: ok. 397 passed; 0 failed; … 2299 filtered out`, `DB_FAILED=0`,
`OS61_REFUSALS=0`, `ENOSPC=0`. The 397 is 396 green plus the repaired test — the reorder of
`CreateApiKeyInput` moved no other leg, which is what the run was for.

## Root 9, `sendInvitations`: the plane answers a different role frame than the helper does

`legs-reference-arg-errors-root9.txt` is thirteen inert legs plus the raw frames. The census that matters here
is not the five-table one: an invitation writes `core."appToken"`, which the standing census does not count, so
this root carries its own per-table line (`appToken=2385 invited=10`) on both sides of every probe.

* **The empty-list batch is a real success frame the reference answers without writing.** `emails: []` is a
  valid list, the loop runs zero times, and the response is
  `{"__typename":"SendInvitations","success":true,"errors":[],"result":[]}` with the census unchanged. That is
  a better capture than root 8 had: the wrapper's `__typename` and the exact empty-node shape are measured
  rather than inferred, and the same document is what the flip removes.
* **`WorkspaceInvitation` came from the reference's own refusal, not from guessing.** My first probe selected
  `result { status }`, and the answer was `Cannot query field "status" on type "WorkspaceInvitation".` — the
  validator named the element type for me. Introspection then gave `id: UUID!`, `email: String!`,
  `roleId: UUID`, `expiresAt: DateTime!`, which is exactly what `auth/account_tokens.rs:259` already returns,
  minus `__typename`. The arm therefore injects the type name on the wrapper and on each element instead of
  changing the auth plane's mapper.
* **No declaration change was needed, unlike root 8.** `selection.rs:6839` already declares
  `emails:[String!]!` required and `roleId:UUID` optional, `:2377` declares the wrapper's three fields and
  `:2607` the element's four — all three agree with the reference's introspection, so the row was blocked on
  the answer, not the shape.
* **The role refusal is plane-specific, and my first draft of the pin got it wrong.** The reference answers
  `NOT_FOUND`/`ROLE_NOT_FOUND` "Role not found" (friendly text "Role not found.") on `sendInvitations`, but
  `NOT_FOUND`/`ENTITY_NOT_FOUND` "Could not find flat entity in maps" (friendly text "An error occurred.") on
  `createApiKey` — for the same missing row. The auth plane collapses both into one sentence, "Role not found
  in this workspace". A single shared helper cannot reproduce the reference's per-plane labels, so each arm
  re-frames the delegated error into its own plane's frame: `role_lookup_error()` for the key, an inline
  `map_err` for the invitation. Both were measured with a census guard, and both probes left
  `appToken=2385 invited=10` untouched.
* **`roleId: "not-a-uuid"` is the one frame the arm answers itself.** The reference refuses it in its DTO
  layer with `BAD_USER_INPUT`/"roleId must be a UUID" and no `subCode`. Letting it reach the port's
  deserializer would produce a different shape, so the arm parses the uuid and emits that exact frame.
* **Two auth-plane sentences remain the auth lane's.** `each value in emails must be an email` and
  `All emails's elements must be unique` are class-validator wording; the port's equivalents come from
  `auth/service.rs:65` and `auth/account_tokens.rs:112` ("Email is not a valid email address", "Emails must be
  unique in an invitation batch") in the same `BAD_USER_INPUT` category but with `subCode: INVALID_INPUT`.
  Matching the words here would mean restating the auth lane's validation rules in this plane.
* **An undeclared subfield is a schema-layer gap, not a root bug.** The reference answers
  `GRAPHQL_VALIDATION_FAILED` for `sendInvitations(emails: []) { notAField }`; this plane's layer-1 validator
  checks argument and input-object shapes but never walks a return type's subfields, so the arm answers with
  no error and the projection keeps the requested key as **`{"notAField": null}`** (measured: the first leg
  run asserted `{}` and went red with `left: Object {"notAField": Null}`, so `project()` nulls an unsourced
  selection rather than dropping it). The pin now asserts that exact node and names the reference's refusal as
  the divergence — enabling output-subfield validation is a schema-wide change with its own blast radius, the
  same one as the `__schema` section below.

Markers. The build was gated ~2 h on a stale swap-free reading (`memory_pressure` reported 54–60% free the
whole time); once a leg actually ran, `vm_stat` showed **1500 MB truly free plus 2963 MB reclaimable**, and
every leg below finished with a real `test result:` line — the swap *total* (5.5 GB held by the user's
ambient apps) was the misleading signal, not physical headroom.

| marker | value |
| --- | --- |
| single pin (`logs-pin-probe-b.log`) | `PIN_RC=0`, `test result: ok. 3 passed; 0 failed; … 2694 filtered out`, `FAILED=0`, `OS61=0`, `ENOSPC=0` |
| wide `metadata::api::` (`logs-wide-metadata-api-root9final.log`) | `FMT_RC=0 CLIPPY_RC=0 CLIPPY_ERRORS=0`, `WIDE_RC=0`, `DB_RESULT=test result: ok. 398 passed; 0 failed; … 2299 filtered out`, `RESULT_LINES=3`, `OS61=0`, `ENOSPC=0` |
| `APPLIED` (root 9) | `arm_removed chars=80` |
| `FLIP_RC` / `COMPILE_ERRORS` / `LEG_HIT_LINES` | 101 / 0 / 1 |
| flip panic (`logs-arm-flip-root9.log.flip`) | `handlers.rs:9837` — "the required [String!]! argument is refused" |
| `RESTORE_MATCH` / `RESTORE_RC` | 1 (`blob=f333eedd6f9e84e8975f6f37034ed19e7c190d92`) / 0 |

398 is 397 plus this pin. The flip bites on the `missing` leg because the required-`[String!]!`-argument
refusal for this root is emitted **by the arm's own `emails.as_array()` guard**, not by a plane-wide
validator — strip the arm and that sentence disappears, which is the non-vacuity. Two earlier legs were
assertion bugs in my first draft, not product behaviour: `undeclared` expected `{}` where `project()` answers
`{"notAField": null}` (fixed above), and the two `map_err` closures read a nonexistent `error.message` on
`AuthError` (the struct is `{ status, code, messages: Vec<String> }`) which broke the build with `E0609`
until both were routed through `missing_role_failure(&error)` over `error.messages`.

## Question #3: an undeclared root is a validator answer, not a transport one

`probe-undeclared-root-status.py` → `legs-undeclared-root-status.txt`, on the live reference with the
bearer minted by `mint-ref-token.py`. A root the schema never declared answers **HTTP 200** with an
errors-only frame (`data` absent), `GRAPHQL_VALIDATION_FAILED`, and
`Cannot query field "<name>" on type "Query".` / `… on type "Mutation".` plus a `locations` entry — so
it is not a status bug for the coordinator; the name belongs in the op-extra table and the fix is a
name comparison against the declared set. The same refusal shape decides a plane mistake
(`query { revokeApiKey }` → `Cannot query field "revokeApiKey" on type "Query".`), which is what the
`if !ctx.is_query` guard on each arming mirrors. Census unchanged across the four legs.

## Framing group: 30 of 30 legs bite

`metadata-parse-framing-2026-12-04/flip-pins-resolution.sh` on the tip, `TARGET=$WT/rust/target`
(the lane's warm target, not the `/tmp` one), `NUDGE_TEST_DATABASE_URL` emptied so the pure pin never
touches the gate's database:

| marker | value |
| --- | --- |
| `BASE_RC` | 0, `test result: ok. 38 passed; 0 failed` |
| mutant legs | 30 |
| legs with `RC=101 COMPILE_ERRORS=0` | 30 |
| legs whose measured panic matched `WANT` | 29 in the group, then the 30th in a single-mutant re-run |
| `RESTORE_MATCH=1` | 30 |
| final green leg | `FLIP_GREEN_RC=0`, `test result: ok. 38 passed; 0 failed` |

Three defects the run exposed and what fixed them:

* `query-less-gate-removed` printed `EXPECT_HITS=0`: the mutant went red, but the panic named a
  different leg than the `WANT` claimed. The measured abort is
  `api.rs:2926 … leg document parameter that is null: no frame answered` — the table stops at the
  null-document row, which precedes the `{}` row. The `WANT` was re-attributed and the single mutant
  re-run: `A_FRAMING_query-less-gate-removed_RC=101 COMPILE_ERRORS=0`, `A_EXPECT_HITS=1`,
  `A_RESTORE_RC=0`.
* `array-word-is-object`, `number-word-is-string`, `method-declaration-flag-ignored` and
  `multiple-operations-take-the-first` each report on a leg earlier in the table than the row that
  carries their mechanism, because one `#[test]` loops the table and aborts at the first mismatch.
  Their `WANT` strings are the leg that actually panics, with the reason recorded next to each entry.
* `check-wants.py` (same directory) is the no-compile guard: it builds the set of texts any assertion
  in the group's files can emit, flags a `WANT` no assert can print, and AST-detects a mutant defined
  twice — the duplicate-key form that silently hid two `WANT`s behind the first definition.

## Arming count, measured by an instrument

`census-arms.py` parses `pub async fn dispatch(` up to the
`name if super::service::stub_root(name).is_some()` fallthrough, resolves the `pub const …: &str`
names the arms use, and reports per root. On this tip:

```
REVISION=df5b95f9 AUTHENTICATED_ARMS=128 STR_CONSTS=16 CARRIERS=19
ARMED 1/19
```

`ARMED n/19` is the number of carrier roots with a real `dispatch` arm; the earlier `126` arm count
in this file came from a line scan that stopped at a guard it could not parse. The script reads
`HEAD`, not the worktree, so the figure is a property of a commit rather than of whatever edit is in
flight, and the denominator now comes from the tracked `carrier-roots.txt` instead of a file under
`/tmp` that a sweep can delete while the census still prints `CARRIERS=0` as if the queue were empty.
The denominator is 19, not the 20 in the batch brief: `signOut` and `getAuthTokensFromLoginToken`
already have arms in `dispatch_public`, which is a different dispatcher, and the six-public-name
commit decided their split deliberately.

After each root folded, the same instrument on the same revision shows the queue advancing. The
`7/19` figure was measured at `64974b97` (recorded in "Roots 5 to 7" above); the current tip adds one
carrier:

```
REVISION=9ec80dbb AUTHENTICATED_ARMS=135 STR_CONSTS=16 CARRIERS=19
ARMED 8/19
```

The newly armed carrier is `sendInvitations` at `handlers.rs:281` (the `7 → 8` step). `createApiKey`
(`:280`) was already counted in the `7/19`; the same commit only corrects the role frame that arm
returns, it does not newly arm the root. Remaining carriers (11): `initiateOTPProvisioning`,
`impersonate`, `signUpInWorkspace`, `getAuthTokensFromSSOExchangeToken`,
`generateTwoFactorAuthenticationBackupCodes`, `generateTwoFactorAuthenticationRecoveryCode`,
`getAuthTokensFromOTP`, `verifyTwoFactorAuthenticationMethodForAuthenticatedUser`, `stopImpersonation`
(a no-op the reference rejects rather than delegates — non-armable without a reimplementation), and
`activateWorkspace` (deferred: its happy frame needs a workspace transition the port cannot seed
read-only).


## Two numbers the fleet was carrying

`STUB_ROOTS` is **341** entries on every tree I can read: my tip (block at
`metadata/api/service.rs:13174`), `origin/main` (block at `:12361`) and the auth lane's tip
`12f724b7`, with identical name sets in all three (extra 0, missing 0). `StubRoot {` tokens and
in-block `name: "..."` literals agree at 341, 0 entries are const-named, and the split is
114 Query / 222 Mutation / 5 other. The file-wide `name: "` count is 367; the 26 outside the block
are test fixtures. A figure of 357 arrived in one of the dispatched briefs as
"357 entries starting `metadata/api/service.rs:12861`" — that line number is inside no STUB_ROOTS
block on these trees, and the coordinator has since counted 341 independently, so the number is
retired here rather than reconciled.

The dispatch-arm census that matters for this queue: `dispatch` has 126 arms at indent 8 covering
135 distinct name literals (66 of them guarded), and **none of the 19 carrier roots appears**; all
19 are nevertheless declared in `STUB_ROOTS` and arg-specified in `ARG_SPECS`, which is why the fix
is an arm and not a schema change.

## Ownership note

`feature/stub-root-arming` was released as a writer of `metadata/api/handlers.rs` and disbanded; its
read-only reference probes live in `/tmp/stub-roots-probes/` and
`.worktrees/stub-roots/rust/parity/stub-roots-2026-12-05/`. Its census `NOT_DECLARED_ON_REFERENCE:
[]` corroborates the finding above: the gap is the answer, not the declaration. Nothing in this
directory references a path inside another lane's worktree as evidence.

## `__schema`: measured, then flipped to answer the reference's way (target 4)

The ledger's single `introspection` row was assigned to me by `portFileLine
metadata/api/selection.rs:12697`. That line is from the coordinator's snapshot and has rotted: after
the arming commits `12697` is the argument-null coercion `push` in `validate_arguments`. The real code
is `const SCHEMA_FIELD: &str = "__schema"` (`:12716`), the `META_TYPES` table (`:12721`–`:12792`),
`introspection_disabled` (`:12812`), the two entries `introspection_errors` (`:12889`, `refuse=true`)
and `introspection_errors_signed` (`:12893`, `refuse=false`), and `type_introspection_root` (`:12905`)
which matches **only** `TYPE_FIELD` — so the signed answer path at `api.rs:500`–`:509` serves `__type`
but never `__schema`.

Both planes measured live on `:3001` (read-only, bearer from `mint-ref-token.py`):

* **Anonymous — already matching.** `POST /metadata {"query":"query{__schema{queryType{name}}}"}`
  without a bearer answers HTTP 200, `data` absent, `GRAPHQL_VALIDATION_FAILED`, and the two
  sentences `GraphQL introspection has been disabled, but the requested query contained the field
  "__schema".` / `…"queryType".` — the identical string `introspection_disabled()` emits, and
  `collect_meta_errors` recurses so the port produces the same per-subfield pair. No gap here.
* **Signed — the actual divergence.** The same query **with** a bearer answers
  `{"data":{"__schema":{"queryType":{"name":"Query"}}}}` at HTTP 200 on the reference, but this port
  returns the refusal: the signed test at `:16526`–`:16527` asserts
  `vec![disabled("__schema"), disabled("queryType")]`. So the reference is *more* permissive than the
  port, and the `disabled` pins encode that difference, not a shared stance.
* **Depth of the gap.** A signed `__schema{types{name kind} directives{name}}` on the reference
  enumerates **730 types** (378 `OBJECT`, 225 `INPUT_OBJECT`, 112 `ENUM`, 12 `SCALAR`, 3 `UNION`) and
  **5 directives**. `META_TYPES` is the 6-type introspection meta-skeleton only; it does not list the
  live domain. Closing the row is therefore full signed schema serialisation over the metadata
  registry, not widening a table.

The batch brief's "~135 rows" understates the graph: the only 135 in this file is the `AUTHENTICATED_ARMS`
count my census prints; the reference's signed introspection graph is 730 types.

**Target 4 asked for this flip explicitly, so it is now implemented** (uncommitted, awaiting the cold
build + the origin/main merge — the code touches only `metadata/api/**`, so it cannot collide with the
front-ui/CI merge). What landed:

* `introspection_errors_signed` (`selection.rs:12890`) now un-refuses **both** `TYPE_FIELD` and
  `SCHEMA_FIELD` for a signed Query (`matches!(field.name.as_str(), TYPE_FIELD | SCHEMA_FIELD)`), so a
  signed `__schema` validates through the `refuse=false` path (leaf rule + meta-subfield checks still
  run; only the `introspection_disabled` push is skipped).
* `schema_introspection_root` + `introspection_schema_answer` + `schema_type_universe` (`selection.rs:12995`+)
  emit the `__schema` node from the metadata registry: `queryType`/`mutationType`/`subscriptionType`
  reuse `introspection_type_answer(Some("Query"/"Mutation"/"Subscription"), …)`, and `types{name kind}`
  enumerates SCALAR_TYPES + ENUM_VALUES + INPUT_TYPES + UNION_REGISTRY + TYPE_REGISTRY + ROOT_TYPE_NAMES
  + META_TYPES. This answers with the **port's own type universe**, which is "the reference's way"
  structurally — not a fabricated 730-type dump.
* `introspection_outcome` (`api.rs:511`) gained the signed-`__schema`→Answer branch.

The "rewrite seven assertions" figure was wrong: I checked each `disabled("__schema")` site by its
helper. Six of them run through `credential_less_introspection` (the anonymous `refuse=true` path), so
they correctly STAY refused — the reference also refuses an anonymous `__schema` (measured, same
sentence). Only **two** assertions encode the signed refusal and changed: the signed pin
`a_signed_type_root_validates_without_the_disabled_refusal` (`selection.rs`, was `vec![disabled("__schema"),
disabled("queryType")]`, now `Vec::<String>::new()`) and the handler-boundary pin
`the_introspection_outcome_keeps_the_credential_boundaries` (`api.rs:1393`, was `matches!(…, Errors)`,
now asserts an `Answer` with `queryType == {"name":"Query"}`). A new `a_signed_schema_answer_carries_the_reference_shape`
pins the node (queryType name, Query/Mutation OBJECTs, String SCALAR, the 5 directives).

Non-vacuity is staged in `parity/mc/flip-schema.sh`: flip A drops `| SCHEMA_FIELD` (both signed pins must
go red), flip B nulls the answer builder (the shape pin must go red), each leg proven by a real
`test result:` line. Two-sided evidence: the reference side is the live capture in
`parity/mc/legs-reference-introspection.txt` (signed 730 types / anonymous refusal); the port side is the
`introspection_outcome` unit boundary, which is the exact function the `/metadata` handler calls — so a
signed caller answers and an anonymous one refuses without needing a separate live server. A live
port-server probe on a bound port is queued for the build window as belt-and-suspenders.


## Target 3: the six op-extra rows measured against the live reference

The brief listed six "port serves, no reference counterpart" rows anchored in my files. I probed the
reference `/metadata` plane signed (`parity/mc/legs-reference-opextra-types.txt`,
`parity/mc/ref-roots.json`, `parity/mc/ref-types.json`) and the result is not what the rows claim:

| differ row | plane | my anchor | reference `/metadata` measured |
| --- | --- | --- | --- |
| `FileWithSignedUrl!` | core/Mutation | selection.rs:4284→ | `completeFileUpload`/`complete*LogoUpload` **exist**, all return `FileWithSignedUrl!` |
| `FileUploadTarget!` | core/Mutation | selection.rs:4313→ | `createFileUpload`/`createNewWorkspaceLogoUpload` **exist**, return `FileUploadTarget!` |
| `Workspace!` | core/Query | handlers.rs:251 | `currentWorkspace` **exists**, returns `Workspace!` |
| `[RecordPermissionsResult!]!` | core/Query | selection.rs:4229→ | `recordPermissions` **exists**, returns `[RecordPermissionsResult!]!` |
| `SearchResultConnection!` | core/Query | metadata/builders.rs:96 | type **absent**; `search` is only a `SPECIAL_METADATA_FIELDS` string at :96, and the reference has **no** `search` root on either plane |

Four of the five in my files are **not** port-only: the reference's metadata plane declares each root
with the exact type/nullability the port uses (`MATCH` on every line of the capture). They surface as
`core/*` op-extra because the differ scores the CORE `/graphql` plane, where the reference does not
re-declare these metadata roots — the operations are metadata-plane-correct, so "drop the port root"
would manufacture op-missing/type-missing rows, and there is nothing to match on the core side because
the reference never intended these roots on core. The right disposition is a plane-attribution fix in
the instrument, not a code edit in `metadata/api/**`.

`SearchResultConnection!` is genuinely reference-absent, but its declaration is **not** in my files: the
type is built in `query/entry/schema.rs:497` and `query/entry/graphql.rs:5123`/`:5130` (the
core-introspection lane's `query/entry/**`). The ledger anchor `metadata/builders.rs:96` is the
`SPECIAL_METADATA_FIELDS` list entry `"search"`, not a `SearchResultConnection` declaration. So the
brief's "in `metadata/api/builders.rs`" path does not exist and the actionable declaration sits in the
core lane's exclusive files. Reporting rather than editing `query/entry/**`.
