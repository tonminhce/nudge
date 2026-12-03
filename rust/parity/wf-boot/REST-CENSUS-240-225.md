# REST-surface census for #240 (41-row REST cluster) and the /app/billing legs (#225)

`rest-surface-census-2026-12-03.json` (same directory) is the machine-readable census: every
`*.controller.js` in the reference's shipped engine dist, parsed into base paths (resolved against
the twenty-shared `ApiPath` enum), HTTP methods with per-method paths and names, class-level guards
and exception filters, and the per-file `@license` marker. Provenance and method note are inside the
JSON. Nothing in this document is behavioural: it is what the reference *declares*, not what it
answers.

Totals: 45 controllers, 141 method-decorated routes, 151 concrete route instances once the two
dual-base controllers are expanded (`rest-api-key` serves `/rest/apiKeys` AND `/rest/metadata/apiKeys`;
`webhook` serves `/rest/webhooks` AND `/rest/metadata/webhooks`). Four files carry
`/* @license Enterprise */`: `sso-auth.controller.js`, `billing-webhook.controller.js`,
`app-billing.controller.js`, `dns-cloudflare.controller.js`.

## How this maps onto the differ's 41 REST rows

`rust/parity/backend/api-surface-diff-2026-12-03-batchM.json` (the 78-row measured set) carries the
REST rows as 37 `route-extra` + 4 `route-missing`. The cluster splits three ways, and each part is
now mapped to its declaring controller or to a prior lane's artifact.

### 1. The 37 route-extra rows (`/auth/*`) — already closed as class (a), independently confirmed

`rust/parity/backend/REST-AUTH-CENSUS.md` (the rest-routes lane) probed all 37 port-only paths live
against :3001 (404 cannot-route on every method the port registers) and located the real capability
as a `/metadata` GraphQL root per row. This census adds the independent structural half: upstream's
`/auth` surface is exactly 17 routes, all identity-provider redirects and callbacks —

- `sso-auth.controller.js` (Enterprise): `GET /auth/saml/metadata/:identityProviderId`,
  `GET /auth/oidc/login/:id`, `GET /auth/saml/login/:id`, `GET /auth/oidc/callback`,
  `POST /auth/saml/callback/:id`.
- `google-auth.controller.js` / `microsoft-auth.controller.js`: `GET /auth/{google,microsoft}` and
  `GET /auth/{google,microsoft}/redirect`.
- `google-apis-auth.controller.js` / `microsoft-apis-auth.controller.js`:
  `GET /auth/{google,microsoft}-apis` and `GET /auth/{google,microsoft}-apis/get-access-token`.
- `oauth-propagator.controller.js`: `GET /auth/oauth-propagator/callback`.
- `connection-provider-oauth.controller.js`: `GET /auth/apps/authorize`,
  `GET /auth/apps/callback`, `GET /auth/apps/client-metadata.json` (PublicEndpointGuard).
- `connection-provider-custom.controller.js`: `GET|POST /auth/apps/custom/callback`.

None of the 37 port-only paths appears anywhere in the dist, which confirms the rest-routes lane's
verdict structurally: those rows are port-side REST conveniences whose upstream counterparts are
GraphQL roots, and the census names the exact 17-route set upstream does declare.

### 2. The 4 route-missing rows — each mapped to its declaring controller

- **`/rest/open-api/core`, `/rest/open-api/metadata`** — declared by
  `open-api.controller.js` (`OpenApiController`, baseless controller): `GET generateOpenApiSchemaCore`
  and `GET generateOpenApiSchemaMetaData`. No class-level guards are declared on the controller, yet
  the reference answers unauthenticated `GET /rest/open-api/core` with 403 and authenticated with 200
  (894,909-byte OpenAPI 3.1.1 document) — captured in
  `rust/parity/backend/rest-routes/ref_rest_open-api_core_authed.txt` / `_unauth.txt` and the
  matching `ref_rest_open-api_metadata_*.txt` pair, so the reference-side evidence for both rows
  already exists. The port answers 400 via the record-catch-all ("object 'open-api' not found").
  Verdict: a real declared gap; the fix is a port controller, not a capture.
- **`/rest/ai/generate-text`** — declared by `ai-generate-text.controller.js`
  (`POST generate-text`, guards `JwtAuthGuard` + `AccessPolicyGuard`). The reference answers 400 on
  the differ's probe; the AI surface is entitlement-gated on the reference (only 3/48 AI roots
  resolve, the rest FORBIDDEN — recorded in the live-parity notes), so the endpoint's success-path
  behaviour is uncapturable read-only. The port answers 400 via record-catch-all: status-equivalent
  today, root-level declared gap. Verdict: declared gap with an evidence ceiling; do not treat the
  400-vs-400 as behavioural parity.
- **`/file`** — `file.controller.js` (`FileController`) is a baseless controller whose four GETs all
  require subpaths: `GET /files/application-registrations/:id/*path`,
  `GET /public-assets/:workspaceId/:applicationId/*path`,
  `GET /file/record-export/:id` (via `FileFolder.RecordExport`),
  `GET /file/:fileFolder/:id`. The bare `/file` the differ probed is not itself a declared route, so
  the reference's 404 there is cannot-route and the row is a path-shape artifact, not a capability
  gap. The real declared subpath routes are the gap the differ did not walk; the rest-routes
  directory holds live captures (`ref_file_unauth.txt`, `ref_file_authed.txt`,
  `ref_file_record-export_*`, `ref_file_avatar_*`) for those.

### 3. What the census adds for #225 (`/app/billing`)

`app-billing.controller.js` (Enterprise-licensed) declares exactly two routes on base
`/app/billing`: `GET credits` and `POST charge`, guarded `JwtAuthGuard` + `AccessPolicyGuard` (the
compiled `AccessPolicyGuard` config — `application`-principal-only, `requiredPermissionFlags: []` —
was extracted from the same file and is quoted in the lane's billing probe notes). This is the
"declared upstream" half of the five blocked legs. The other half is unchanged and stays a ceiling:
the reference database holds zero billing tables in any schema, `core."apiKey"` has 8 rows but no
token-hash or applicationId columns (raw keys unrecoverable), and `applicationAuthorization` has 0
rows, so an APPLICATION_ACCESS token cannot be minted read-only and the guarded legs cannot be
captured two-sided.

## Cross-reference: the rest-routes lane measured the same four rows

`feature/rest-routes` lane 2 (tip `1390cf46`, unmerged at the time of writing) drove live probes
against the same `route-missing` rows and its results refine two verdicts above:

- **open-api**: the port already serves the alias path — authed 200 carrying the port's seven
  top-level keys, unauth byte-identical 403/92 B — so the routing half of those rows is closed
  port-side. The residual is the document itself: 5,038/5,058 B vs the reference's 894,909/76,935 B,
  missing `webhooks`/`tags` (Nest-scale OpenAPI generation). This census's "real declared gap, fix is
  a port controller" should read "declared upstream; port answers with a far smaller document — the
  gap is the document, not the route".
- **`/file`**: the rest-routes lane proved both sides 404 byte-identical on the bare path and filed
  the row as a phantom controller base path (differ fix, #253) — same verdict as the "bare-path
  artifact" above, with the differ-side follow-up named.

The structural census here (what the dist declares, with guards and licence markers) is unchanged by
either refinement and remains the upstream-half evidence for both rows.

## What this census does not prove

- Request/response parity for any declared route — the census never sends a request; every
  behavioural claim above cites a capture file that exists on main.
- Guard semantics — `JwtAuthGuard` vs `AccessPolicyGuard` composition is read from decorator
  metadata, not executed; the 403 the open-api captures show despite "no guards" means some
  enforcement (middleware or global guard) is invisible to this method.
- Licence applicability — 4 of 45 controllers carry `/* @license Enterprise */`; the port's
  licence-boundary record counts 815 ENT files in engine/, so these four are inside that boundary
  and their parity treatment follows whatever rule the port applies to ENT files, not this census.
