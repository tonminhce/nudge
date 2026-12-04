# Per-case framing pair for the five `error-contentType` rows

Two independent measurements of the same five ledger cases.

1. **Wire** -- `rust/tools/measure-content-type-dispatch.py --writer-battery` against reference `http://127.0.0.1:3001` and the port `http://127.0.0.1:3093` (`final-writer-battery.json`, readOnly=True, legs=48 matching=38 diverging=10).
2. **In-process** -- `every_core_writer_case_carries_the_framing_that_writer_owns` in `rust/crates/server/src/query/entry/graphql.rs`, which nests the real core router under `/graphql` and applies `json_content_charset`, `json_entity_tag` and `json_body_framing` in the order `routes/mod.rs:62`-`:93` does. The `pin-framing-pair-probe.log` columns come from running that test with a temporary per-leg `println!` (removed before the commit, so the shipped test asserts without printing); `test result: ok. 1 passed; 0 failed`.

## The five cases

| case | reference (wire) | port (wire, after the split) | port (in-process pin) |
| --- | --- | --- | --- |
| `unknown-field-under-connection-node` | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | bare / cl=- / etag=no / exact-size=None |
| `missing-required-argument` | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | bare / cl=- / etag=no / exact-size=None |
| `typename-alongside-root-field` | 200 / ct=bare / cl=- / te=chunked / etag=no / data=False | 200 / ct=bare / cl=- / te=chunked / etag=no / data=False | bare / cl=- / etag=no / exact-size=None |
| `page-layout-create-bad-payload` | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | bare / cl=- / etag=no / exact-size=None |
| `page-layout-destroy-bad-payload` | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | 200 / ct=bare / cl=- / te=chunked / etag=no / data=True | bare / cl=- / etag=no / exact-size=None |

Every bare leg gives up its exact size in-process, which is what makes the transport chunk it on the wire, and carries no `content-length` because `json_body_framing` removes it. The wire columns carry `te=chunked` and `cl=-` for the same legs.

## Controls in the same pin (framework writer)

| case | reference (wire) | port (wire) | port (in-process pin) |
| --- | --- | --- | --- |
| `control-root-level-refusal` | 200 / ct=charset / cl=167 / te=- / etag=no / data=False | 200 / ct=charset / cl=167 / te=- / etag=no / data=False | charset / cl=167 / etag=no / exact-size=Some(167) |
| `control-meta-field-answer` | 200 / ct=charset / cl=31 / te=- / etag=no / data=True | 200 / ct=charset / cl=31 / te=- / etag=no / data=True | charset / cl=31 / etag=no / exact-size=Some(31) |

`control-meta-field-answer` is the leg the execution-phase rule gets wrong: it is served with `{"data":{"__typename":"Query"}}`, so execution ran, and the reference still answers it with the charset writer and a declared length. A rule keyed on "execution started" would move this leg to bare and break the agreement measured in `after-legs.md`.

## Entity tags

- reference bare legs: 20, of which carrying a `content-length`: 0
- reference charset legs: 26, of which carrying a `content-length`: 26
- legs carrying an entity tag: reference ['bad-json-body'], port none
- in-process: no case carries a tag on either writer -- `routes/json_etag.rs:19` lists `/graphql` in `UNTAGGED_PREFIXES`.

So `charset` does pair with a declared length, but the reference's core plane is etag-less: one leg of 48 carries a tag, and it is the 400 body-parse refusal `bad-json-body`, whose status and body differ for a separate reason. The pin asserts the absence of a tag on all seven legs rather than claiming the reference tags its framework writer.

## What the pin cannot show in-process

`Transfer-Encoding: chunked` is written by hyper at the socket, not by a layer, so an in-process leg shows `te=-` on both writers; the pin asserts the size hint instead (unmeasurable for bare, exact for charset), which is the input hyper uses. The wire columns above carry the real `te=chunked`. Header ORDER is unmatched by decision.
