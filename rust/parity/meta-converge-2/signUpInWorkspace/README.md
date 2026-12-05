# `signUpInWorkspace` on the metadata plane (2026-12-05)

The root is in `PUBLIC_AUTH_ROOT_FIELDS` (`rust/crates/server/src/metadata/api/handlers.rs:1433`), so
an anonymous caller reaches `dispatch_public` — but no arm matched it, and the fallthrough at
`handlers.rs:1497` answered `UNAUTHENTICATED` / "Missing authentication token" for a mutation whose
arguments the reference never looks at. This block arms the root.

The port cannot build the node. `signUpInWorkspace` signs a new account into an **existing**
workspace through an invitation, and the only invite-join in this repo is
`join_workspace_if_invited`, which is module-private at `rust/crates/server/src/auth/account_tokens.rs:474`.
The alternative — creating a workspace for a caller who was not invited — is a different behaviour
than the reference's, so the arm refuses with the frame the reference measures.

## The reference's ladder, captured live

Four read-only captures against `http://127.0.0.1:3001/metadata`, anonymous, each carrying an
`objectRecordCounts`-style census of `core."user"`+`workspace`+`userWorkspace`+`userSession`+`appToken`
before and after (`changed: false` in all four, so none of these documents writes):

| capture | what it varies |
| --- | --- |
| `reference-ladder.json` | malformed email, empty password, short password, newline password, well-formed args, omitted args, unknown arg, unknown selection field |
| `reference-password-rule.json` | nine passwords by utf16 length: 1, 4, 7 refused / 8, 9, 10, 13 passed to the gate |
| `reference-whitespace-rule.json` | whitespace-only email and password, tab+newline password, length 50 vs 51, `a@@b.co`, `A@B.CO` |
| `reference-invite-legs.json` | the invitation arguments: absent, empty, bogus, both together, plus the empty email |

Every refusal is HTTP 200 with `"data": null` and one error. The frames:

| input | `extensions.code` | message | `subCode` | `userFriendlyMessage` |
| --- | --- | --- | --- | --- |
| email `""` | `BAD_USER_INPUT` | `email must be an email, email should not be empty` | absent | `An error occurred.` |
| email `"   "` | `BAD_USER_INPUT` | `email must be an email` | absent | `An error occurred.` |
| email `"not-an-email"`, `"a@@b.co"` | `BAD_USER_INPUT` | `email must be an email` | absent | `An error occurred.` |
| email `"A@B.CO"` | — | reaches the gate | — | — |
| password `""` | `BAD_USER_INPUT` | `password should not be empty` | absent | `An error occurred.` |
| password len 1/4/7/51, `"   "`, any `"…" with a newline` | `BAD_USER_INPUT` | `Password too weak` | `INVALID_INPUT` | `Password too weak` |
| password len 8/9/10/13/50, `"        "` (8 spaces) | — | reaches the gate | — | — |
| anything that passes validation, with or without `workspaceId` / `workspaceInviteHash` / `workspacePersonalInviteToken` | `FORBIDDEN` | `New workspace setup is disabled` | `SIGNUP_DISABLED` | `New workspace setup is disabled` |

Two rules the captures settle:

- **The empties are literal, not trimmed.** `@IsNotEmpty()` does not trim, so `"   "` fails
  `@IsEmail()` only, and `"   "` as a password is a *strength* failure, not an empty one. The
  joined message for the empty email is class-validator reporting both failing rules in declaration
  order — the same shape the port already emits for an empty invite hash at
  `handlers.rs:2791` (`invite_hash_argument`).
- **The password rule is exactly the port's own** `auth::crypto::is_valid_password`
  (`rust/crates/server/src/auth/crypto.rs:111`): utf16 length in `8..=50` **and** no `\n`. The
  length series, the inclusive 50 boundary, the newline refusal, and the eight-spaces pass-through
  agree with it leg for leg.

## What the arm uses

`sign_up_in_workspace` (`handlers.rs:2755`, dispatched at `:1483`, const at `:1408`) validates
through helpers the repo already owns rather than new ones:

- `workflow::actions::exec::is_valid_email_address`
  (`rust/crates/server/src/workflow/actions/exec.rs:1314`) decides the email, **not**
  `auth::service::normalize_email` (`rust/crates/server/src/auth/service.rs:65`). `normalize_email`
  accepts `a@@b.co`, which the reference rejects; `is_valid_email_address` refuses it and still
  accepts `A@B.CO`, so the arm matches all four measured email cases. `normalize_email` is left
  alone — 23 callers in the auth plane, and changing its grammar is a bigger decision than this arm.
- `auth::crypto::is_valid_password` decides the password.
- `argument_should_not_be_empty` (`handlers.rs:2907`) supplies the `password should not be empty`
  message, the same helper `checked_argument_text` uses.

## Pinned

`the_sign_up_in_workspace_root_carries_the_reference_refusal_ladder`
(`handlers.rs:10439`, helpers `user_rows_for` `:10671`, `session_rows_for` `:10685`, `refusal_leg`
`:10696`) is DB-gated on `NUDGE_TEST_DATABASE_URL` and asserts code, message, `subCode` presence/absence
and `userFriendlyMessage` per leg, plus that no account or session row exists for the addresses this pin
sent. **Thirteen legs**: four email rules
(malformed, empty, whitespace, double-at-sign), five password rules (empty, seven-char, newline,
whitespace, fifty-one), and four that pass validation and reach the gate (well-formed, exactly fifty,
uppercase domain, fully-populated invitation arguments).

## Open

- Arming here means **refusing** here. Completing the root needs a sign-up-into-an-existing-invited-
  workspace flow, and `join_workspace_if_invited` is module-private in the auth plane
  (`auth/account_tokens.rs:474`) while `auth::service::sign_up` always creates a workspace
  (`auth/service.rs:115`, `:145`). That is the auth lane's ownership, so this arm deliberately does
  not reach across for it; the refusal is the honest state of the port's contract today.
- The arm refuses **unconditionally**. The reference's own gate
  (`workspace_count == 0 || (multiworkspace && !workspace-creation-limited)`, plus the
  provisioned-destination escape in `rust/crates/server/src/auth/sso/flow.rs:432-454`) is not read
  here: on this deployment the answer is the same frame, and until an invite-join path exists on the
  metadata plane no condition makes the arm able to return a node. When that path lands, the gate
  condition and the `SignUp` projection belong in this arm together.
- The `omitted-args` and `unknown-arg` legs (`GRAPHQL_VALIDATION_FAILED`, HTTP 400) come from the
  entry layer's required-argument check against `ARG_SPECS`, not from this arm, so the pin does not
  claim them.
- The published differ table does not score this root, so no ledger row is expected to move from this
  block: on `origin/main` `a0724978`, `git grep -c "signUpInWorkspace" origin/main -- rust/UI_PARITY.md`
  = 1 hit, at `:13433`, and that line is prose, not a generated row. The table itself is **18 rows**, all
  `rest-route-extra` registered in `auth/routes.rs` / `auth/account_tokens.rs`. Making the fix visible in
  the ledger needs a per-root error-frame leg in `rust/tools/api-surface-diff.py`, which belongs to the
  differ's owner — the ledger delta here is zero by measurement, not by assumption.
- Scripts: `capture-reference-ladder.py`, `capture-reference-password-rule.py`,
  `capture-reference-whitespace-rule.py`, `capture-reference-invite-legs.py`. They mint no token and
  write no rows; re-run them against a live reference to refresh the tables.
