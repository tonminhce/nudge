# metadata error family, batch AB (2026-12-04)

Ledger baseline: `rust/parity/backend/api-surface-diff-2026-12-04-e7ec2eb7-seeded.json`,
`totals.byKind` `error-hasLocations=6`, `error-contentType=7`, `introspection=1`, `error-envelope=2`.
All seven `error-contentType` rows cite `rust/crates/server/src/metadata/api.rs:991` because
`error_field_anchor()` in `rust/tools/api-surface-diff.py` picks one anchor per kind, not per
writer. Split by the `surface` field of each row they are two different planes:

| kind | rows | surface | measured cause | owner of the fix |
| --- | --- | --- | --- | --- |
| error-hasLocations | 6 | `metadata/error` | `/metadata` validation errors answered without `locations` | `metadata/api/**` (this block) |
| error-contentType | 2 | `metadata/error` | auth rejection: port `application/json; charset=utf-8`, reference `application/json` | landed on this branch by the response-extension seam — see "The rejected-credential content type" |
| error-contentType | 5 | `core/error` | core-plane error writers set `SERIALISED_JSON` = `application/json; charset=utf-8` at `rust/crates/server/src/query/entry/graphql.rs:94`, used at `:436`, `:448`, `:484`, `:627`; the reference's core error path is bare | `query/entry/**` |
| introspection | 1 | `port/metadata` | `__schema`/`__type` refused on `/metadata` | core-plane decision, see open items |
| error-envelope | 2 | both | expired-token probe gap, task #219 | the differ |

## Captures

`error-leg.sh` boots this worktree's own build on `PORT=3049` against the seeded parity database,
mints a workspace token, a login token and a reference token, and probes both planes with the
differ's documents. `probe-error-envelope.py` prints status, response content type, whether the
first error carries `locations`, the locations array, the code and the message. It prints no token
and writes no rows; the three token files are removed on exit.

| leg | port | reference |
| --- | --- | --- |
| `/metadata` | `port-metadata-errors.txt` | `reference-metadata-errors.txt` |
| `/graphql` | `port-core-errors.txt` | `reference-core-errors.txt` |
| `/metadata` introspection roots | `port-metadata-introspection.txt` | `reference-metadata-introspection.txt` |

`reference-raw-headers.txt` is separate: raw status and `Content-Type` lines for the rejected-bearer
and no-credential cells on both planes, plus the port-side values from the two files above. No
credential text appears in it.

The third row comes from `introspection-leg.sh` (`probe-introspection.py`), which runs on
`PORT=3050` with a `BIN_STALE=1` guard, and `run-introspection-leg.sh` builds the binary first
because the flip suites restore their snapshots with `cp` and that moves the source mtimes.

## Chain logs

`run-ab-legs.sh` stamps one `*_RC=` marker per leg into one log, so a green claim can only come from
a line in that file. The run on the merged tip `5a8292fe` is tracked under `logs/`:
`chain-2026-12-04-postmerge.log` (both flip groups are appended to it, and it ends with
`FINAL_DIRTY_LINES=0`), `flip-locations-2026-12-04-postmerge.log`,
`flip-root-fields-2026-12-04-postmerge.log`, `wire-metadata-2026-12-04-postmerge.log`,
`wire-introspection-2026-12-04-postmerge.log` and `module-suite-2026-12-04-postmerge.log`. Its
markers read `FMT_RC=0`, `CLIPPY_RC=0`, `BUILD_RC=0`, `ERROR_LEG_RC=0`, `COMPARE_RC=0`,
`LOCATIONS_FLIP_RC=0`, `ROOT_FLIP_RC=0`, `MODULE_RC=0` with `MODULE_FAILED=0` and
`MODULE_COMPILE_ERRORS=0` over `test result: ok. 362 passed; 0 failed; 2247 filtered out`,
`BUILD_FOR_INTROSPECTION_RC=0`, `INTROSPECTION_LEG_RC=0`, `FMT_RECHECK_RC=0`.

The plane-rule run is tracked as `logs/chain-content-type-2026-12-04.log` (tip `714d71bf`,
`START=2026-12-04T11:25:39Z`, `END=2026-12-04T11:38:02Z`) with its two group logs
`logs/flip-content-type-2026-12-04-planerule.log` and
`logs/flip-auth-renew-2026-12-04-wantfix.log`. Its markers read `FMT_RC=0`,
`ANCHOR_CENSUS_RC=0` with `ANCHOR_LINES=29` and `ANCHOR_NONUNIQUE=0`, `CHS_PIN_RC=0` and
`CT_PIN_RC=0` both over `test result: ok. 4 passed; 0 failed`, `BUILD_RC=0`,
`MODULE_RC=0` with `MODULE_PASSED=367`, `MODULE_FAILED=0`, `MODULE_RESULT_LINES=1`, and
`CLIPPY_RC=0` with `CLIPPY_ERRORS=0`. Both group logs carry four `FLIP_<name>_EXPECT_HITS=1` rows, so
every one of the eight mutants broke the leg whose constraint its message names.
`CT_LEG_RC=1` and `ROOT_LEG_RC=1` in that chain are an environment event, not a verdict: the
two-sided capture legs refused with `BIN_STALE=1` because a flip restore re-stamps its file's mtime
after the build, and the retry's first `cargo build` died on a missing
`debug/build/serde_core-*/out/private.rs` (`BUILD_RC=101`, 88 GiB free on the volume, the binary from
the previous build intact). The captures live in `plane-content-types-2026-12-04.txt` and
`rust/parity/auth-roots-2026-12-04/` from the re-run instead, over `BUILD_RC=0`, `CT_LEG_RC=0`,
`ROOT_LEG_RC=0`, `SERVER_READY=1`, `PROBE_PORT_RC=0`, `PROBE_REF_RC=0`, `TOKENS_REMOVED=1`.

That re-run's own tally line reads `CT_CASES=8 CT_MATCH=8`, and the 8 is a harness defect rather than
a missing leg: it keyed each row on the text before the first `:`, so `good:metadata` and `good:core`
collapsed onto one key. Re-tallying the same artifact with the key taken before the first `": "` and
the content type read up to ` bodyLen=` (a `\S+` capture truncates `application/json; charset=utf-8`
at the space) gives the real counts:

    CT_CASES=10 CT_MATCH=10 CT_MISMATCH=
    CT_FULL_ENVELOPE_MATCH=10/10 CT_FULL_MISMATCH=
    CT_UNPAILED=none

so all ten legs agree with the reference on status, content type, body length and error code/message,
and no leg is scored on one side only.

`compare-legs.py` reads the two `/metadata` files and prints one `MATCH_<field>` tally per scored
field plus an `ENVELOPE_DRIFT` counter for any `http`, `code` or `message` movement. Measured on
the tip of this block, with `TIP=` and `BUILD_RC=` in `logs/chain-2026-12-04-postmerge.log`:

    CASES=13
    MATCH_HTTP=13/13
    MATCH_CONTENTTYPE=11/13
    MATCH_HASLOCATIONS=13/13
    MATCH_LOCATIONS=13/13
    MATCH_CODE=13/13
    MATCH_MESSAGE=13/13
    ENVELOPE_DRIFT=0

That block is the pre-seam reading. Re-run after the extension seam landed, and again after the
credential-presentation split, the same probe reports

    CASES=14
    MATCH_HTTP=14/14
    MATCH_CONTENTTYPE=14/14
    MATCH_HASLOCATIONS=14/14
    MATCH_LOCATIONS=14/14
    MATCH_CODE=14/14
    MATCH_MESSAGE=14/14
    ENVELOPE_DRIFT=0

The case count moved 13 → 14 because the split made the credential-less leg a scored case of its own
(`no-credential:metadata`, charset on both sides) rather than leaving it conflated with the rejected
ones, and the two `MATCH_CONTENTTYPE` misses became 14/14. `logs/chain-2026-12-04-renewtoken.log` holds
the build and leg markers for the tree this reading was taken on.

The two `MATCH_CONTENTTYPE` misses were `malformed-bearer:metadata` and
`wrong-token-type:metadata`. The reference answers the metadata-plane auth rejection bare and the
metadata-plane validation errors with a charset, so the bare subtype is a property of the writer
that emits the rejection, not of the error path in general. `metadata/api.rs:995` already sets the
bare value through `negotiated_content_type`; the charset arrives from the app-level
`json_content_charset` middleware mounted at `rust/crates/server/src/routes/mod.rs:91`, whose
`keeps_bare_content_type(path, status)` exempts `/graphql*` and `/rest/*` on 401/403 only. Both
planes answer the auth rejection at HTTP 200 here, so no status rule distinguishes it; closing
these two rows needs either the path exemption or a body/header marker decided in `routes/**`, and
the second option is what landed — see "The rejected-credential content type, landed on this
branch" below.

## Code sites for the located errors

| site | file:line | what it now carries |
| --- | --- | --- |
| input-object unknown field | `metadata/api/selection.rs` `push(... child.and_then(|(_, lit)| lit.key_position()))` | column of the argument key (26) |
| input value | `metadata/api/selection.rs` `validate_input_value(..., lit.position(), ...)` | column of the value (33) |
| anonymous subscription refusal | `metadata/api/selection.rs` `.with_locations(&[(field.line, field.column)])` | column of the root field (16) |
| object spread | `metadata/api/selection.rs` `validate_selection` | column of the type condition (57) |
| union spread | `metadata/api/selection.rs` `validate_union_selection` | columns 90, 95, 43 |
| literal positions | `metadata/api/graphql.rs` `Lit { line, column, key_line, key_column }` + `parse_lit` stamps | parser side of every column above |

`FieldSelection` is built in 74 places across `rest_metadata/`, `workflow/` and `query/entry/`, so
it was not widened; the type-condition columns are recovered from the raw document with the
pre-existing `field_start_offset` and `source_position` helpers.

## Pins

- `metadata::api::selection::tests::every_reference_located_metadata_error_reports_the_same_line_and_column`
  walks six documents through `outcome_of` plus the subscription document through
  `selected_operation` and `introspection_errors`, and asserts the message and the exact
  `locations` entry the reference answers for the same document.
- `metadata::api::selection::tests::the_metadata_plane_keeps_the_roots_the_reference_declares_on_metadata`
  keeps `currentWorkspace`, `recordPermissions`, `completeFileUpload` and `createFileUpload` in
  `ROOT_FIELDS` with the caller file:line in the failure message.
- `metadata::api::handlers::tests::check_user_exists_answers_absent_for_a_malformed_address_and_refuses_an_empty_one`
  pins the reference's `checkUserExists(exists:false)` answer for an address the parser rejects,
  the normalized pass-through for a well-formed one, the `BAD_USER_INPUT`/`email should not be
  empty` refusal for a blank one, and the three fields of the absent answer. The reference answers
  `{"data":{"checkUserExists":{"exists":false}}}` for `email:"not-a-email"`; the port errored
  `INVALID_INPUT` "Email is not a valid email address" before this block.
- `metadata::api::selection::tests::an_introspected_member_publishes_the_reference_type_reference_on_metadata`
  pins the `type` reference an introspected member publishes: `CheckUserExist.exists` as
  `NON_NULL`/`Boolean`, `Application.agents` as `NON_NULL`/`LIST`/`NON_NULL`/`OBJECT Agent`,
  `Query.checkUserExists` resolved through `ROOT_TYPE_TEXTS`, `CreateApiKeyInput.name` from
  `INPUT_TYPES`, and `Mutation.renewToken`'s single `appToken` argument through `ARG_SPECS`. Each
  document asks for one `ofType` level deeper than the wrapper chain it scores, because a field the
  document does not select is absent from the answer rather than null.

`flip-pins.sh` runs six groups now: `locations` (8), `root-fields` (4), `check-user` (2, over
`handlers.rs`), `type-ref` (7, over `selection.rs`), `content-type` (4, over `metadata/api.rs` and
`routes/json_charset.rs`) and `auth-renew` (4, over `handlers.rs`, `operation_kind.rs` and
`service.rs`). The group chooses its own file set and test
filter, so `FILES`/`TEST_FILTER`/`MUTANTS` are stamped at the head of each log.
`logs/flip-check-user-2026-12-04.log` reads `BASE_RC=0` and, for both mutants,
`FLIP_<name>_RC=101 COMPILE_ERRORS=0 FAILED_LEGS=1 LEG_HIT_LINES=1` with `RESTORE_MATCH=1`, then
`RESTORED_PATCH_LINES=107 BASELINE_PATCH_LINES=107` and `FLIP_GREEN_RC=0`.
`logs/flip-type-ref-2026-12-04.log` reads the same shape for all seven mutants over
`BASELINE_PATCH_LINES=213` and ends `FLIP_GREEN_RC=0`. Each mutant's panic body is kept under
`/tmp/mc-<group>-snap/panic/<name>.txt` and `FLIP_<name>_EXPECT_HITS=1` records that the panic
named the leg the flip was supposed to break. `python3 flip_mutate.py anchors` reads `hits=1` for all
29 mutants on the tree this block commits.

`flip-pins.sh` removes one mechanism at a time from a snapshot copy and records, per mutant, the
test exit code, the compile-error count, the failing-leg count, the panic body (kept in
`/tmp/mc-$GROUP-snap/panic/<name>.txt`) and the fragment of that panic naming the leg that failed,
plus whether the restore matched the snapshot byte for byte. `FLIP_<name>_RESTORE_MATCH=1`,
`RESTORED_PATCH_LINES` against `BASELINE_PATCH_LINES` and `FLIP_GREEN_RC=0` are the byte-exactness
markers; a drifted anchor makes the group exit 2 rather than skip the leg silently.

Two harness corrections landed with the re-run on the formatted tree:

- `cargo test` prints its own `error: test failed` line whenever a leg goes red, so counting
  `^error` cannot tell a compile error from the expected failure (the first run read
  `COMPILE_ERRORS=1` on a leg that had genuinely panicked). `compile_errors()` now excludes that
  line, so `COMPILE_ERRORS=0` next to `FLIP_<name>_RC=101` means the red came from the pin.
- `cargo fmt` re-wraps the anonymous-subscription `vec!` this block adds, which silently zeroed the
  `subscription-locations` anchor. `flip_mutate.py anchors` prints `hits`/`reverse_hits` per mutant
  and exits 3 on any anchor that is not unique, and that mutant's anchor now matches the formatted
  layout. `python3 flip_mutate.py anchors` reads `hits=1` for all 29 mutants on the tree this block
  commits (`ANCHOR_CENSUS_RC=0`, `ANCHOR_NONUNIQUE=0`, `ANCHOR_LINES=29`).

## The rejected-credential content type, landed on this branch

The reference splits the metadata plane by CREDENTIAL PRESENTATION
(`reference-raw-headers.txt:9-19`): a credential that is presented and rejected is answered bare,
while a call that presents no credential and a document that fails validation are both answered with
the charset, all at HTTP 200. The seam that implements that split is published on `origin/main`, and
three of the original eight `error-contentType` rows closed with it (`malformed-bearer:metadata`,
`wrong-token-type:metadata`, `expired-token:metadata`), as did the six `error-hasLocations` rows. Six
rows remain on the published baseline, and they are two different behaviours, not one:

| case | surface | reference content-type (measured) | port before this block |
| --- | --- | --- | --- |
| 5 × `:core/contentType` | `core/error` | `application/json` — on every core leg, success included | `application/json; charset=utf-8` |
| `missing-token:metadata` | `metadata/error` | `application/json; charset=utf-8` | `application/json` |

`plane-content-types-2026-12-04.txt` is the two-sided capture: the same ten documents against this
worktree's own build on a private port and against the read-only reference, each leg recording status,
`Content-Type`, body length and the error code, and `CT_MATCH` counting the legs whose content type
agrees.

`JSON_CONTENT_TYPE` is already the bare subtype (`metadata/api.rs:71`, set by
`graphql_json_response` at `metadata/api.rs:999`), so the only thing needed was for that value to
survive the app-level `json_content_charset` rewrite. The seam is a wire-invisible axum response
extension:

- `routes/json_charset.rs:12` declares `BareContentType` and `:14` `mark_bare_content_type` inserts
  it into the response extensions; the middleware skips the rewrite when the marker is present
  (`routes/json_charset.rs:32`, next to the existing `keeps_bare_content_type` exemption).
- `metadata/api.rs:532` `credential_rejection` reads `credential_less = error.is_missing_authentication_token()`
  at `:534` and marks only the other leg: `:544-548` returns the response untouched when no credential
  was presented and `mark_bare_content_type(response)` at `:547` when one was. The `data: null` insert at
  `:536-540` is the credential-less leg's existing body shape and is unchanged.
- The expired case rides the marked leg: it reaches the same single return path from
  `auth/jwt_service.rs:178` through `AuthContext::from_request_parts` (`metadata/api.rs:268-271`,
  `:399-402`), and `JSON_CONTENT_TYPE` (`metadata/api.rs:71`) is already the bare subtype, set by
  `graphql_json_response` (`:999`) through `negotiated_content_type` (`:1015`).
- Pins: `metadata/api.rs:1270` `every_credential_rejection_marks_the_bare_content_type` asserts status
  200, the bare header from the writer, and the marker for the invalid-token, expired-token and
  wrong-type fixtures; `metadata/api.rs:1301`
  `a_credential_less_rejection_keeps_the_bare_content_type_unmarked` asserts
  `extensions().get::<BareContentType>().is_none()` for the missing-token variant, which is what keeps
  the charset leg from silently passing on the same code path. On the middleware side
  `routes/json_charset.rs:159` `a_marked_writer_leg_keeps_the_bare_content_type` asserts the marker is
  honoured, `routes/json_charset.rs:141`
  `the_graphql_plane_answers_the_bare_content_type_even_when_its_writer_stamps_a_charset` asserts the
  core downgrade on `/graphql/stamped` and `/graphql/nested/stamped` while pinning that
  `/metadata/stamped` KEEPS the charset (so the rule cannot silently become a global downgrade), and
  `:134`/`:168` keep the `/rest/*` exemption and the other charset legs as they were.
- Flip evidence: `logs/flip-content-type-2026-12-04-planerule.log`, group `content-type`, four mutants —
  `charset-layer-ignores-marker`, `core-plane-bare-downgrade-removed`, `rejection-marker-removed` and
  `rejection-marks-the-credential-less-leg` — over `BASELINE_PATCH_LINES=161`, each `RC=101` with
  `COMPILE_ERRORS=0`, `FAILED_LEGS=1`, `LEG_HIT_LINES=1`, the panic naming its own leg and
  `RESTORE_MATCH=1`, then `RESTORED_PATCH_LINES=161` and `FLIP_GREEN_RC=0` with `BASE_RC=0` re-measured
  after the restores. Two of the four are the ones that would hide a regression:
  `rejection-marks-the-credential-less-leg` moves the marker onto the credential-less leg, which is
  exactly the over-claim the first version of this seam made, and
  `core-plane-bare-downgrade-removed` deletes only the downgrade while leaving the exemption, which is
  the difference between "the middleware does not touch `/graphql`" and "the core plane is bare".

The five core rows are a different mechanism, and the earlier reading of them in this file was wrong.
`/graphql` was already exempt from the middleware, but an exemption only stops the bare→charset
*upgrade*: the core plane stamps the charset itself, at `query/entry/graphql.rs:97`
(`SERIALISED_JSON`, applied at `:465`, `:477`, `:516`, `:532`, `:553`, `:571`, `:633`, `:776`), so the
header reaches the wire as charset and no exemption can remove it. Since the reference answers the
core plane bare on every leg, including a successful `{ people(first:1){…} }`, the rule that matches
the contract is plane-scoped and lives in the file that owns content types: `graphql_plane(path)` in
`routes/json_charset.rs` returns the response with the charset replaced by bare `application/json`,
and every other path keeps the upgrade/marker logic unchanged. `query/entry/graphql.rs:97` remains the
writer that diverges from the reference — the core lane can drop `SERIALISED_JSON` in favour of
`axum::Json`'s bare header, at which point this rule becomes redundant rather than wrong.

## Items this block leaves open

1. `error-contentType` `:core/contentType` (5 rows): answered by the plane rule in
   `routes/json_charset.rs:40-47`, not on the core plane — `plane-content-types-2026-12-04.txt` carries
   the two-sided legs and `logs/flip-content-type-2026-12-04-planerule.log` the flip that proves the pin
   reads the downgrade. The earlier text here said the fix "is on the core plane" because `/graphql` was
   exempt from the middleware; that reasoning was wrong, since an exemption cannot remove a header the
   writer already stamped (`query/entry/graphql.rs:97`, used at eight sites). The core lane can still
   take the writer-side cleanup: `SERIALISED_JSON` is what makes the port disagree with the reference,
   and once it goes the plane rule becomes redundant. The ledger prints
   `metadata/api.rs:991`-ish for all of these because `error_field_anchor()` cites one anchor per kind;
   the rows' own `surface` fields separate them (`metadata/error/error-contentType` vs
   `core/error/error-contentType`).
2. `introspection` (1 row): `const SCHEMA_FIELD` now sits at `selection.rs:12697` (it was `:12651`
   in the AA artifact; `api-surface-diff.py` re-derives the anchor at measure time, so the row
   self-heals). The row is emitted unconditionally: `tools/api-surface-diff.py:3982` is a statement
   in `main()`'s body at indent 4, not inside the `for` at `:3937` (which ends before the `def`s at
   `:3961`), and it takes no probe result — so no product change moves it and it is an instrument
   gap rather than a measured divergence.

   The behaviour behind it is split, and one earlier reading of it was wrong. `metadata/api.rs:301`
   sets `signed = has_bearer_token(&parts.headers)` and `introspection_outcome` (`metadata/api.rs:221`)
   answers `__type` for a signed Query caller — `a_signed_introspection_outcome_answers_the_type_root`
   at `metadata/api.rs:1046` pins that with a real type answer — while the same file pins a signed
   `__schema { queryType { name } }` as `IntrospectionOutcome::Errors` at `metadata/api.rs:1104`
   (`the_introspection_outcome_keeps_the_credential_boundaries`). So the metadata plane already serves
   the `__type` half. The `declared=absent` / `__type`-disabled lines in
   `rust/parity/metadata-op-extra-aa-2026-12-04/port-metadata-op-extra.txt` came from the shared
   listener on `:3000`, which is PID 21317 running `/tmp/nudge-target-envelope/debug/nudge-server`
   with an boot time of 2026-12-03, i.e. before `ed75341b` ("Answer `__type` for token holders on
   `/metadata` (stage 1, #268)", 2026-12-03 18:24 +0700) — a stale-binary reading, not this build's
   behaviour.

   `introspection-leg.sh` + `probe-introspection.py` re-measure it correctly: they start this
   worktree's own build on a private port (`PORT`, default 3050), refuse to run when the binary is
   older than `selection.rs` (`BIN_STALE=1`), and send five introspection documents to both this
   build's `/metadata` and the read-only reference `/metadata`. Measured on
   `2026-12-04T09:02:35Z` (`port-metadata-introspection.txt` vs `reference-metadata-introspection.txt`,
   `BUILD_RC=0`), and re-measured at `2026-12-04T09:13:56Z` on the merged tip `5a8292fe` after the
   flips restored their snapshots (`logs/wire-introspection-2026-12-04-postmerge.log`, with
   `BIN_MTIME=2026-12-04T16:13:53Z` newer than `SRC_MTIME=2026-12-04T16:12:38Z` and
   `REF_HEALTH=http=200`). The second run left every capture byte-identical, which is what the clean
   `git status` over this directory after the chain means:

   | document | port `/metadata` | reference `/metadata` |
   | --- | --- | --- |
   | `__type(name:$name){name fields{name}}` name=Query | `data[__type] fields=162` | `data[__type] fields=162` |
   | `__type(name:$name){…fields(includeDeprecated:true)…}` name=Mutation | `data[__type] fields=309` | `data[__type] fields=309` |
   | `{ __type(name:"CursorPaging"){name kind fields{name}} }` | `data[__type] fields=0` | `data[__type] fields=0` |
   | `{ __schema { queryType { name } } }` | refuses: `GraphQL introspection has been disabled… "__schema"` | `data[__schema]` |
   | `{ __schema { types { kind name } } }` | refuses, same wording | `data[__schema] types=730` |

   So the `__type` half is at parity on this build, and the remaining metadata-plane gap is
   `__schema` only: `metadata/api.rs:1104` pins a signed `__schema { queryType { name } }` as
   `IntrospectionOutcome::Errors`, which the reference does not do. That gap is closable in this
   lane (a `__schema` answer built from the metadata registry plus a differ conditional), and it is
   what the block after this one is about. What is not true is the dispatch's premise that the port
   rejects `__schema` and `__type` as unknown root fields: `__type` is answered, and the `__schema`
   refusal is the disabled-introspection contract, not an unknown-field rejection.
3. `error-envelope` (2 rows): the expired-token probe gap, task #219, is the differ's.
