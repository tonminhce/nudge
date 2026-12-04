# metadata error family, batch AB (2026-12-04)

Ledger baseline: `rust/parity/backend/api-surface-diff-2026-12-04-e7ec2eb7-seeded.json`,
`totals.byKind` `error-hasLocations=6`, `error-contentType=7`, `introspection=1`, `error-envelope=2`.
All seven `error-contentType` rows cite `rust/crates/server/src/metadata/api.rs:991` because
`error_field_anchor()` in `rust/tools/api-surface-diff.py` picks one anchor per kind, not per
writer. Split by the `surface` field of each row they are two different planes:

| kind | rows | surface | measured cause | owner of the fix |
| --- | --- | --- | --- | --- |
| error-hasLocations | 6 | `metadata/error` | `/metadata` validation errors answered without `locations` | `metadata/api/**` (this block) |
| error-contentType | 2 | `metadata/error` | auth rejection: port `application/json; charset=utf-8`, reference `application/json` | `rust/crates/server/src/routes/json_charset.rs` |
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

The two `MATCH_CONTENTTYPE` misses are `malformed-bearer:metadata` and
`wrong-token-type:metadata`. The reference answers the metadata-plane auth rejection bare and the
metadata-plane validation errors with a charset, so the bare subtype is a property of the writer
that emits the rejection, not of the error path in general. `metadata/api.rs:994` already sets the
bare value through `negotiated_content_type`; the charset arrives from the app-level
`json_content_charset` middleware mounted at `rust/crates/server/src/routes/mod.rs:91`, whose
`keeps_bare_content_type(path, status)` exempts `/graphql*` and `/rest/*` on 401/403 only. Both
planes answer the auth rejection at HTTP 200 here, so no status rule distinguishes it; closing
these two rows needs either the path exemption or a body/header marker decided in `routes/**`.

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

`flip-pins.sh` runs four groups now: `locations` (8), `root-fields` (4), `check-user` (2, over
`handlers.rs`) and `type-ref` (7, over `selection.rs`). The group chooses its own file set and test
filter, so `FILES`/`TEST_FILTER`/`MUTANTS` are stamped at the head of each log.
`logs/flip-check-user-2026-12-04.log` reads `BASE_RC=0` and, for both mutants,
`FLIP_<name>_RC=101 COMPILE_ERRORS=0 FAILED_LEGS=1 LEG_HIT_LINES=1` with `RESTORE_MATCH=1`, then
`RESTORED_PATCH_LINES=107 BASELINE_PATCH_LINES=107` and `FLIP_GREEN_RC=0`.
`logs/flip-type-ref-2026-12-04.log` reads the same shape for all seven mutants over
`BASELINE_PATCH_LINES=213` and ends `FLIP_GREEN_RC=0`. Each mutant's panic body is kept under
`/tmp/mc-<group>-snap/panic/<name>.txt` and `FLIP_<name>_EXPECT_HITS=1` records that the panic
named the leg the flip was supposed to break. `python3 flip_mutate.py anchors` reads `hits=1` for
all 21 mutants on the tree this block commits.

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
  layout. All twelve anchors read `hits=1` on the tree this block commits.

## Open items this block did not close

1. `error-contentType` `malformed-bearer:metadata` + `wrong-token-type:metadata`
   (+ `expired-token:metadata`, 3 rows): decided in `routes/json_charset.rs`, which this lane does
   not own. `reference-raw-headers.txt` holds the two-sided raw header capture. Measured there: the
   reference answers a **presented-and-rejected** bearer bare (`application/json`) and a metadata
   **validation** error with the charset, both at HTTP 200, so the split is per writer and no
   status rule expresses it. This plane's writer already answers bare — `JSON_CONTENT_TYPE` is
   `application/json` at `metadata/api.rs:70` and `graphql_json_response` sets it at
   `metadata/api.rs:994` — and `json_content_charset` (`routes/json_charset.rs:20`, layered over
   `/metadata` at `routes/mod.rs:91`) rewrites exactly that bare value to the charset because
   `keeps_bare_content_type` (`routes/json_charset.rs:11`) exempts only `/graphql*` on any status
   and `/rest/*` on 401/403. No edit inside `metadata/api/**` can survive that rewrite. The seam
   proposed to the coordinator: this lane marks the rejection response with a request-scoped
   response extension (invisible on the wire) and `routes/**` skips the rewrite when it is present,
   which also re-scopes `every_other_json_leg_carries_the_utf8_charset`
   (`routes/json_charset.rs:91`), a pin that currently lists `/metadata` among the legs that must
   carry the charset. Reproduce with `error-leg.sh`.
2. `error-contentType` `:core/contentType` (5 rows): `query/entry/graphql.rs:94` `SERIALISED_JSON`
   against `:95` `TRANSPORT_JSON`; `/graphql` is exempt from the middleware, so that value reaches
   the wire unchanged and the fix is on the core plane. `core-error-leg.sh` holds the two-sided
   capture. Note that the ledger prints `metadata/api.rs:991` for all of these because
   `error_field_anchor()` cites one anchor per kind; the rows' own `surface` fields separate them
   (`metadata/error/error-contentType` vs `core/error/error-contentType` in
   `rust/parity/backend/api-surface-diff-2026-12-04-e6fe9923-auth-transport.json`).
3. `introspection` (1 row): `const SCHEMA_FIELD` now sits at `selection.rs:12697` (it was `:12651`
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
4. `error-envelope` (2 rows): the expired-token probe gap, task #219, is the differ's.
