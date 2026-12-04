# framing-281 — the 3 open `framing` rows, captured two-sided, and who owns each

Captured live on tip `96b01509` against the reference (`127.0.0.1:3001` with the workspace
`Host:` header — Python's resolver cannot answer `*.localhost`, curl's can, so a capture that uses
the bare hostname gets `Errno 8` and looks like an outage) and this worktree's own build on `:3061`
/ `:3062`. No build was run for this: the volume dropped to **1,181,760 KiB** free at
`2026-12-04T08:25:49Z`, under the 8,000,000 KiB floor in the brief, so pins and the re-measure are
not in this directory. What is here is the measurement and the attribution.

## The request shape is the finding

`framing_headers` (`rust/tools/api-surface-diff.py:5847`) sends **only `Origin` and
`Authorization`** — no `Content-Type`, no `Accept` — and `framing_probe` (`:154`, body rule at
`:163`) posts the two-byte object `{}`. The reference's answer depends on that:

| leg | differ shape (no content-type) | content-typed shape |
| --- | --- | --- |
| `POST /graphql {}` | 400, **111 B**, `{"errors":[{"message":"Unexpected parameter \"{}\" in the request body.","extensions":{"code":"BAD_REQUEST"}}]}` | 400, **195 B**, `POST body sent invalid JSON.` + `originalError{name:SyntaxError,…}` |
| `POST /metadata {}` | 400, **111 B**, same | 400, **195 B**, same |

`capture-281-differ-shaped.json` is the ledger's shape; `capture-281.json` is the content-typed one.
Any fix that reproduces only the second shape will not clear the row.

## The three rows, measured on both sides

| row | reference | port | deltas |
| --- | --- | --- | --- |
| `framing:GET /graphql` | 200, 89 B, `allow: GET, POST`, `{"errors":[{"message":"Must provide query string.","extensions":{"code":"BAD_REQUEST"}}]}` | 200, 103 B, no `allow`, same message with `"code":"GRAPHQL_VALIDATION_FAILED"` | header name `allow` ref-only; `extensions.code`; body 89 vs 103 |
| `framing:POST /graphql` | 400, 111 B, `Unexpected parameter "{}" in the request body.` / `BAD_REQUEST` | 200, 103 B, `Must provide query string.` / `GRAPHQL_VALIDATION_FAILED` | status class; message; code |
| `framing:POST /metadata` | 400, 111 B, identical to the POST /graphql answer | 200, 103 B, identical to the port's POST /graphql answer | same three axes |

Control legs in the same capture, so the rows above are not artifacts of the request:
`OPTIONS /graphql` 204/0 B both sides; **`GET /metadata` 200/89 B with `allow: GET, POST` on BOTH
sides** — the port already emits exactly the reference's shape on the metadata plane;
`PUT /graphql {}` ref 405/107 B + `allow: GET, POST` (`GraphQL only supports GET and POST requests.`)
vs port 200/103 B.

## Attribution — all three are decided in files I do not own

The mount is mine and it is not where these decisions live:
`rust/crates/server/src/routes/mod.rs:47-51` builds `/graphql` from
`crate::query::entry::graphql::router()` and `:61` nests `/metadata` under
`crate::metadata::api::router()`.

| need | site that decides it | owner |
| --- | --- | --- |
| `extensions.code: "BAD_REQUEST"` for a bodiless GET instead of `GRAPHQL_VALIDATION_FAILED` — and the 89-vs-103 byte body that follows from it | `rust/crates/server/src/metadata/api/graphql.rs:261` and `:289` (`GraphQlError::validation("Must provide query string.")`), reached through `rust/crates/server/src/query/entry/graphql.rs:127` / `:155` | `metadata/api/**` = meta-converge; `query/entry/graphql.rs` = core-introspection |
| the reference's working precedent for that shape, already port-side | `rust/crates/server/src/metadata/api.rs:125` emits `"Must provide query string."` with code `BAD_REQUEST`; `GET /metadata` agrees byte-for-byte today | meta-converge |
| `allow: GET, POST` on the `/graphql` plane | the metadata plane already sets it (`GET, POST` appears in `rust/crates/server/src/metadata/api.rs`); the `/graphql` router never does | meta-converge has the pattern; emitting it for `/graphql` is `query/entry/graphql.rs` (core-introspection) — I could add it at the nest, but that alone moves **zero** rows, since the same row also diverges on the body |
| `Unexpected parameter "{}" in the request body.` + 400 for a content-type-less POST | the GraphQL body parser behind both planes: `query/entry/graphql.rs` (core-introspection) and `metadata/api.rs` (meta-converge) | neither is mine |

So I am reporting rather than editing, per the brief. The cheapest correct fix is the one the
metadata plane already demonstrates: make the core `/graphql` entry answer the way
`metadata/api.rs:125` does.

## One of my own pins has a false premise

`rust/crates/server/src/routes/mod.rs` asserts `response.headers().get(ALLOW).is_none()` at `:247`,
`:272` and `:388`, and the `:247` message reads *"carries no method declaration, as the reference
plane does not"*. This capture says the reference plane **does**: `GET /graphql` and `PUT /graphql`
both carry `allow: GET, POST`. The assertions themselves are true about Axum's `any()` router — they
run on a synthetic router (`:208-218`), not against the reference — so nothing is wrong with the
port-side behaviour they check, but the justification baked into the message is falsified, and it is
the reason this row has survived two batches. I have **not** touched it: editing a pin's text needs
a red/green pair, which needs a build, which the disk floor forbids. It belongs to whoever takes the
`allow` half of this row.

## Incident: my own control leg wrote a row to the port instance

`ctrl:POST /rest/companies` (added as a neutral control, not part of the ledger's sample) answered
**201, 773 B** on the port with `{"data":{"createCompany":{…,"id":"d7cb79ab-9eeb-4abd-a5b9-76f589c1c1ac",
"name":""}}}` — an empty-body REST POST creates a record. The reference answered 400 (`Object company
doesn't have any "{}" field.`) and wrote nothing, so the reference stayed read-only as required.

Cleanup, measured rather than asserted, against `nudge_ui_parity` schema
`workspace_2190d9uoeg8tjf8kgv258ik1y` (resolved from `core.workspace."databaseSchema"` for workspace
`225e7928-607e-438c-b6c2-950a7b675206`):

```
before_all=3  before_live=3
deleted_returning=d7cb79ab-9eeb-4abd-a5b9-76f589c1c1acDELETE 1     # predicate: id = … and coalesce(name,'') = ''
after_all=2   after_live=2
```

A soft delete would not have restored the census (`destroyCompany` only sets `deletedAt`), so this
was a hard delete of that one id, guarded so it could only match the unnamed row I had just created.
Worth a separate task, and not mine to fold unasked: **a bodiless REST POST creates a record on the
port and 400s on the reference** — that is a real behavioural gap the framing leg does not currently
score because `/rest/companies` is the dispatch control path.

## Do not duplicate: core-introspection already carries the `/graphql` half

Checked against their pushed branch tip `cc5ca006` (`origin/feature/core-introspection`, **not an
ancestor of main** as of `2026-12-04T08:30:10Z`), reading their `query/entry/graphql.rs` blob:

| need from my table above | their line |
| --- | --- |
| `allow` on the `/graphql` plane | `:11 use axum::http::header::ALLOW`, `:47 use crate::metadata::api::METADATA_ALLOW_METHODS`, emitted at `:517`, `:533`, `:572` |
| `extensions.code: "BAD_REQUEST"` for `Must provide query string.` | `:536` |
| `Unexpected parameter "{}" in the request body.` + 400 for the content-type-less POST | `:556`, with a byte-exact pin at `:12298` |
| 405 + allowance for a refused verb | `method_refusal_response` at `:512-524` |

So rows 1 and 2 (`framing:GET /graphql`, `framing:POST /graphql`) are **theirs and already coded,
awaiting a fold** — my capture adds only the reference-side confirmation they need, plus the shape
warning above (a content-typed POST produces a *different* 195-byte message, so a capture must use
`framing_headers`' shape to be comparable to the ledger). Row 3 (`framing:POST /metadata`) stays with
meta-converge at `metadata/api.rs`; their comment at `:549` says that leg carries no allowance because
the reference never reaches its handler, which my `POST /metadata` legs agree with (the reference's
111-byte answer carries no `allow`).

Nothing here is a reason for me to edit `query/entry/graphql.rs` or `metadata/api/**`.

## Re-measured against the published tip, and what my own middleware does to their fix

Read out of the generated block in `rust/UI_PARITY.md` at `43ef3131` (markers at `:6475`/`:6570`,
measure label `2026-12-04-a8efc280-seeded`, header at `:6481` reads **62 rows / 48 groups**):

| group | rows field on the published tip | row text |
| --- | --- | --- |
| `rest-framing` / `framing` | **3**, still open | `http 200 ct=application/json; charset=utf-8 len=89/89 te=- n` vs `… len=103/103 te=-`, anchored `rust/crates/server/src/routes/mod.rs:45` |
| `rest` / `route-missing` | **1**, still open | `reference declares /rest/dashboards/{}/duplicate (src/module` vs `port answers http 400 via handler http 400: {"statusCode":40`, same anchor |

The 89-vs-103 byte pair in the published row text is exactly the `framing:GET /graphql` pair in
`capture-281-differ-shaped.json`, so the capture and the ledger describe the same divergence. The
`routes/mod.rs:45` anchor is the differ naming the mount, not a defect site: `:45` is
`pub fn router(state: AppState) -> Router`.

Why the port accepts a verb the reference refuses, at source level on `43ef3131`:
`rust/crates/server/src/query/entry/graphql.rs:97-98` is

```rust
pub fn router() -> Router<AppState> {
    Router::new().route("/", any(graphql_any_endpoint))
}
```

so there is no method guard and no `allow` emission anywhere in that file (a grep for
`METHOD_NOT_ALLOWED` / `header::ALLOW` returns nothing there, while `metadata/api.rs:125` and
`:136` carry both reference-shaped writers). Their `cc5ca006` keeps `any(graphql_any_endpoint)` at
`:106` and moves the refusal into the handler (`method_refusal_response`), which is the right shape.

One cross-file check I owed myself because the middleware is mine: a handler-level 405 will **not**
be rewritten into the singular `Cannot {METHOD} {path}` envelope.
`answered_without_a_body` at `rust/crates/server/src/routes/mod.rs:127-131` requires
`METHOD_NOT_ALLOWED` **and** no `CONTENT_TYPE` **and** an exact-zero body, and the reference's own
`PUT /graphql` refusal is 405 / 107 B / `application/json; charset=utf-8` + `allow: GET, POST`. A
fix that copies that frame therefore passes my middleware untouched, and `is_405` legs stay theirs.
No coordination needed from `routes/**`.

## Blocked, with the exact unblock

```sh
# needs ≥ 8,000,000 KiB free on /System/Volumes/Data
cd .worktrees/rest-dispatch-2 && sh rust/tools/measure-batch-ledger.sh
```

`measure-batch-ledger.sh` will refuse this binary even with `SKIP_BUILD=1`: the merge of `43ef3131`
rewrote `.rs` mtimes newer than `/tmp/nudge-target-rest-dispatch-2/debug/nudge-server` (built
`2026-12-04 15:06` local), so `GUARD=depinfo` reads `newer_than_bin>0` → `BIN_STALE=1` exit 1. That
guard is correct and must not be bypassed.
