# Core-plane writer pins and their flip legs (2026-12-04)

All three pins live in `rust/crates/server/src/query/entry/graphql.rs` (module `tests`), on file
sha1 `960531560fed`. Green run: `test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured;
2670 filtered out` with `GREEN_COMPILE_ERRORS=0` (the fourth test is the pre-existing
`a_refused_core_request_keeps_the_reference_frame_for_its_leg`, replayed to prove the split does not
disturb it).

## Pins

1. `the_core_writer_follows_the_answer_the_client_receives` — pure, 9 assertions over
   `writer_for(root_key, request_error, errors)`: bare for a served root, for `destroyPerson` +
   `BAD_USER_INPUT` without data, and for `__schema`/`__type` roots; charset for no root with a
   validation error, no root with a parse error, no root with a bad-request error, an empty error
   list, and the `__typename` root even with data.
2. `the_core_builders_stamp_the_writer_their_answer_belongs_to` — reads the `CONTENT_TYPE` each
   builder actually returns: `data_response("people")` bare, `data_response("__typename")` charset,
   `error_response_for_key(Some("findManyPeople"), validation)` charset,
   `error_response_for_key(Some("destroyPerson"), BAD_USER_INPUT)` bare,
   `error_response(BAD_USER_INPUT)` bare, `transport_refusal_response(FORBIDDEN)` bare.
3. `the_core_plane_splits_its_writers_between_the_framework_and_the_engine` — DB-gated, drives the
   real router and pins both directions on five legs: a served root bare with
   `{"data":{"people"…`; `mutation{ destroyPerson { id } }` bare with `{"data":{"destroyPerson":null}`
   and `BAD_USER_INPUT`; `query{ __typename people(first:1){ edges { node { id } } } }` bare with no
   `data` key and the split-it-into-separate-queries message; `query{ bogusRootZzz { id } }` charset
   with no `data` and `GRAPHQL_VALIDATION_FAILED`; `GET /?query=%7B__typename%7D` charset carrying
   `{"data":{"__typename":"Query"}}`.

No pin is satisfiable by one half: the charset legs and the bare legs are asserted in the same tests,
and the pre-existing `data`-suppression pin was left untouched.

## Flip legs

One-line break, `cargo test -p nudge-server --lib` filtered to the three pins, byte-exact restore
(`*_RESTORED` sha equal to `PIN_SHA_START` on every flip; `PIN_SHA_END=960531560fed`,
`FLIP_DONE=1`). `*_COMPILE_ERRORS=0` everywhere, so each red is a real assertion, not E0308 noise.

| flip | break | rc | failing tests |
| --- | --- | --- | --- |
| F1 | drop the `!request_error` term so a named root with a request-level refusal goes bare | 101 | 3 |
| F2 | `Some("__typename")` → `Some("__typenameX")`, removing the meta-field carve-out | 101 | 3 |
| F3 | widen the engine-code arm with `INTERNAL_SERVER_ERROR` | 101 | 3 |
| F4 | make the fall-through return `TRANSPORT_JSON`, so nothing stays on the framework writer | 101 | 3 |
| F5 | `transport_refusal_response` stamps `SERIALISED_JSON` | 101 | 1 |
| F6 | `data_response` stamps `SERIALISED_JSON` instead of `writer_for(Some(key), false, &[])` | 101 | 2 |

The marker file counts `grep -cE '^test .* FAILED'`, which also matches the `test result: FAILED.`
summary line, so the logged `F*_FAILED` values are one higher than the test counts above (F1–F4 = 4,
F5 = 2, F6 = 3).

Reproduction: `/tmp/ct-flips.sh`, log `/tmp/ct-flips.log`, per-flip output `/tmp/ct-flip-F[1-6].txt`.

## Round 2: the framing pair

Same idiom, run against `every_core_writer_case_carries_the_framing_that_writer_owns` after the
fold request asked for a per-case assertion of the length/tag pairing. The restore is byte-exact over
three files this time — `query/entry/graphql.rs` plus the two `routes/**` files the pair is composed
from, touched only for the probe: `SHA_START=g=a85b4d868e21 f=c243931ebd8b e=f28a62357d86` equals
`SHA_END`. G1–G3 filtered the four writer pins, G2–G5 the new pin alone. The `^error\[` recount is 0
for every row, so each red is an assertion.

| flip | break | rc | failing tests | assertion that fired |
| --- | --- | --- | --- | --- |
| G1 | `data_response` stamps `SERIALISED_JSON` instead of `writer_for(Some(key), false, &[])` | 101 | 3 | `case unknown-field-under-connection-node was answered by "application/json; charset=utf-8"` |
| G2 | `json_body_framing` applied to every leg rather than only the bare ones | 101 | 1 | `the framework writer of case control-root-level-refusal gave up its size, so the transport chunks it` |
| G3 | the executed-root arm of `writer_for` disabled | 101 | 4 | `an executed core root is answered by the engine writer`, then the case assert |
| G4 | the framing layer stops streaming: `streamed_without_length(payload)` → `payload` | 101 | 1 | `the engine writer of case unknown-field-under-connection-node declared a length: ("application/json", Some("32"), None, Some(32), …)` |
| G5 | `/graphql` removed from `UNTAGGED_PREFIXES` at `routes/json_etag.rs:19` | 101 | 1 | `case control-root-level-refusal carried an entity tag: (…, Some("W/\"a7-…\""), …)` |

G4 is the row that answers the ask directly: the subtype stays bare, only the body keeps its size, and
the `content-length` assert still goes red. G5 does the same job for the tag. Neither can be satisfied
by the status code, which is 200 on both writers.

Reproduction: `/tmp/ct-flips2.sh`, `/tmp/ct-flips3.sh`, logs `/tmp/ct-flips2.log`,
`/tmp/ct-flips3.log`, per-flip output `/tmp/ct-flip2-G[1-3].txt`, `/tmp/ct-flip3-G[45].txt`.
