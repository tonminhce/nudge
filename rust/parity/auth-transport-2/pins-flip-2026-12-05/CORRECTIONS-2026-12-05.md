# Corrections to ROW-CLASS-2026-12-05.md, after chain 5

Written on the merged tip `e0b9680f` (batch BA `d4dcf37d` folded in). Everything in
`ROW-CLASS-2026-12-05.md` above was written while the compile hold was in force, so its legs 2/3/3b/4
had not run. Four statements need correcting against measurement.

1. **"21 `GET /auth/*` probes"** — the tracked capture lists **25**, at
   `../carrier-scan-2026-12-05/ref-roots-2026-12-05.txt:90-114`. More important than the count: that
   list never included `/auth/roles`, `/auth/me`, `/auth/login-token` or
   `/auth/workspace-invitations/resend` — the four paths this branch drops. The reference half of the
   pair was therefore assumed until today. It is now measured for both verbs in
   `../after-capture-2026-12-05/ref-dropped-paths-2026-12-05.txt:2-9`: 404 with
   `Cannot <VERB> <path>` on all eight, which is what the port answers after the drop
   (`../after-capture-2026-12-05/port-after-2026-12-05.txt:6-9`).

2. **"the port-side 404-after-drop capture is leg 3 of the chain, which is on hold"** — leg 3 ran.
   `me` and `login-token` are measured, not asserted from the registration census. The route rows for
   `roles`, `me` and `login-token` now satisfy the closure rule; the pair table is
   `../after-capture-2026-12-05/PAIRS-2026-12-05.md`.

3. **"a non-uuid `appTokenId` leaks `invalid input syntax for type uuid: "not-a-uuid"` instead of
   `BAD_USER_INPUT`"** — this one was simply wrong. The reference answers the leak itself:
   `INTERNAL_SERVER_ERROR` with message `invalid input syntax for type uuid: "not-a-uuid"` and
   `userFriendlyMessage` `"An error occurred."`; the empty string behaves the same. Both sides are
   byte-equal on that leg (`../resend-error-contract-2026-12-05/ref-extensions-2026-12-05.txt:3-6` vs
   `../resend-error-contract-2026-12-05/port-subcode-2026-12-05.txt:11-12`). No `BAD_USER_INPUT` is
   expected anywhere for a malformed id, and nothing should be changed to produce one.

4. **"the port's error carries `subCode=INVALID_INVITATION` where the reference reads `sub=None`"** —
   confirmed, and narrowed: it is the only difference. Code, message and `userFriendlyMessage` all match
   on a dead-but-valid uuid, and `deleteWorkspaceInvitation` matches exactly on both of its legs,
   including `data = {"deleteWorkspaceInvitation": "error"}`. Writer: `metadata/api.rs:112`, where
   `from_auth_error` stamps `subCode` unconditionally except for the missing-token case. Filed as its own
   row in `../resend-error-contract-2026-12-05/ROW.md`.

The `resend` route row still closes on the 404 pair and still fails the answer half, so the prediction
in the parent file stands: `route-extra` 29 → 25 for the four dropped registrations, plus one
error-contract row in its place.

Chain 5 also puts `rust/tools/auth-e2e.sh` at **419 checks / 18 failures** on this tip. 17 of the 18
trace upstream of this branch: the `signIn` root not carrying an admin login token
(`rust/tools/e2e/impersonation-success.inc.sh:47-50`), which cascades through 12 impersonation checks,
plus the known `rest: unauthenticated list` 403-vs-401 and the `mix subCode` leg. The 18th,
`no roles yet` (`rust/tools/e2e/workspace-lifecycle.inc.sh:48`), is a `getRoles` expectation this lane
owns and has not yet settled. No pin was weakened or ignored to get any of these numbers.
