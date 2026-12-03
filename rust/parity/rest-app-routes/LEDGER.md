# Task #215 — REST app/AI route family (`feature/rest-app-routes`)

Ledger rows this branch answers: `rust/FEATURE-PARITY.md:2067`, `rust/FEATURE-PARITY.md:2068`.
Both files are owned by the delegator, so those rows are **not** edited here — close them from
this table when the branch is merged.

## What the branch registers

`rust/crates/server/src/routes/rest_app/mod.rs:25` (`routes()`), merged at
`rust/crates/server/src/routes/mod.rs:86` after `rest_clusters::routes()`, with the prefixes at
`rust/crates/server/src/routes/mod.rs:31-40` (`/rest`, `/application-registration-claim`, `/app`).
Ten `any(...)` routes, method-checked inside the handler, so a wrong-method leg falls back to
`rest_plane` and keeps the record dispatcher's own answer instead of axum's 405 + `Allow`:

| route pattern | handler |
|---|---|
| `/rest/sdk-client/metadata` | `rest_app/sdk_client.rs:49` |
| `/rest/sdk-client/metadata/{checksum}` | `sdk_client::metadata_route` |
| `/rest/sdk-client/{applicationId}/{moduleName}` | `sdk_client::module_route` |
| `/rest/sdk-client/{applicationId}/{moduleName}/{checksum}` | `sdk_client::module_route` |
| `/rest/front-components/{id}` | `front_components::built_route` |
| `/rest/front-components/{id}/{cacheKey}` | `front_components::built_route` |
| `/rest/front-component-shared-dependencies/{applicationId}` | `front_components::shared_dependencies_route` |
| `/rest/front-component-shared-dependencies/{applicationId}/{cacheKey}` | `front_components::shared_dependencies_route` |
| `/rest/ai-front-components/drafts/{id}` | `ai_front_components::draft_route` |
| `/rest/ai-front-components/drafts/{id}/preview-error` | `ai_front_components::preview_error_route` |
| `/application-registration-claim/github/callback` | `application_registration_claim::github_callback_route` |

Delegation detail that is load-bearing: `rest_plane` (`rest_app/mod.rs:107`) rebuilds the request
with a fresh `http::Extensions` before re-entering a `Router`. Axum 0.8.9 keeps matchit params in
the `pub(crate)` `UrlParams` extension (`axum-0.8.9/src/routing/url_params.rs`); re-entering a
router from a handler merges the outer params with the inner ones, so `Path<String>` inside the
dispatcher reported `Expected 1 but got 2` and every delegated leg 500'd. Pinned by the test pair
`a_delegated_request_reaches_the_dispatcher_under_the_full_path` /
`the_outer_path_params_would_otherwise_break_the_dispatcher` (`rest_app/mod.rs:196`, `:203`) —
the second asserts the 500 that returns when the extensions are left in place, so the pair is
non-vacuous.

## How the measurement was taken

Two probe batteries, each leg run twice (valid bearer token, and no `Authorization` header):

- `probe.py` — 26 legs (the endpoint families + 7 `REGRESSION` paths).
- `probe-extra.py` — 32 legs (methods, action tails, non-UUID ids, real ids, checksum variants).

Reference side: `http://127.0.0.1:3001` (Twenty 2.61.0, workspace `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`),
authed origin `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, token minted through the reference's own
`/auth/sign-in`. Read-only — no request in either battery can write (all legs 4xx except the two SDK
module GETs).

Port side: a second instance of **this branch's build** (`NODE_PORT=3041`,
`NUDGE_FRONTEND_DIST` at the bundle) against the parity database (`nudge_ui_parity`, workspace
`225e7928-607e-438c-b6c2-950a7b675206`), token minted for that origin; `run-port.sh` holds the env.
`:3040` was held by another lane's instance for the whole session, so this lane moved to `:3041`.

`diff-captures.py` compares each leg on `status`, `contentType`, `cacheControl`,
`xContentTypeOptions`, `location`, `bodyHead`, plus raw `bodySha256` for byte identity. Two
normalisations are applied, both recorded in the JSON: the port's own ids are substituted for the
reference's (application / front component / draft / workspace / checksum — from
`/tmp/rar-ids-ref.json`, `/tmp/rar-ids-port.json`) and every host:port is folded to
`http://localhost:{PORT}` (each deployment answers its own `FRONTEND_URL`).

Artifacts: `reference-leg-{1,3}.json` and `port-leg-before.json` / `port-leg-after.json` (main
battery), `reference-leg-{2,4}.json` and `port-extra-before.json` / `port-extra-after.json`
(extra battery), `diff-main-after.{json,txt}`, `diff-extra-after.{json,txt}`,
`verdict-table-after.md`, `dispatcher-order-probe.txt`, `record-plane-smoke.txt`,
`core-sdk-bundle-per-app.txt`.

Before → after on the authed legs: the main battery went from SPA-shell 200 / dispatcher-only
answers to 25 of 26 legs clean; the extra battery from 12 clean to 27 of 32 clean. The 6 remaining
legs are the two classes below, not new guesses.

Reproduce:

```bash
cd rust
python3 tools/mint-port-token.py http://127.0.0.1:3041 /tmp/rar-port-token-3041.json
PORT=3041 bash parity/rest-app-routes/run-port.sh &            # this branch's build, parity db
python3 parity/rest-app-routes/probe.py port http://127.0.0.1:3041 \
  http://localhost:3041 /tmp/rar-port-token-3041.json /tmp/rar-ids-port.json \
  parity/rest-app-routes/port-leg-after.json
python3 parity/rest-app-routes/probe-extra.py port http://127.0.0.1:3041 \
  http://localhost:3041 /tmp/rar-port-token-3041.json /tmp/rar-ids-port.json \
  parity/rest-app-routes/port-extra-after.json
python3 parity/rest-app-routes/diff-captures.py \
  parity/rest-app-routes/reference-leg-3.json parity/rest-app-routes/port-leg-after.json \
  parity/rest-app-routes/diff-main-after.json
python3 parity/rest-app-routes/diff-captures.py \
  parity/rest-app-routes/reference-leg-4.json parity/rest-app-routes/port-extra-after.json \
  parity/rest-app-routes/diff-extra-after.json
```

The reference legs were captured with `python3 tools/mint-reference-token.py <creds> /tmp/ref-token-creds.json`
against `http://127.0.0.1:3001` with `probe.py reference …` / `probe-extra.py reference …`
(`reference-leg-3.json`, `reference-leg-4.json`).

## Verdict table (authed leg, reference vs this branch's port)

Full machine-generated table: `verdict-table-after.md`. Summary per endpoint family:

| endpoint | reference answer | port answer | status |
|---|---|---|---|
| `GET /rest/sdk-client/metadata` | 200 `application/javascript`, 267 884 B, `private, no-store`, `nosniff` | identical, raw-sha equal | byte-identical (both legs) |
| `GET /rest/sdk-client/metadata/{sha256}` | 200, `private, max-age=31536000, immutable` | identical | byte-identical |
| `GET /rest/sdk-client/metadata/deadbeef`, `.../metadata` | 200, `private, no-store` | identical | byte-identical |
| `GET /rest/sdk-client/{nonUuid}/core\|metadata`, `/{nil}/metadata` | 404 `Application "<id>" not found in workspace "<ws>"` | identical | byte-identical |
| `GET /rest/sdk-client/{realApp}/metadata` | 200 vendored module | identical | byte-identical |
| `GET /rest/sdk-client/{app}/{realApp}/nope`, `/{bogusModule}` | 404 `SDK module "nope" not found. Allowed: core, metadata` | identical | byte-identical |
| `GET /rest/sdk-client/{realApp}/core` | 200, 1 015 827 B generated core SDK | 501 empty | **open — residual class 2** |
| `GET /rest/sdk-client` | 400 `object 'sdk-client' not found. eg: companies` | identical | byte-identical |
| `GET /rest/front-components/{id}` + `/{cacheKey}` | 404 `Front component not found` / `FRONT_COMPONENT_NOT_FOUND`, 110 B | identical | byte-identical |
| `GET /rest/front-components/{realApp}`, `/{realApp}/{sha256}`, `/{nonUuid}` | 404 same envelope | identical | byte-identical |
| `GET /rest/front-components` | 400 `object 'front-components' not found. eg: companies` | identical | byte-identical |
| `PUT /rest/front-components/{id}` | 400 `'00000000-…' is not a valid UUID` | 400 `object 'front-components' not found. eg: companies` | **open — residual class 1** |
| `GET /rest/front-component-shared-dependencies/{app}` + key | 404 `APPLICATION_NOT_FOUND` (180 B) for nil, 404 `ENTITY_NOT_FOUND` `Application "<uuid>" does not declare shared dependencies` (165 B) for the real app | identical | byte-identical |
| `GET /rest/front-component-shared-dependencies/{nonUuid}` | 500 bare `"invalid input syntax for type uuid: \"not-a-uuid\""` (52 B) | identical | byte-identical |
| `GET /rest/ai-front-components/drafts/{id}` | 403 `AI component builder is disabled.` / `FORBIDDEN`, `no-store` | identical | byte-identical |
| `GET /rest/ai-front-components/drafts/not-a-uuid` | 400 `Validation failed (uuid is expected)` / `Bad Request` (89 B), `no-store` | identical | byte-identical |
| `POST …/drafts/{id}/preview-error` (empty / absent / numeric / 2001-char / plain content-type) | 400 `Invalid preview error message.` / `INVALID_INPUT`, 103 B, no cache-control | identical | byte-identical |
| `POST …/drafts/{id}/preview-error` (1..=2000 chars) | 403 `AI component builder is disabled.` / `FORBIDDEN` | identical | byte-identical |
| `POST …/drafts/{nonUuid}/preview-error` | 400 `Validation failed (uuid is expected)` | identical | byte-identical |
| `GET …/drafts/{id}/preview-error` | 400 `Query path '…' invalid. Valid examples: …` | 400 `object 'ai-front-components' not found. eg: companies` | **open — residual class 1** |
| `DELETE /rest/ai-front-components/drafts/{id}` | 400 `Query path '…' invalid. Valid examples: …` | 400 `object 'ai-front-components' not found. eg: companies` | **open — residual class 1** |
| `POST /rest/sdk-client/metadata` | 400 `'metadata' is not a valid UUID` | 400 `object 'sdk-client' not found. eg: companies` | **open — residual class 1** |
| `GET /rest/ai-front-components/drafts` (label "no draft") | 400 `'drafts' is not a valid UUID` | 400 `object 'ai-front-components' not found. eg: companies` | **open — residual class 1** |
| `GET /application-registration-claim/github/callback` (bare, `?code&state`, `?error=access_denied`, `?state=empty`) | 302 `text/plain; charset=utf-8`, body `Found. Redirecting to http://localhost:3001/settings/developers?errorMessage=Token+invalid.` | identical apart from its own host | byte-identical |
| `GET …/callback?state={a valid access token}` | 302 → `errorMessage=Authentication+error%3A+Invalid+claim+state+token` (126 B) | identical | byte-identical |
| `GET /application-registration-claim`, `/github`, `/nope`, `POST …/callback` | 404 `Cannot GET /application-registration-claim` etc. | identical | byte-identical |
| 7 `REGRESSION` legs (`/apps/connections/{get,list}`, `/cloudflare/custom-hostname-webhooks`, `/emailing/unsubscribe{,/all,/preferences}`, `/emailing/o/{token}`) | dispatcher `Cannot GET …` 404s, 400 HTML unsubscribe page, 1×1 GIF | identical | byte-identical |

Credential-less legs: all 58 match on both sides (the auth middleware's
`{"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}`
with the bare `application/json` content type is reproduced unchanged, per the framing rules).

## Record plane still reaches the dispatcher

Registering eleven routes under `/rest` could shadow the record paths, so the same authed token was
used to compare envelope shapes on both sides — `record-plane-smoke.txt`. `GET /rest/companies`,
`/rest/companies?limit=2`, `/rest/people?limit=2`, `/rest/tasks?limit=2`, `/rest/opportunities?limit=2`
all return 200 `application/json; charset=utf-8` with `["data","pageInfo","totalCount"]` and the
plural data key on both sides; `/rest/nope` and `/rest/workspaces` keep the
`["error","messages","statusCode"]` 400 envelope; `/metadata/objects?limit=1` 404s identically.

## Residuals

**Class 1 — record-dispatcher validation order (5 legs).** `rust/crates/server/src/query/entry/rest.rs:440`
resolves the object name (`rest_object` → `RestError::unknown_object`, `rest.rs:1619-1628`) **before**
the path-shape guard at `rest.rs:448-453` and before the id parse `parse_path_uuid`
(`rest.rs:1106-1111`). The reference validates the id and the path shape first, so it answers
`'…' is not a valid UUID` / `Query path '…' invalid. Valid examples: …` for paths under an unknown
object. This is not specific to this route family — proven on neutral paths in
`dispatcher-order-probe.txt`: `GET /rest/nope/not-a-uuid`, `/rest/nope/00000000-…` and
`/rest/nope/1/2` all give the reference's UUID/shape message while the port gives
`object 'nope' not found. eg: companies`; `GET /rest/nope` (one segment) and
`GET /rest/nope/groupBy` are identical on both sides, which is the constraint a fix must keep —
`groupBy` is an action literal, not an id, and the existing pins at `rest.rs:2130-2165` plus
`rest_metadata/mod.rs:1782`, `:1852` must stay green. No error string was special-cased in this
branch to hide these legs. **Owner: the lane that owns `query/entry/rest.rs`** — the change is to
run the `path.len()` shape guard and the `path[1]` UUID guard ahead of `rest_object(schema, object)?`.

**Class 2 — the generated core SDK module (1 leg).** `GET /rest/sdk-client/{app}/core` serves a
bundle that is generated **per installed application**, so it cannot be vendored the way the metadata
module was. Measured on the reference (`core-sdk-bundle-per-app.txt`): the two installed apps return
different bytes — `Standard` (`8f0ee64d-19bd-4909-b673-653649978652`) 1 015 827 B sha256 `2dad2fda…2aefe3`,
`Custom` (`a9a498ba-1890-4c8f-9899-fcbd305fe99d`) 1 040 939 B sha256 `37e09f2c…bc290c5` — and the
first line embeds that build's executor path and random lambda id
(`// ../../../tmp/logic-function-executor-tmpdir/lambda-build-4312318b-a7ee-48db-ad7e-772401be9ba4/source/twenty-client-sdk/dist/core/generated/runtime/error.ts`).
The same url re-fetched returns identical bytes (cached per build), framed `application/javascript`,
`private, no-store`, weak etag `W/"f8013-BOlRwRfeajnRQ6xWp2wJnJ6zwyQ"`, `x-content-type-options: nosniff`.
`sdk_client.rs:109` therefore answers 501 for the `core` module instead of pinning another
deployment's generated archive. Closing this leg needs a per-application SDK build on the port side.

**Unreachable here (not claimed either way).** The built front-component bundle
(`front_components.rs:58`) and the shared-dependencies bundle (`:96`) answer 501 because the asset
rows do not exist on either side (`core."frontComponent"."builtComponentPath"` 0 rows in both
databases, `"frontComponentSharedDependenciesBuiltPath" NULL` in both). The AI draft success and
permission branches need a `core."featureFlag"` row that does not exist in either workspace (0 rows),
and the claim-completion branch needs a claim-state token that nothing in this build mints. The
reference's `?state={accessToken}` leg is what proves the failure path instead.

## Vendored asset provenance

`rust/crates/server/src/routes/rest_app/assets/twenty-client-sdk-metadata.mjs` — 267 884 B,
sha256 `35f973056842f3c5d7b4c03775aa6275531ab09af68c5fca32918bdb3a238230`, captured verbatim from
`GET http://127.0.0.1:3001/rest/sdk-client/metadata` on 2026-12-03 (mirror kept in this directory as
`sdk-metadata-module.mjs`, same sha256). The reference serves identical bytes at
`/rest/sdk-client/metadata`, `…/metadata/{any}`, and `…/{app}/metadata`, and the sha256 of these
bytes is the checksum that flips `Cache-Control` to `private, max-age=31536000, immutable` — pinned
by `the_vendored_module_is_the_bytes_the_reference_serves`, `a_matching_checksum_makes_the_module_immutable`,
`the_module_carries_the_reference_javascript_framing` (`sdk_client.rs:163`, `:175`, `:186`).

## Tests

23 tests across `rest_app/**` (crate style: module-level `mod tests`, measured literals from the
captures, no comments). Added this session: the delegation/`UrlParams` pair above. Existing pins
kept at their measured values — none was loosened or deleted.
`cargo test -j 2 -p nudge-server --lib rest_app::` → `23 passed; 0 failed; 2214 filtered out`, and
the same 23 run inside the harness's `nudge_server` lib binary (2237 passed) reported above.

## Gates

| leg | command | result |
|---|---|---|
| fmt | `cargo fmt --all --check` from `rust/` | `fmt_rc=0` (`/tmp/rar-fmt2.log`, empty) |
| clippy | `cargo clippy -j 2 --workspace --all-targets -- -D warnings` | `clippy_rc=0`, 0 `warning` lines (`/tmp/rar-clippy.log`) |
| harness | `CARGO_TARGET_DIR=/tmp/nudge-target-rest-app-routes CARGO_BUILD_JOBS=2 NUDGE_HARNESS_PORT_WAIT_STEPS=60 bash rust/tools/test-workspace.sh` | `harness_rc=0` — 11 test binaries, `2972 passed; 0 failed; 1 ignored` (`5 + 416 + 143 + 171 + 2237`), of which **169 `db_tests` ran and answered `ok`** against the isolated database `nudge_workspace_test_85513` with redis 6387 and `redis://127.0.0.1:6380/15`. Log: `/tmp/rar-harness.log` |

After the harness the two batteries were re-run against the binary that harness built
(`/tmp/nudge-target-rest-app-routes/debug/nudge-server`, 09:40:20) on `:3041` with a freshly minted
token: `diff-main-final.txt` (26 legs, 1 differing) and `diff-extra-final.txt` (32 legs, 5 differing)
reproduce the after-captures exactly, so the formatting pass changed no behaviour.

## Out of stated ownership

- `rust/crates/server/src/routes/json_etag.rs:84` — `fn entity_tag` widened to `pub(crate)` so the
  vendored module gets the reference's weak etag (`W/"4166c-DMZ+3ylSf1asDxMLBzrp8xnyr3o"`) from the
  same SHA-1/base64url code the etag middleware uses. Behaviour unchanged.
- The class-1 fix needs `rust/crates/server/src/query/entry/rest.rs:439-453` (read-only for this
  lane); described above rather than applied.

## Related dispatcher findings (recorded, out of scope for #215)

From `dispatcher-order-probe.txt`, all authed against both sides:

- `GET /rest/companies/groupBy` (no `group_by`): reference `Invalid group_by query parameter -
  should be a valid array of objects - ex: [{"firstField": true}, …]` vs port
  `group_by is mandatory for the groupBy endpoint`.
- `GET /rest/nope/batch`: reference `'batch' is not a valid UUID` vs port 405
  `MethodNotAllowedException` / `Method not supported.`
- `PATCH /rest/nope/x/restore`: reference `'x' is not a valid UUID` vs port
  `object 'nope' not found. eg: companies`.

## Branch state for the merge owner

`feature/rest-app-routes` carries 4 commits on top of `5e14ed7f` (`5d406044` routes + evidence,
`4ee8b9ee` ledger, `e1e50024` handoff + action-literal probes, `399ecb87` id maps + reproduction).
Nothing was pushed or merged; no other branch or worktree was touched. Merging this branch closes
`rust/FEATURE-PARITY.md:2067` and `:2068` for the registered paths; the two residual classes above
stay open rows until `query/entry/rest.rs` changes (`HANDOFF.md`) and the port gains a
per-application SDK bundle build. `rust/UI_PARITY.md` and `rust/FEATURE-PARITY.md` were not edited.
