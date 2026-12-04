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

## H-family: the JSON body parameter contract (2026-12-04, 87-leg capture)

Run against this lane's own `CARGO_TARGET_DIR=/tmp/nudge-target-core-transport` with
`cargo test -p nudge-server --lib -- <pin>`. The filter is a substring, not `--exact`: a bare fn name
with `--exact` selects `0 passed; 2676 filtered out` and reads green, which is how the first two
attempts of this battery produced nothing. Chain 1 is `/tmp/ct-flip.sh`, chain 2 (the two legs chain 1
never measured) is `/tmp/ct-flip2.sh` at `-j 1`; outputs are copied aside as `ax-flip-chain1.log`,
`ax-flip-chain2.log` and `ax-flip-<leg>.log`.

Every red leg carries `^error[` count `0` and exactly one `test result:` line, so none of them is a
compile failure masquerading as a verdict. The only `^error` line in each log is cargo's own
`error: test failed, to rerun pass`. Each break is a single line, applied and reverted by a byte copy,
and `shasum -a 256` of the source after every restore equals the start hash
`2dd2447d887aa3e0114ecdd6591ffaa826b3f189297d12cfede1162371400eaa`.

Controls, on the unbroken tree: `every_json_body_refusal_answers_the_document_the_reference_writes`
1 passed (0.17 s), `a_form_parameter_name_reaches_the_wire_the_way_the_reference_serialises_it`
1 passed (0.02 s), `a_body_document_and_a_search_string_disagree_on_an_empty_query` 1 passed (9.77 s,
db-gated against `nudge_ui_parity`, so it executed rather than skipping on a missing
`NUDGE_TEST_DATABASE_URL`).

| leg | the one-line break | rc | failed | the assertion that fired |
| --- | --- | --- | --- | --- |
| H1 | the unrecognised-key arm of `json_body_parameters` stops refusing (`other => { let _ = other; }`) | 101 | 1 | `"{\"foo\":1}" must be refused by the transport` |
| H2 | a non-string `query` is accepted instead of refused (`parameters.query = Some(other.to_string())`) | 101 | 1 | `"{\"query\":5}" must be refused by the transport` |
| H3 | an absent body falls through to the plane's own refusal instead of the reference document | 101 | 1 | `"" must be refused by the transport` |
| H4 | the refused name goes back through `format!("{name:?}")` | 101 | 1 + 1 | `the form refusal document of "a%22b=1"` and the same assert in the JSON table: the wire shows `a\\\"b` (escaped twice) |
| H5 | the `allow: GET, POST` pair is dropped from the query-type refusal | 101 | 1 | `the refusal allowance of "{\"query\":5}"` with `left: None` |
| H6 | `code` is left to the serialiser instead of being written first | 101 | 1 | `the refusal document of ""` — extensions read `originalError` then `code`, the reference order is the other way |
| H7 | the empty-document test stops being encoding-aware (`RequestBodyKind::Json` also uses `is_some()`) | 101 | 1 | `an empty query in a search string is no document, unlike an empty query in a body` — the `GET /?query=` leg answers the parse error |
| H8 | the operation-resolution pre-check can no longer miss (`any(name.is_some())`) | 101 | 1 | `a name that matches nothing` — the answer becomes `Unknown operation named "missing".` with `GRAPHQL_VALIDATION_FAILED`, which is the metadata-plane wording the core plane is not supposed to reach |

H4 is the row that answers the escaping ask: one break reddens both the form pin and the JSON-body
pin, and the doubled escape is visible in the `left:` value. H8 is the row that shows the pre-check is
load-bearing rather than cosmetic — without it the request continues into field validation and the
refusal comes from a different module with a different message.
