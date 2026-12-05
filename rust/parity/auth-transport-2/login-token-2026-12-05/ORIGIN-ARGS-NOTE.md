# Origin handling of the carrier root, measured on the reference (2026-12-05)

Probe: `probe-ref-origin-args.py` → `ref-origin-args-2026-12-05.txt`, read-only against
`http://127.0.0.1:3001/metadata`. Every leg sends an email that cannot match a row
(`nobody-not-seeded@nudge.test`) and a password that cannot match, so no mutation is accepted and no
reference row can be written; the comparison is the error code.

| origin argument | reference answer |
| --- | --- |
| `http://127.0.0.1:3001` | `UNAUTHENTICATED` / `USER_NOT_FOUND` / "User not found" |
| `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` (the creds origin) | same |
| `http://ws-doesnotexist.localhost:3001` | same |
| `http://localhost:3001` | same |
| `""` (empty) | `INTERNAL_SERVER_ERROR` / no subCode / "Invalid URL" |

## What that settles

1. **The reference's pre-auth root does not resolve a workspace from `origin` at all.** The user
   lookup happens first and answers `USER_NOT_FOUND` for every origin shape; only an unparseable
   (empty) origin is refused, and then as `INTERNAL_SERVER_ERROR`/"Invalid URL", not as a workspace
   error. So the coordinator's framing — that the reference "solves" the loopback case by its
   `ws-*.localhost` naming — is true for the **authenticated** plane (that is what
   `rust/parity/skill/mint-ref-token.py::metadata_url` needs the `Host:` label for, so the minted
   token carries a workspace), not for this root.
2. **The port's loopback refusal is a guard-order difference, not parity.** `probe-port-pair.py`
   measured `{ getLoginTokenFromCredentials }` with the loopback origin answering
   `UNAUTHENTICATED`/`WORKSPACE_NOT_FOUND` while the same request with a real credential reaches the
   lookup and issues a token; the reference answers the *user* error in that position. The port
   resolves the workspace from the origin (`handlers.rs:1499` `workspace_labels_from_origin`, used at
   `:1526`) before it looks the user up.
3. **The close itself is unaffected.** The row's claim is that the credential→loginToken capability is
   reachable on the metadata plane, which it is: with the workspace origin the root issues a
   `LoginToken{token, expiresAt}` whose token `getAuthTokensFromLoginToken` consumes into a 590-char
   ACCESS token (`port-before-2026-12-05.txt`). The origin precedence above is a separate,
   not-yet-row-scoped difference and is recorded here rather than claimed as parity.

## Open legs this leaves

- Port vs reference for a **non-empty unparseable** origin: reference gives
  `INTERNAL_SERVER_ERROR`/"Invalid URL"; the port has not been measured on that shape.
- Port vs reference for **unknown email + loopback origin** (the precedence case): the port leg needs
  re-running with the corrected probe, since `probe-port-pair.py` only measured unknown email with the
  workspace origin.
- Whether any other public auth root in the port resolves a workspace from `origin` where the
  reference does not — same class, wider blast radius than this row.
