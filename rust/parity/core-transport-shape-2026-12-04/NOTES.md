# Core-plane response writer — coordinator probe and attribution

Tip: `3888794a` (batch AU fold of `feature/auth-transport-2` `fab6368e`,
`feature/meta-converge-2` `dea8e610`, `feature/ui-parity` `50716153`).
Ledger: **50 rows / 46 groups / 2 gaps**, block at `rust/UI_PARITY.md:6945`-`:7038`,
detail `rust/parity/backend/api-surface-diff-2026-12-04-dec54aa3-seeded.json`.

Reference `http://127.0.0.1:3001` was read only: every leg below is a refused-by-construction
document or a `SELECT`-shaped query, and `people.totalCount` was captured before and after the
series (`reference-core-writer-raw.txt`, `count_before` / `count_after`, both `1`).

## What the probe measured

| leg (core `/graphql`, valid bearer) | ref status | ref content-type | ref length/encoding | ref body |
| --- | --- | --- | --- | --- |
| `{ bogusZzz }` (root field) | 200 | `application/json; charset=utf-8` | `content-length: 163` | `errors` only |
| `query{ people(first:1){ edges { node { id bogusZzz } } } }` | 200 | `application/json` | `Transfer-Encoding: chunked` | `data` with `bogusZzz: null` |
| `query{ __typename people(first:1){ edges{ node{ id } } } }` | 200 | `application/json` | chunked | `errors` only, "cannot be executed as a single request" |
| `mutation{ createPerson { id } }` | 200 | `application/json` | chunked | `data:{createPerson:null}` + `Missing required argument: "data" (object)` |
| `mutation{ destroyPerson { id } }` | 200 | `application/json` | chunked | `data:{destroyPerson:null}` + `Missing required argument: "id" (UUID)` |

The split is by **writer, not by status and not by error class**: a refusal raised before execution
reaches the framework writer (charset, declared length), anything answered after execution starts
reaches the raw writer (bare subtype, chunked, no length) — including an errors-only answer. That is
the same rule already recorded for `/metadata` in
`rust/parity/metadata-errors-aa-2026-12-04/reference-raw-headers.txt` and in
`rust/UI_PARITY.md` §`Response envelope — writers, framing, entity tags, origin reflection`.

## Why the ledger prints the anchor it prints

The five `error-contentType` rows all print `rust/crates/server/src/metadata/api.rs:1005`, but
`totals.byFamily` puts them under `core/error/error-contentType` (5) with `metadata/error` at 0.
`error_field_anchor()` in `rust/tools/api-surface-diff.py` cites one file:line per kind, so the anchor
is not the writer. Attribution rule for every `error-*` family: read `surface` and `totals.byFamily`,
never `portFileLine`.

The writer for the core plane is `rust/crates/server/src/query/entry/graphql.rs:97`
(`SERIALISED_JSON = "application/json; charset=utf-8"`), applied by `error_response` `:464`,
`error_response_for_key` `:472`, and the response builders at `:516`/`:532`/`:553`/`:571`/`:633`/`:776`.
`TRANSPORT_JSON` (`:98`, bare) is reached only from the auth refusal at `:194`
(`transport_refusal_response` `:468`). `routes/json_charset.rs::json_content_charset` is layered over
`/metadata` only and exempts `/graphql*` at any status (`routes/json_charset.rs:84`, `:91`), which is
why the constant reaches the wire unchanged and the change is self-contained in `graphql.rs`.

The `data` rule is the second half of the same family: `error_response_with` `:495`-`:501` drops the
`data` key when every error is `GRAPHQL_VALIDATION_FAILED`/`GRAPHQL_PARSE_FAILED`, where the reference
carries `"data":{"destroyPerson":null}` for a missing argument on a root that exists.

## Open tasks dispatched from here

- 5 `error-contentType` rows + the `data`-alongside-errors rule → lane `83964a70-d53b-5136-a9bd-df25a137a99b`
  (`query/entry/graphql.rs` is its file; its `type-missing` work is folded as `9e2be93c`, an ancestor of
  this tip). Captures are expected to extend `rust/tools/measure-content-type-dispatch.py` rather than
  a new instrument.
- 6 `op-extra` rows and the 1 `framing` row → lane `9162a9af-e1bd-5528-abb8-df5b61a2a8ff`
  (`metadata/api/**`). For the framing leg: the reference's `/metadata` JSON-decode refusal is already
  measured (400, charset, `content-length: 122`, etag `W/"7a-/N2fvWWrahpz7QZkVEFOEuR+u4k"`), and
  `routes/mod.rs:45` is a mount line rather than a writer, so the seam is in the metadata entry. If the
  400 cannot carry the charset without a `routes/**` change, that re-scopes
  `every_other_json_leg_carries_the_utf8_charset` and comes back to the coordinator.
- 2 `error-envelope` measurement gaps at `rust/crates/server/src/metadata/api/errors.rs:9` (`expired-token:core`,
  `expired-token:metadata`, both `unproven`): need one token aged on both planes inside one run.
- 1 `introspection` row at `rust/crates/server/src/metadata/api/selection.rs:12697`.
- 35 `route-extra` rows (auth REST registrations with no reference counterpart) → lane
  `c63f9ed8-a2e7-58b5-aa44-1d75ce0f9cf0`. Post-fold anchors: `auth/account_tokens.rs:58`/`:60`/`:64`/
  `:68`/`:72`, `auth/routes.rs:21`-`:31`, `auth/two_factor.rs:1845`-`:1853`,
  `auth/workspace_lifecycle.rs:1577`-`:1581`, `auth/sso.rs:135`. The blockers are the port's own callers:
  `rust/tools/seed-parity-fixture.py:319`, `rust/tools/parity-compare.py:294`/`:511`,
  `rust/tools/email-flow-e2e.py:100`, `rust/tools/capture-event-bus-two-process.sh:95`,
  `rust/tools/user-shape-probe.py:56`/`:68`, `rust/tools/record-validation-live.py:129`/`:140`,
  `rust/tools/reference-command-menu-items-probe.py:81`, and
  `rust/crates/front-app/src/pages/onboarding.rs:76` (`VERIFY_EMAIL_REST_PATH`).

## Instrument note

The framing battery samples `POST /metadata` only, so `Transfer-Encoding: chunked` versus a declared
`content-length` on the core plane is not scored as a row of its own today — it is visible only inside
the `error-contentType` wire summaries above. No row was closed on arithmetic in this directory.
