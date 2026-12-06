# Session-cookie transport, two-sided (reference live / port static), 2026-12-06

## Reference (http://127.0.0.1:3001, read-only, minted token, opt-in header)

`x-twenty-session-cookie: 1` on `/metadata` makes the reference set the session cookie on the
GraphQL response — there is no REST route involved:

```
POST /metadata  mutation getAuthTokensFromLoginToken(loginToken,origin)   [opt-in]
  HTTP/1.1 200 OK
  Vary: Origin
  Set-Cookie: twenty-session=sess_cBLprUZuKKx-svqPDEC745vrUHUF5ea0-ApRnSZ1lxM;
              Path=/; Expires=Fri, 04 Jun 2027 12:39:52 GMT; HttpOnly; SameSite=Lax

POST /metadata  mutation signIn(email,password)                            [opt-in]
  HTTP/1.1 200 OK
  Set-Cookie: twenty-session=sess_s7rrxCgZ6d3O5_Fts-nKRwJqyUpqwdzuRg__MQYFIF4;
              Path=/; Expires=Fri, 04 Jun 2027 12:39:53 GMT; HttpOnly; SameSite=Lax
```

Without the opt-in header the same exchange returns the token in the body and NO Set-Cookie
(captured this run) — the cookie is gated on the header, exactly as the port's `post_cookie_flow`
legs assume.

## Port (this tree, static — no server booted, gate is live)

`grep -rn SET_COOKIE rust/crates/server/src`: the only `Set-Cookie` append sites are
`auth/routes.rs` (token trio handlers) and `auth/workspace_lifecycle.rs:902`. The metadata plane
(`metadata/api.rs`) never appends `Set-Cookie`; it only calls
`is_request_allowed_to_receive_session_cookie` for origin-gating (`metadata/api.rs:1308`). So the
port issues the session cookie **only via the REST routes the reference does not serve** — the
carrier on `/metadata` is not yet wired to set it.

## Consequence

The reference's auth transport (GraphQL `/metadata` + opt-in + cookie) has no port `/metadata`
equivalent yet. Re-homing the cookie side-effect onto `/metadata` (metadata/api.rs + the token
roots in handlers.rs) is the prerequisite that lets `/auth/tokens`, `/auth/token`,
`/auth/sign-out` (and the cookie sub-sections of `/auth/workspace`, `/auth/stop-impersonation`)
close without leaving the auth-e2e session legs without a carrier. Those files are outside this
lane's ownership (`rust/crates/server/src/auth/**`), so the re-home is routed to the coordinator.
