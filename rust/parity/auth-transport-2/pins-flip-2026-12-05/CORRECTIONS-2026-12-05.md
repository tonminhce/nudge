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

## A claim of mine that the raw read reversed

`PAIRS-2026-12-05.md` originally said the 404 bodies matched on the fields but not byte-for-byte,
because the port appeared to write `{"message": "Cannot GET /auth/roles", ...}` with a space and the
reference wrote it without one. That was **my instrument**, not the server: the AFTER capture renders
the response through `json.dumps`, whose default separators add a space after every colon. Re-reading
the same five legs without parsing them (`../after-capture-2026-12-05/raw-404-2026-12-05.txt:2-12`)
gives byte-identical bodies and identical `content-type` on both planes. The three route rows close on
an exact match.

Lesson worth keeping: any capture that prints a parsed body is printing its own serializer. The repo's
`routes/mod.rs:281` pin already asserted the compact form for `/healthz`, so the compactness was never
in question — the spaced text was an artifact of reading it through Python.

## Why the four surviving neighbours were not dropped in this block

They are the cheapest remaining rows: the reference 404s all four
(`../carrier-scan-2026-12-05/ref-roots-2026-12-05.txt:90`, `:94`, `:97`, `:114`) and every carrier is
already armed (`signOut` `metadata/api/handlers.rs:1463`, `createApiKey` `:280`,
`deleteWorkspaceInvitation` `:279`, `twoFactorAuthenticationBackupCodeStatus` `:276`). No frontend crate
references the paths — a `grep -rn` across `rust/crates` returns only the three server files that
register them.

What blocks it is that the **canonical suite drives them over REST**:

- `rust/tools/auth-e2e.sh:384` posts `/auth/sign-out`
- `rust/tools/e2e/workspace-lifecycle.inc.sh:110` and `:114` post `/auth/api-keys` and
  `/auth/api-keys/token`
- `rust/tools/e2e/account-tokens.inc.sh:257` and `:261` post `/auth/workspace-invitations/delete`
- `rust/tools/e2e/two-factor.inc.sh:78`, `:138`, `:155` get `/auth/otp/backup-codes/status`
- `rust/tools/build-rest-route-artifact.py:46-76` maps all four paths to their root names, which is
  what the differ's REST surface reads

Dropping the registrations would turn those legs red, and the only honest fix is to move them onto the
`md_*` carriers the way the four dropped routes were moved. `rust/tools/**` is not this lane's file —
the same rule that keeps `UI_PARITY.md` with the coordinator. So this is handed over as a scoped ask
rather than done here.

## Corrections list, restated

1. `21 GET /auth/*` → 25, and none of the four dropped paths were among them.
2. the "leg 3 is on hold" hedge → leg 3 ran, `me` and `login-token` 404s are measured.
3. `BAD_USER_INPUT` for a malformed `appTokenId` → wrong, the reference leaks the Postgres cast itself.
4. the `subCode` divergence → confirmed and narrowed to one slot, `metadata/api.rs:112`.
5. the "bodies are not byte-equal" hedge → wrong, caused by printing a parsed body.
6. the four surviving neighbours → carriers armed, reference 404s them, blocked on `rust/tools/**`
   ownership, not on arming.
