# The `subCode`-per-code envelope rule, counted from the tracked captures (2026-12-05)

The ledger row this lane was asked to close reads: *the port stamps `subCode` on
`INTERNAL_SERVER_ERROR` codes; the reference stamps `subCode` only on guard codes*. That is a claim
about a **rule**, so the fix in `metadata/api.rs::from_auth_error` had to be measured against a rule,
not against the one `resendWorkspaceInvitation` frame in
`rust/parity/auth-transport-2/resend-error-contract-2026-12-05/`.

`scan-envelope-frames.py` walks every tracked capture under `rust/parity/` whose **file name** names a
side (`ref*`/`reference*` vs `port*`), parses the JSON documents, and counts
`(extensions.code, has extensions.subCode)` pairs **inside one error object** — an earlier version
scanned a character window around each `INTERNAL_SERVER_ERROR` and reported 10 "reference internal
frames with a subCode"; every one of those was a neighbouring frame bleeding into the window, so the
window scan is not the instrument. Text captures are scanned one line per frame for the same reason.

## Measured on this tip (`SCAN_RC=0`)

| side | frames with `extensions.code` | `INTERNAL_SERVER_ERROR` + `subCode` | `INTERNAL_SERVER_ERROR` alone | other codes + `subCode` | other codes alone |
| --- | --- | --- | --- | --- | --- |
| reference | 638 | **0** | 26 | 205 | 407 |
| port | 1574 | **5** | 38 | 836 | 695 |

The reference half of the row holds on every internal frame the fleet has captured: **0 of 26** carry a
`subCode`. The port half holds too: **5 of 43** internal frames do. So the rule implemented is
"an internal-category mapping does not stamp a subCode; a guard-category mapping does", and the
guard-category arms keep theirs (see the `(code, hasSubCode)` table in
`rust/parity/auth-transport-2/resend-error-contract-2026-12-05/ROW.md`).

## What this artifact is not

It is a count over **captured frames**, not over the reference's source. 0/26 is not a proof that no
reference code path can ever stamp a `subCode` on an internal error; it is the whole observable set in
this repository's captures, and it is the set the pins were written against. The per-code `(code,
hasSubCode)` agreement count the instrument publishes lives in
`coverage["errorBattery"]["subCodeRule"]` of `rust/tools/api-surface-diff.py`.
