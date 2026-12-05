# Error-contract row: `resendWorkspaceInvitation` carries a subCode the reference does not

Filed for the coordinator to splice. This is NOT a `rest/route-extra` row — the REST registration
`POST /auth/workspace-invitations/resend` is dropped on this branch and the 404 pair is in
`../after-capture-2026-12-05/PAIRS-2026-12-05.md`. What survives the drop is a divergence inside the
metadata carrier's error envelope, and the differ has no leg that scores it today.

## Row

| field | value |
| --- | --- |
| kind | `error-subCode` (proposed — the differ's existing error families are `error-contentType` and `error-hasLocations`, neither of which reads `extensions.subCode`) |
| surface | metadata GraphQL plane, `/metadata` |
| operation | `mutation resendWorkspaceInvitation(appTokenId: String!) -> SendInvitations!` |
| reference | `{"code":"INTERNAL_SERVER_ERROR","userFriendlyMessage":"There is an issue with your invitation. Please try again."}` + message `Invalid appToken` — **no `subCode` key in `extensions`** |
| port | same code, same message, same `userFriendlyMessage`, **plus `extensions.subCode = "INVALID_INVITATION"`** |
| port writer | `rust/crates/server/src/metadata/api.rs:112` — `from_auth_error` ends with an unconditional `mapped.with_sub_code(error.code)` for every code that is not the missing-token case |
| subCode origin | `rust/crates/server/src/auth/account_tokens.rs:1553` and `:1556` build `AuthError::new(403, "INVALID_INVITATION", "Invalid appToken")`; the root forwards it at `metadata/api/handlers.rs:2073` via `auth_graphql_error` |
| pin state | `metadata/api/handlers.rs:8055` asserts `(error.code, error.message) == ("INTERNAL_SERVER_ERROR", "Invalid appToken")` and the descriptor at `:8060`, but **never asserts the absence of `extensions.subCode`** — so the divergence is unpinned and a fix that removes the slot would not be caught. A second pin makes the same pair assertion at `:7981`/`:7989`. |

## Both sides, same literals, measured 2026-12-05

Reference legs: `ref-extensions-2026-12-05.txt` (full `extensions` object printed),
`ref-value-shapes-2026-12-05.txt`, `ref-determinism-2026-12-05.txt` (6 calls),
`ref-distribution-2026-12-05.txt` (24 calls), `ref-order-2026-12-05.txt` (12 calls across 3 orders).
Port legs: `port-subcode-2026-12-05.txt`, same binary as the AFTER capture.

| literal | reference | port | verdict |
| --- | --- | --- | --- |
| `00000000-dead-4000-8000-000000000000` | `INTERNAL_SERVER_ERROR` / no subCode / `Invalid appToken` / invitation descriptor | same three fields **plus** `subCode=INVALID_INVITATION` | **diverges in one slot** |
| random v4 uuid, nil uuid | identical to the row above | `subCode=INVALID_INVITATION` too | same divergence, value-independent |
| `not-a-uuid` | `INTERNAL_SERVER_ERROR` / no subCode / `invalid input syntax for type uuid: "not-a-uuid"` / `"An error occurred."` | byte-equal on all four | matches |
| `""` | same shape, `invalid input syntax for type uuid: ""` | byte-equal | matches |
| `deleteWorkspaceInvitation(...) { success }` | `GRAPHQL_VALIDATION_FAILED`, extensions carries only `code` | byte-equal | matches |
| `deleteWorkspaceInvitation(...)` (no selection) | `data = {"deleteWorkspaceInvitation": "error"}`, no errors | `data = {"deleteWorkspaceInvitation": "error"}` | matches |
| anonymous | `UNAUTHENTICATED` / `UNAUTHENTICATED` / `Missing authentication token` | same, plus `userFriendlyMessage` recorded in the port capture | not compared on `userFriendlyMessage` |

So the family is one slot wide and it is stable: the malformed-value path already agrees exactly, and
the divergence appears only where the port's own `AuthError` code reaches `from_auth_error`.

## Why this is not closed by this branch

The fix is one writer line in `metadata/api.rs`, which is meta-converge's file (sole owner). Moving
`with_sub_code` behind the codes the reference actually stamps would also touch the other
`from_auth_error` consumers, so it needs the reference's answer per code, not per root. That census is
16 rows in the published ledger and belongs to meta-converge; this lane files the observation with the
file:line so it can be routed.

## Integrity controls

`findWorkspaceInvitations` counted 1 row before and after every reference run and 0 authed rows before
and after the port run, so no probe wrote anything. Token values were never printed; only lengths (668
reference, 590 port). The reference token was minted with `rust/parity/skill/mint-ref-token.py` into
`/tmp/skill-plane-ref-token.json`, deliberately not overwriting the shared `/tmp/ci-ref-token.json`,
which was past its `exp` at capture time.

## One thing I could not explain, recorded rather than dropped

`probe-ref-app-token.py` printed `invalid input syntax for type uuid:
"00000000-dead-4000-8000-000000000000"` for that literal in two separate runs, while 42 later calls
with a byte-identical request body (verified equal in `/tmp/at-querydiff.txt`) returned `Invalid
appToken`. Postgres parses the literal (`select '00000000-dead-4000-8000-000000000000'::uuid` against
`twenty_ref` succeeds), and the response always carries exactly one error, so neither a multi-error
ordering nor a uuid-format rule explains it. The row uses the reproducible answer and states the
anomaly; if the coordinator's instrument ever scores this leg, an unstable reference answer is the
thing to know first.
