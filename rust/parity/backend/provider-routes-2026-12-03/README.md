# Provider routes two-sided capture — 2026-12-03

Lane: `feature/provider-routes`. Scope: the 22 REST routes the API-surface differ
flagged `route-missing` on main (9 `/webhooks/*`, 8 `/auth/*`, 5 `/oauth/*`).

## Method

`probe-provider-routes.py` issues each request with the upstream-declared HTTP method
against a base origin, twice (unauthenticated, and with a read-only minted bearer token),
with **redirects disabled** so the 302 status and `Location` are the measured contract.
The reference leg runs against the read-only app at `http://127.0.0.1:3001` (workspace
`146e25fe-…`); the port leg runs against this lane's own build at `http://127.0.0.1:3010`
(parity workspace `225e7928-…`). `compare.py` aligns the two legs and normalizes only the
two config-dependent tokens — the request origin (`http://127.0.0.1:<port>`) and the
workspace UUID that legitimately differs between instances — before comparing status,
`content-type`, `location`, `cache-control`/`pragma`, and body bytes.

Artifacts:
- `reference-leg-raw.json` — 32 request/case captures on the reference (raw + authed legs).
- `port-leg-raw.json` — the same 32 cases against the lane build.
- `comparison.md` — per-case `ref | port | verdict` table.

Result: **0 diffs of 32 cases** — every path reproduces the reference status, content-type,
error envelope (message string + `extensions.code`), redirect `Location`, and the
`Cache-Control: no-store` / `Pragma: no-cache` headers on the token-grant/introspect/revoke
success-or-error branches.

## Behavior notes (what the live reference actually does)

- **`POST /webhooks/stripe`** → always `500` `BILLING_UNHANDLED_ERROR`
  `Cannot read properties of undefined (reading 'webhooks')`. The Stripe secret is
  unconfigured, so `stripe.webhooks.constructEvent` throws before any event handling.
  The `400 BILLING_MISSING_REQUEST_BODY` branch is **unreachable**: express populates
  `req.rawBody` (an empty buffer is truthy) for every POST that reaches the route.
- **`POST /webhooks/microsoft/{calendar,messaging}`** → `validationToken` query echoes
  `escapeHtml(token)` as `text/plain`; otherwise `200 text/html` with an empty body. The
  earlier modeled `500 value` branch does not exist on the reference.
- **`POST /webhooks/messaging/resend`** → always `403` `MESSAGING_WEBHOOK_NOT_CONFIGURED`
  `RESEND_WEBHOOK_SIGNING_SECRET is not configured` (driver checks config before body).
- **`POST /webhooks/messaging/ses/{inbound,outbound}`** → valid JSON container → `403`
  `MESSAGING_WEBHOOK_NOT_CONFIGURED` `SES_SNS_TOPIC_ARN_ALLOWLIST is not configured, every
  SES webhook payload is rejected`; empty/invalid body → `400` `MESSAGING_WEBHOOK_INVALID_PAYLOAD`
  `Invalid SNS payload`.
- **`GET|POST /webhooks/workflows/{ws}/{wf}`** → `404` NOT_FOUND. Port reads
  `core.workspace` to pick between `Workspace {ws} not found` and `Workflow {wf} not found
  in workspace {ws}` (the success branch needs a persisted workflow, not reachable from a
  read-only probe).
- **`/auth/apps/{authorize,callback}`, `/auth/apps/custom/callback`, `/auth/google-apis`,
  `/auth/google-apis/get-access-token`, `/auth/microsoft-apis`,
  `/auth/oauth-propagator/callback`** → `302` express-style redirect (`text/plain`,
  `Found. Redirecting to {base}{path}?errorMessage=…`) into the SPA, except
  `/auth/oauth-propagator/callback` (standard Nest `400 "Missing state parameter"`) and the
  `POST /auth/apps/custom/callback` custom-envelope `400`.
- **`/oauth/{token,revoke,introspect,register,register/{clientId}}`** → the reference uses
  three distinct envelopes: ValidationPipe `400 {"message":[…],"error":"Bad Request",
  "statusCode":400}`; RFC `{"error","error_description"}` for the token endpoints (these
  carry `Cache-Control: no-store`); and `invalid_client_metadata` for DCR validation.

## Residuals handed forward (out of scope / unreachable, with reasons)

1. **Malformed-JSON body `400`** (`microsoft`, `resend`, `ses`): when the POST body is a JSON
   scalar or unparseable, the reference returns a standard Nest envelope whose `message` is a
   V8 `JSON.parse` error string (e.g. `Unexpected token '"', "\"x\"" is not valid JSON`). This
   is framework-level body-parser behavior identical across every JSON route, not specific to
   these handlers; the port returns the handler's own `Invalid SNS payload` / `200` for those
   inputs. The exact V8 message text is Node-version-specific and deliberately not reproduced.
2. **Credential-gated success branches**: Stripe event handling, real Gmail/Graph notification
   persistence, SES allowlist matching, and DCR `201` registration success all require external
   credentials or a `client_id` row. DCR `201`/read-registration success was **not** probed
   because a successful registration would persist a row on the read-only reference. The routes
   are mounted and their credential-less behavior is matched.
3. `apps_authorize`/`apps_callback` deeper branches (valid `transientToken`, OAuth `code`)
   require a provisioned app connection; only the missing-parameter redirect is measured.

## Closure

All 22 normalized paths now register a matching `.route()` in
`crates/server/src/routes/{provider_webhooks,connection_provider,oauth_server}.rs`, merged in
`crates/server/src/routes/mod.rs`. 22 unit tests (`cargo test -p nudge-server --bins --
provider`) pin the exact status + envelope. `clippy --all-targets -D warnings` clean, `fmt` clean.
No push, no merge to main (parent runs the canonical harness gate).
