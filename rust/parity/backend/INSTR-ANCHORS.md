# instr-anchors — error-envelope anchor + expired-token probe rework (2026-12-03)

Instrument: `rust/tools/api-surface-diff.py`. Branch `feature/instr-anchors`, off `main`.
This file records the live two-sided evidence behind two ledger blind spots and the
before/after the changed instrument produces. No reference row was written (write-guard
`referenceBefore=referenceAfter=portBefore=portAfter=1`).

## What the instrument now measures

Two error-envelope fields the differ never compared, plus the anchor resolution behind them.

| Field | Before | After | Anchor (portFileLine) | Port source text |
|-------|--------|---------|-----------------------|------------------|
| `hasLocations` | not captured | measured per side | `metadata/api/errors.rs:175` | `payload.insert("locations".to_string(), Value::clone(locations));` |
| `contentType` | not captured | measured per side | `metadata/api.rs:949` | `fn graphql_json_response(status: StatusCode, headers: &HeaderMap, payload: Value)` |

Other error anchors used unchanged: `error_envelope = metadata/api/errors.rs:160`
(`pub fn to_json`), `error_codes = metadata/api/errors.rs:9`
(`pub const GRAPHQL_VALIDATION_FAILED`), `validator = metadata/api/selection.rs:11912`
(`fn validate_selection`), `status_gate = metadata/api/selection.rs:12594`
(`fn response_status`).

## #232 — anchors resolve on measured fields, never a silent fallback

`envelope()` now returns `contentType` (from a new `post_ct()` that reads the response
header), `hasLocations` (`"locations" in first`) and the raw `locations` value. `line_for()`
maps `error-hasLocations → ANCHORS["error_locations"]` and `error-contentType →
ANCHORS["content_type"]` instead of dropping unknown error fields onto the generic envelope
writer. `build_index()` ends with a loud guard: if any critical anchor
(`registry, unknown_root, validator, status_gate, error_envelope, error_codes,
error_locations, content_type, core_sdl`) resolves to a `:0` line it raises `SystemExit`
naming the anchor, so a run can no longer cite a line that does not exist.

Proof the guard and the field measurement are live (not decorative), each a deliberate
break on a throwaway copy of the instrument:

- broken `error_locations` needle → `differ anchors unresolved, refusing to cite a missing
  line: error_locations`, `FLIP1_RC=1`.
- `hasLocations` stubbed to `False` → `FAIL fidelity: envelope does not measure whether the
  first error carries locations, so the locations blind spot stays invisible`, `FLIP2_RC=1`.
- expired verifier loosened to any `UNAUTHENTICATED` → `FAIL fidelity: the expired verifier
  accepts a non-expiry rejection ...`, `FLIP3_RC=1`.

### Live capture — the locations divergence #232 was blind to

`/metadata` query `{ objects(paging:{first:1}){ edges{ node{ bogusZzz } } } }` (both sides,
HTTP 200):

```
REFERENCE  content-type application/json; charset=utf-8  code GRAPHQL_VALIDATION_FAILED
           extensions keys ['code']        locations [{'line': 1, 'column': 43}]   ← present
PORT       content-type application/json; charset=utf-8  code GRAPHQL_VALIDATION_FAILED
           extensions keys ['code']        locations null                            ← absent
```

Same code, same framing, same extensions key-set — so the old differ scored this case as
agreement. The reference attaches `locations`; the port's `GraphQlError` does not. Reading
that measured field is what turns the agreement into a row, and `errors.rs:175` is the line
that would attach it. Across the battery this is the source of the **17 `error-hasLocations`
rows** (metadata validation, union-unknown-type/real-member, chart-data, page-layout cases).

### Live capture — the content-type divergence

`/metadata` auth-layer error (expired token), HTTP 200:

```
REFERENCE  content-type application/json                  ← bare raw writer
PORT       content-type application/json; charset=utf-8   ← axum Json writer (graphql_json_response)
```

This is the **8 `error-contentType` rows**: 3 on metadata (`malformed-bearer`,
`expired-token`, `wrong-token-type`) and 5 on core (`unknown-field-under-connection-node`,
`missing-required-argument`, `typename-alongside-root-field`, `page-layout-create-bad-payload`,
`page-layout-destroy-bad-payload`). `missing-token:metadata` does NOT diverge: there both
sides answer the same content-type, so no row is emitted — the divergence is specific to the
auth-layer paths where the reference uses its bare writer.

## #219 — the expired-token probe genuinely reaches expiry on both sides

`mint_expired_token()` previously set `sub/workspaceId/userId` all to the workspace id with a
fixed `exp = now-3600`. It now decodes the live `PORT_TOKEN_FILE` token and mirrors its real
claims (`sub`, `userId`, `userWorkspaceId`, `authProvider`, `workspaceId`, `type ACCESS`),
signs HS256 with `hex(sha256(APP_SECRET + workspaceId + "ACCESS"))` (the port's legacy
verification key — the port checks signature then `exp`, so an aged token reaches the expiry
branch), and sets `exp`/`nbf` to `iat - lifetime` so the only reason for rejection is
expiration.

The battery now proves the leg instead of assuming it: for each plane it records
`referenceTokenExpired`, `portTokenExpired`, `referenceReachedExpiry`, `portReachedExpiry`
and the measured `code`/`subCode`/`contentType`/`hasLocations` per side into
`coverage.errorBattery.expiredProof`. If either side does not reach the expiry rejection the
case is filed as a `measurement gap` row (unproven), not parity.

### Live capture — expiredProof (from `api-surface-diff-2026-12-03-instr-anchors.json`)

```
metadata  refTokExp=True portTokExp=True  refReached=True portReached=True
  reference  code=UNAUTHENTICATED subCode=UNAUTHENTICATED http=200 hasLocations=False
             contentType=application/json                 message=Token has expired.
  port       code=UNAUTHENTICATED subCode=UNAUTHENTICATED http=200 hasLocations=False
             contentType=application/json; charset=utf-8   message=Token has expired.
core      refTokExp=True portTokExp=True  refReached=True portReached=True
  reference  code=UNAUTHENTICATED subCode=UNAUTHENTICATED http=200 hasLocations=False
             contentType=application/json                 message=Token has expired.
  port       code=UNAUTHENTICATED subCode=UNAUTHENTICATED http=200 hasLocations=False
             contentType=application/json                 message=Token has expired.
```

Both sides now reach the same UNAUTHENTICATED / "Token has expired." verdict. On core the
whole envelope matches (0 rows); on metadata only the content-type framing differs (1 row).
The reference cannot be forged with the port's HS256 key — over core the reference answers a
forged token with "Token invalid." (a different UNAUTHENTICATED message) — so the expired leg
uses the reference's own genuinely-expired `REF_CREDS_FILE.accessToken` (decoded
`exp < now`), verified before the rows are trusted.

## Before / after on the same environment

Both runs use the same live port on `127.0.0.1:3066` (workspace `225e7928…`, fresh minted
token), the same reference on `127.0.0.1:3001`, `SYNC_UI_PARITY` not run (the tree
`rust/UI_PARITY.md` was not written).

| Measure | before (unmodified) | after (this branch) |
|---------|---------------------|---------------------|
| total rows | 75 | 103 |
| groups | 56 | 59 |
| measurement gaps | 0 | 0 |
| error-battery rows | 16 (all metadata) | 41 (36 metadata + 5 core) |
| error rows by kind | code2 extKeys4 hasData2 message4 subCode2 uFM2 | same 16 + contentType8 hasLocations17 |
| `expiredProof` recorded | none | both planes, both sides |

- The **16 original metadata/error rows did not change**: 0 removed, same 16 kinds and
  counts. They are union-probe divergences (reference rejects, port accepts) and
  page-layout NOT_FOUND subCode/key differences — none of them were the locations or
  content-type gaps.
- The expired leg in this environment's unmodified baseline emitted **0 rows** (the stored
  reference token was already genuinely expired, so both sides agreed on every field the old
  differ compared). After the fix the same case emits the single real divergence — the
  metadata `contentType` row — and the core case stays at measured parity. The brief's "11
  expired-token rows" were an artifact of a baseline whose reference token was not on the
  expiry path (a valid or non-expiry token makes content fields differ against the port); the
  fix makes that leg verified, so the count is stable rather than dependent on token state.

## What is NOT claimed

- The `contentType` and `hasLocations` rows describe a measured wire difference on the error
  path; the port-side product fix (attach `locations` on `/metadata` validation errors, emit
  bare `application/json` on the metadata auth-layer) is out of scope for this instrument
  branch and is left to the error-contract / framing lanes.
- Header order and content-length framing on the metadata plane remain the known
  50/55-unfixable facts referenced in the response-envelope notes; this change adds a
  comparison field, it does not resolve framing.
- 3 extra `rest-framing` rows appear in the after total. They come from the framing leg's own
  path sampling between the two runs; none of the functions this branch edits feed that leg,
  so they are run variance, not an effect of #232/#219.
