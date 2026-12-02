# REST metadata plane — contract ledger (2026-12-03)

Lane branch `feature/rest-metadata-crud`, base `731d2cdb`.
Evidence tier used here: **live capture > upstream controller source > OpenAPI document**.
Where the three disagree the disagreement is recorded, not resolved silently.

## Artifacts

| file | what |
| --- | --- |
| `open-api-metadata.json` | `GET /open-api/metadata` on `127.0.0.1:3001` with no credentials |
| `open-api-metadata-authenticated.json` | `GET /rest/open-api/metadata` with a live token (76,935 B, `servers[0].url = http://localhost:3001/rest/metadata`) |
| `openapi-schema-extract.txt` | 66 operations with status codes + 67 component schemas |
| `response-dto-order.txt` | reference DTO key order per entity |
| `captures/` | 26 read-only captures: collections, items, item-missings, nested key orders, `_probes.txt` (reference) and `_port-probes.txt` (port) |
| `reference/` | 13-entity read capture of the reference through `capture-rest-metadata-port.py` against `127.0.0.1:3001` |
| `port/` | the same 13-entity read capture against the lane server on `127.0.0.1:3110` (fixture DB, probe rows removed) |
| `dto-diff.txt` | `diff-rest-metadata-captures.py` output: **surfaces compared 20, key-order deltas 0** |
| `registration-patch.txt` | the `routes/mod.rs` mount, paste-ready |

The brief's premise that `GET /open-api/metadata` is the contract is **wrong**: unauthenticated
that route documents only itself (5 KB, one path). The real document requires a token and lives at
`/rest/open-api/metadata`. Both legs are saved.

## Route table (reference, measured + controller-confirmed)

13 metadata controllers, each `@Controller('<rest>/metadata/<name>')` except `webhooks` and
`apiKeys`, which are `@Controller(['<rest>/webhooks', '<rest>/metadata/webhooks'])` and the
apiKeys equivalent.

| path | methods | upstream status |
| --- | --- | --- |
| `/rest/metadata/objects` | GET, POST | 200, 201 |
| `/rest/metadata/objects/{id}` | GET, PATCH, PUT, DELETE | 200 |
| `/rest/metadata/fields` | GET, POST | 200, 201 |
| `/rest/metadata/fields/{id}` | GET, PATCH, PUT, DELETE | 200 |
| `/rest/metadata/views` | GET, POST | 200, 201 |
| `/rest/metadata/views/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/viewFields` | GET, POST | 200, 201 |
| `/rest/metadata/viewFields/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/viewFilters` | GET, POST | 200, 201 |
| `/rest/metadata/viewFilters/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/viewFilterGroups` | GET, POST | 200, 201 |
| `/rest/metadata/viewFilterGroups/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/viewGroups` | GET, POST | 200, 201 |
| `/rest/metadata/viewGroups/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/viewSorts` | GET, POST | 200, 201 |
| `/rest/metadata/viewSorts/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/pageLayouts` | GET, POST | 200, 201 |
| `/rest/metadata/pageLayouts/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/pageLayoutTabs` | GET, POST | 200, 201 |
| `/rest/metadata/pageLayoutTabs/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/pageLayoutWidgets` | GET, POST | 200, 201 |
| `/rest/metadata/pageLayoutWidgets/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/webhooks`, `/rest/webhooks` | GET, POST | 200, 201 |
| `/rest/metadata/webhooks/{id}`, `/rest/webhooks/{id}` | GET, PATCH, DELETE | 200 |
| `/rest/metadata/apiKeys`, `/rest/apiKeys` | GET, POST | 200, 201 |
| `/rest/metadata/apiKeys/{id}`, `/rest/apiKeys/{id}` | GET, PATCH, DELETE | 200 |

`PUT` exists on the item route of **objects and fields only** (`@Put(':id')` in
`object-metadata.controller.ts`, `field-metadata.controller.ts`). No `@HttpCode` appears in any of
the 13 controllers, so POST keeps the Nest default 201 and every other success is 200.

## Envelope shapes (live captures)

| family | collection body | item body |
| --- | --- | --- |
| objects, fields | `{"data":{"objects":[..]},"pageInfo":{..},"totalCount":n}` | `{"data":{"object":{..}}}` |
| views | `{"pageInfo":{..},"totalCount":n,"data":[..]}` (key order measured) | bare entity |
| all other metadata entities | `{"data":[..],"pageInfo":{..},"totalCount":n}` | bare entity |
| webhooks, apiKeys on `/rest/<name>` (no `metadata` prefix) | **bare array** | bare entity |

`isMetadataRestRequest` in the reference is literally
`request.originalUrl.startsWith('/rest/metadata/')`, so the envelope depends on the mount, not the
entity — `rest_metadata/mod.rs` threads `enveloped` from the path prefix.

## Error bodies (live captures)

| case | status | body |
| --- | --- | --- |
| credential-less, any declared metadata route | 403 | `{"statusCode":403,"error":"FORBIDDEN_EXCEPTION","messages":["Missing authentication token"]}` |
| missing object id | 404 | `{"statusCode":404,"error":"Error","messages":["Object metadata not found"],"code":"OBJECT_METADATA_NOT_FOUND"}` |
| missing field id | 404 | same with `Field metadata not found` / `FIELD_METADATA_NOT_FOUND` |
| missing view id | 404 | `messages:["View (id: <uuid>) not found"]`, `code:"VIEW_NOT_FOUND"` |
| missing webhook / api key id | 200 | empty body (no JSON) |
| `pageLayoutTabs` without `pageLayoutId` | 400 | `{"statusCode":400,"error":"Error","messages":["Page layout ID is required"],"code":"INVALID_PAGE_LAYOUT_TAB_DATA"}` |
| `pageLayoutWidgets` without `pageLayoutTabId` | 400 | same shape, `INVALID_PAGE_LAYOUT_WIDGET_DATA` |
| verb the metadata router does not declare, collection path | 400 | `{"statusCode":400,"error":"BadRequestException","messages":["'<name>' is not a valid UUID"]}` |
| verb the metadata router does not declare, item path | 400 | `{"statusCode":400,"error":"BadRequestException","messages":["Query path '/rest/metadata/<name>/<id>' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies"]}` |
| verb the record plane does not declare (TRACE) | 404 | `{"message":"Cannot TRACE <path>","error":"Not Found","statusCode":404}` |
| non-UUID id on objects/fields item (`ParseUUIDPipe`) | 400 | `BadRequestException`, `"'<value>' is not a valid UUID"` |

## Unknown tails under `/rest/metadata`

The reference has no metadata module owning these paths, so they fall into the **record** plane, whose
parser runs before body parsing (`engine/api/rest/input-request-parsers/path-parser-utils/parse-core-path.utils.ts:20-70`).
Order, measured on both sides:

1. more than 2 segments after `/rest/` (3 allowed only for `PATCH …/restore`) →
   `Query path '<path>' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies`
2. otherwise, when a second segment exists, it is read as the record id and must satisfy
   twenty-shared's `isValidUuid` (`[1-5]` version, `[89ab]` variant) → `'<value>' is not a valid UUID`
3. otherwise the object lookup in `engine/api/rest/core/handlers/rest-api-base.handler.ts:247-255`
   answers `object 'metadata' not found. eg: companies`

All three at **400** with `{"statusCode":400,"error":"BadRequestException","messages":[…]}` — no `code`
key. The lane replicates this inside `record_path_verdict` (`crates/server/src/rest_metadata/mod.rs:165`)
behind a `METADATA_PREFIX{*tail}` catch-all, so the record router never has to change. Port bodies are in
`captures/_port-probes.txt`, reference bodies in `captures/_probes.txt:1-2`. Guards run first: an
anonymous request still gets the 403 and an undeclared verb (TRACE) the 404
`{"message":"Cannot TRACE <path>","error":"Not Found","statusCode":404}`, both measured on each side.

## Delete bodies (upstream controller return types, port-verified live)

| family | upstream return | REST body on 200 |
| --- | --- | --- |
| objects, fields | `fromFlat…Dto` then legacy/new-format branch | the entity payload |
| views, viewFields, viewFilters, viewFilterGroups, viewGroups, viewSorts | `Promise<{success: boolean}>` | `{"success":true}` |
| pageLayouts, pageLayoutTabs, pageLayoutWidgets | `Promise<boolean>` from `service.destroy` | `true` |
| webhooks | `return true` | `true` |
| apiKeys | `Promise<ApiKeyEntity \| null>` from `revoke` | the entity |

Measured on the lane: create then delete a page layout answers `200 true` and the collection count
returns to 0. The OpenAPI document types every delete as `{id}`, which is the **GraphQL** selection, not
the controller return; the controllers win here (evidence tier above).

## Pagination

`components.parameters` for every metadata list operation is exactly
`limit` (integer, min 0, max 200, default 60), `starting_after`, `ending_before`.

* objects/fields go through `paginateByIdCursor` — SQL `ORDER BY id DESC` forward, `ASC` backward,
  `id < after` / `id > before`, `take(limit+1)` → `rest_metadata/page.rs::PageOrder::IdDescending`.
* every other entity goes through `paginateMetadataRestItems` — cursor is the position of the id
  inside the domain-ordered list; a cursor that is not present yields an **empty page** with the
  full `totalCount`; backward reads the reversed prefix → `PageOrder::Identity`.
* cursors are raw UUID strings, not base64.
* both cursors together → 400 `'starting_after' and 'ending_before' cannot be used together.`
* a non-UUID cursor → 400 `Invalid cursor: <value>`.
* `limit=1.5` → 400 `limit '1.5' is invalid. Should be an integer`; `limit>200` clamps to 200.

## Entity-specific query arguments (controller `@Query`, absent from the document)

| entity | argument | required |
| --- | --- | --- |
| views | `objectMetadataId` | no |
| viewFields, viewFieldGroups | `viewId` | yes in the port, optional in the reference |
| viewFilters, viewFilterGroups, viewGroups, viewSorts | `viewId` | no |
| pageLayouts | `objectMetadataId`, `pageLayoutType` | no |
| pageLayoutTabs | `pageLayoutId` | yes |
| pageLayoutWidgets | `pageLayoutTabId` | yes |
| objects, fields, webhooks, apiKeys | none | — |

## Mutation argument shapes (port-side, `metadata/api` handlers)

| family | update arguments | delete arguments | create arguments |
| --- | --- | --- | --- |
| objects, fields | `input:{id, update}` | `input:{id}` | `input:<body>` |
| views, viewFields, viewFilters, viewFilterGroups, viewGroups, viewSorts | `input:{id, update}` (`merged_update` accepts both shapes) | `input:{id}` | `input:<body>` |
| pageLayouts, pageLayoutTabs, pageLayoutWidgets | top-level `id` + `input:<body>` | top-level `id` | `input:<body>` |
| webhooks | `input:{id, update}` | top-level `id` | `input:<body>` |
| apiKeys | direct `core."apiKey"` UPDATE | `UPDATE ... revokedAt = now()` | `create_api_key` + `core."roleTarget"` |

## Open work

1. **Value parity is unproven.** The reference is read-only, so no POST/PATCH/PUT/DELETE was ever
   sent to it. The write bodies (`create_body`/`update_body`/`delete_body` in
   `crates/server/src/rest_metadata/mod.rs`) come from the OpenAPI `201`/`200` status codes and the
   controller `return` types, not from a capture.
2. **DTO key sets are wider than the port's resolvers.** Measured key order was transcribed into
   `crates/server/src/rest_metadata/entities.rs`, but the port's metadata DTOs do not produce every
   reference key, so those keys answer `null`. Counted per entity in the ledger below.
3. **`PUT` bodies are unproven.** The reference answered 500
   `Cannot read properties of undefined (reading 'nameSingular')` for `PUT /rest/metadata/objects/<id>`
   with an empty body and 400 `METADATA_VALIDATION_ERROR` for the same call on `fields`
   (`captures/_probes.txt:3-4`). The port routes PUT to the same `updateOne{Object,Field}` root as
   PATCH; the exact PUT-vs-PATCH body semantics could not be measured without writing.
4. **`viewFields` without `viewId`.** The reference lists all rows (160 captured); the port's
   `getViewFields` requires `viewId`, so `collect` fans the query out over `getViews`
   (`crates/server/src/rest_metadata/mod.rs`, `list_items`/`view_ids`). Cost: one dispatch per view.
5. **Record-plane validation order outside the metadata prefix.** Inside `/rest/metadata` the order is
   now replicated (see *Unknown tails*), measured on both sides. The record plane itself still checks
   object existence first (`crates/server/src/query/entry/rest.rs:447` before `:455` and `:642`), so
   `GET /rest/companies/bogus`-class paths keep their own wording. That row stays with the
   record-plane validation lane; the only reference behaviour not replicated in the tail is the
   `Did you mean '<namePlural>'?` hint for a singular object name
   (`rest-api-base.handler.ts:239-251`), which needs the flat object maps and has not been measured.
6. **`workspaceId` values.** The reference populates `workspaceId` on the metadata DTOs; the port
   answers `null` on the same rows (key order identical, value differs). That lives in
   `crates/server/src/metadata/api`, which this lane must not re-implement — recorded, not fixed here.
7. **Row-level DTO comparison is vacuous where the reference had no rows.** `viewFilters`,
   `viewFilterGroups`, `viewGroups`, `viewSorts`, `webhooks`, `apiKeys` compare at 0 rows on both
   sides, so only their envelopes are proven. `pageLayouts`, `pageLayoutTabs` and `pageLayoutWidgets`
   were compared with rows created through the lane's own POST routes on the port DB and deleted again
   (counts back to 0) — that is what lifts the count to 20 compared surfaces.
8. **`PUT` on a declared entity.** Only `objects`/`fields` declare PUT; the reference answers for an
   absent id could not be captured because the reference leg is read-only.
9. **Out of scope for this artifact.** `/rest/sdk-client/*`, `/rest/open-api/metadata`,
   `/rest/ai/*`, `/rest/front-components/*` and the `/rest/dashboards` duplicate pair remain
   reference-only.
10. **HEAD** is normalised to GET in `metadata_route` (hyper drops the response body); the reference
   answers HEAD through Express's GET routes. Not measured.

## Verification (lane, this tip)

* `cargo fmt --all --check` exit 0
* `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` exit 0
* `cargo test -j 2 -p nudge-server --bins rest_metadata::` →
  `test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 1648 filtered out`
* port leg (`port/_index.json`): `objects` 200 / 473,931 B, `fields` 200 / 43,610 B,
  `views` 200 / 149,114 B, `viewFields` 200 / 42,699 B (the fan-out), every other collection 200 /
  119 B with 0 rows, `webhooks`/`apiKeys` item-miss 200 / 0 B
* differ: `surfaces compared: 20, key-order deltas: 0`
