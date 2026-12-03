# Ledger rows this lane owns — the `rest-route-missing` group (batch M count: 4)

Ledger group as committed: `rust/parity/backend/api-surface-diff-2026-12-03-batchM-ledger.md:33`
(`| rest | route-missing | rest-route-missing | reference declares /file … | 4 |`). The differ writes a
per-row JSON next to that file, but `api-surface-diff-2026-12-03-batchM.json` is not in any ref on this
repo (`git log --all --diff-filter=A -- <path>` returns nothing), so the table below is the row detail for
these four paths and the md line is the ledger citation. `MEASUREMENTS.md` carries the request/response
pairs; `probes/segment-order-2026-12-03.json` carries the dispatcher-ordering corroboration.

Status vocabulary, applied strictly: `CLOSED` only after a post-change capture from a build of this branch
shows the authed leg answering the reference's status and top-level keys. `RESIDUAL` means the port will
stay different by design or the difference belongs to another plane. `HAND-OFF` means the fix lives in a
file this lane may not edit.

| path | disposition now | what the branch changes | condition to close |
| --- | --- | --- | --- |
| `/file` | RESIDUAL (intentional, permanent) | nothing — no handler added | never; the reference's own `@Controller('file')` base has no handler and both sides answer the identical 67-byte `Cannot GET /file` 404. Belongs to #253 (differ must not harvest handler-less base paths) |
| `/rest/ai/generate-text` | HAND-OFF + RESIDUAL | nothing in `query/entry/**` | closes when #251 lands the reference's validation order (arity → trailing UUIDv4 → object name) in `rust/crates/server/src/query/entry/rest.rs`. The upstream surface is `POST`-only, so no `GET` handler belongs here |
| `/rest/open-api/core` | CLOSED (routing) + RESIDUAL (document) | alias registered at `rust/crates/server/src/routes/rest_app/mod.rs:57`, handler `open_api.rs::core_route` | met on `14096433`: authed `GET` → 200 `application/json; charset=utf-8` with `openapi, info, servers, components, security, externalDocs, paths`; unauthed → the 403 `statusCode, messages, error` refusal, 92 B, byte-equal to the reference |
| `/rest/open-api/metadata` | CLOSED (routing) + RESIDUAL (document) | alias registered at `rust/crates/server/src/routes/rest_app/mod.rs:58`, handler `open_api.rs::metadata_route` | met on `14096433`: same two legs, 5 058 B document, identical refusal |

Verification legs for those two closures, all from `/tmp/parity/rest-routes-verify.sh` against the branch
build served on `NODE_PORT=3055` (`pid 1850`, `REBUILD_RC=0`): `FMT_CHECK_RC=0`, `TEST_RC=0` with
`running 25 tests`, `OPENAPI_PROBE_RC=0`, `CAPTURE_RC=0`, `KILLED=1850`. Non-vacuity of the registration
came from `/tmp/parity/rest-routes-flip.sh`, which renames both alias paths in `mod.rs`: `FLIP_RED_RC=101`
with `23 passed; 2 failed`, then `FLIP_GREEN_RC=0` with `25 passed` after restore, and
`git status --porcelain` clean for `mod.rs`. Before that flip the two tests could not fail from a
registration change, because the test app declared its own copy of the routes.

## What the alias work does *not* claim

The reference's authenticated OpenAPI legs are 894,909 B (`core`) and 76,935 B (`metadata`); the port will
serve its ~5 KB document on the alias. That size gap is the pre-existing `/open-api/core` divergence and it
follows authentication, not path — see the correction section in `MEASUREMENTS.md`. The two alias rows close
on *routing* only: before the change the authed alias leg fell through to the record dispatcher (400
`object 'open-api' not found. eg: companies`); after it, the alias answers the discovery document the public
path answers. Closing the size gap means emitting a Nest-scale document from
`routes/discovery/open_api.rs::base_schema`, which is a different slice.

## Reference-side corroboration captured 2026-12-03 (live, read-only)

| leg | result |
| --- | --- |
| authed `GET /rest/open-api/core` | 200, 894,909 B (declared `Content-Length` 894,909), `application/json; charset=utf-8`, `openapi` 3.1.1, keys `openapi, info, servers, components, security, externalDocs, paths, webhooks, tags` |
| authed `GET /open-api/core` | 200, same 894,909 B, same keys, **different sha256 prefix** (`5fb9694d…` vs `9dbadbfb…`) — one document size, not one stable byte stream, so the alias/core pair can only be compared on length and key set |
| authed `GET /rest/open-api/metadata` vs `/open-api/metadata` | both 200, 76,935 B, and the **same sha256 prefix `e0c25db2f2d55fd5`** — the metadata alias is provably the same handler as the public path |
| unauth `GET /rest/open-api/{core,metadata}` | 403, 92 B, chunked (no `Content-Length`), bare `application/json`, keys `statusCode, messages, error`, both aliases sha `c7d104c0a77c9bb8` |
| people/companies `totalCount` around the battery | 1 → 1 and 2 → 2, so nothing persisted |
