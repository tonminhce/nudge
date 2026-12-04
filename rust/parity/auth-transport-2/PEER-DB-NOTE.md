# Peer-database incident — `nudge_ab_recapture`, 2026-12-04 09:01:20Z–09:02:38Z

Nothing here is a parity finding. It is disclosed so the owner of that database can decide what to do
before the next measure reads it.

## What happened

`/tmp/clean-run.sh` picked port `3081` without checking it, launched my binary, and the server exited
with `Error: binding 0.0.0.0:3081 / Address already in use (os error 48)`
(`/tmp/auth-3081.log`, 3 lines total). The health poll then got `200` from the process that already
owned the port — `pid 81264`, launched from the **main** worktree
(`/Users/tonminh-mac/Documents/GitHub/nudge/rust/target/debug/nudge-server`) with
`PG_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_ab_recapture`,
`SERVER_URL=http://localhost:3081` (read from its own process environment, not from my files).

`E2E_DATABASE_URL` pointed at my fresh `nudge_ci_sim`, but that variable only tells the suite where to
run its verification queries; the writes go through the server, which was theirs. So one
`bash rust/tools/auth-e2e.sh` run created users, workspaces, workspace schemas, api keys, invitations,
OTP methods and password-reset rows in `nudge_ab_recapture`.

## What is not usable from that run

- `/tmp/e2e-clean.log` — `289 checks, 94 failures`, measured against a foreign binary and a foreign DB.
- `/tmp/plane-clean.txt` — same server, so it shows `403` on `/auth/me`, i.e. the pre-fix behaviour.
Neither file is tracked, and neither number appears in `MISSING-TOKEN-CONTRACT.md`. The authoritative
after-count for this lane comes from the re-run on a verified-free port with a build canary
(`auth-e2e-after-2026-12-04.log`: `379 checks, 4 failures`, `CANARY_me_without_token=401`).

## The rows the run added

`SUFFIX` is `date +%s` at script start (`rust/tools/auth-e2e.sh:5`), so for this run it is in
`1796374880..1796374958`. Identities follow fixed prefixes:

| prefix | source |
| --- | --- |
| `founder-`, `cookies-` | `rust/tools/auth-e2e.sh:6`, `:163` |
| `tokens-`, `inviter-` | `rust/tools/e2e/account-tokens.inc.sh:1`, `:130` |
| `target-imp-` | `rust/tools/e2e/impersonation-success.inc.sh:3` |
| `SSO-…-exchange-` | `rust/tools/e2e/sso.inc.sh:2`, `:91` |
| `2fa-` | `rust/tools/e2e/two-factor.inc.sh:1` |
| `ws-`, `ws-other-`, `ws-cookie-` | `rust/tools/e2e/workspace-lifecycle.inc.sh:1`, `:61`, `:120` |
Subdomains are the same tokens with a `nudge-` prefix. The `oc-` identities from
`/tmp/origin-probe.sh` are **not** in this set: that probe ran against my own `:3080` and
`nudge_oc_b`. A census the owner can run read-only first:

```sql
SELECT email, "createdAt" FROM core."user"
 WHERE "createdAt" >= to_timestamp(1796374880) AND "createdAt" < to_timestamp(1796374975)
   AND (email LIKE 'founder-%' OR email LIKE 'cookies-%' OR email LIKE 'tokens-%'
        OR email LIKE 'inviter-%' OR email LIKE 'target-imp-%' OR email LIKE 'SSO-%'
        OR email LIKE '2fa-%' OR email LIKE 'ws-%' OR email LIKE '%-exchange@nudge.test')
 ORDER BY "createdAt";
```

Deleting those users also means dropping their `workspace_<id>` schemas and the `core."workspace"`,
`core."userWorkspace"`, `core."apiKey"`, `core."twoFactorMethod"`, `core."workspaceInvitation"` rows —
which is why the cheaper and more reproducible fix is to recreate the database and re-seed it with the
canonical tool (`python3 rust/tools/seed-parity-fixture.py`, which now mints over GraphQL after
`cdce8697`). I have not run anything against `nudge_ab_recapture`, and will not without its owner.

## Procedure change adopted for this lane

`/tmp/clean-run2.sh` and `/tmp/merged-tip.sh` both (1) claim a port only after a real
`socket.bind()` test, and (2) refuse to run a single suite leg unless `GET /auth/me` answers `401`,
which only this lane's build does. A stale `200` from someone else's listener can no longer be mistaken
for a healthy boot.
