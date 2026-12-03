## Error transport — `extensions` on the wire and the client's re-auth action (2026-12-03, branch `feature/error-code-transport`, worktree `.worktrees/error-code-transport`)

Two-sided capture of the error contract on both planes: 14 read-only probes x 2 planes x 5 credential
states plus a 28-row `expired` leg per side = 168 compared rows. Reference
`ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`, port `127.0.0.1:3022` on `nudge_ui_parity`. Captures,
per-row verdicts and the exact re-run commands live in `rust/parity/error-transport/`
(`README.md`, `ref.json`, `ref-expired.json`, `port-before.json`, `port-after.json`,
`port-expired.json`, `port-after-expired.json`, `rows-before.md`, `rows-after.md`, plus the targeted
parser battery `parser-cases.json`, `parser-ref.json`, `parser-before.json`, `parser-after.json`,
`parser-rows.md`, `excluded-rows.json`). Every class below was re-measured after merging main at
`91d772b1` (`port-after-merge.json`, `port-after-merge-expired.json`, `parser-after-merge.json`,
`rows-after-merge.md`, `rows-after-merge-expired.md`, `parser-rows-after-merge.md`): comparing the
merged captures against the pre-merge ones row by row - status, body, `content-type` - gives 0 changed
rows out of 140, so the classes hold on the batch tree. Nothing was written
to the reference. This section is the error-contract slice; the framing/etags slice is
`## Response envelope — writers, framing, entity tags, origin reflection` above and is not repeated here.

### What the wire carries

Both planes answer **HTTP 200** for every GraphQL error, so the status is not part of the contract; the
`extensions` tokens and `locations` are. Check order is inverted between the planes and a *present but
unusable* credential beats parse and validation on both:

| probe | no token | malformed | tampered sig | unparsable JWT | expired | valid |
| --- | --- | --- | --- | --- | --- | --- |
| `/graphql` unknown root field | `UNAUTHENTICATED` "Authentication required" | `UNAUTHENTICATED` "Token invalid." | `UNAUTHENTICATED` "Token invalid." | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` "Token has expired." | `GRAPHQL_VALIDATION_FAILED` |
| `/graphql` syntax error | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` | `GRAPHQL_PARSE_FAILED` |
| `/metadata` unknown root field | `GRAPHQL_VALIDATION_FAILED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` | `GRAPHQL_VALIDATION_FAILED` |
| `/metadata` syntax error | `GRAPHQL_PARSE_FAILED` | `UNAUTHENTICATED` | `UNAUTHENTICATED` | `INTERNAL_SERVER_ERROR` | `UNAUTHENTICATED` | `GRAPHQL_PARSE_FAILED` |

The two planes' guard payloads are not the same shape, which is why the client needs a token test rather
than a string comparison. `userFriendlyMessage` is polymorphic by *answering layer*, not by plane: the
credential guard emits the i18n descriptor `{"id":"z+7x/s","message":"You must be authenticated to
perform this action."}` on **both** planes (42 `/graphql` rows across `none`/`garbage`/`bad-signature`,
28 `/metadata` rows across `garbage`/`bad-signature`, and every `expired` row on each side), while a bare
string appears only on the 7 `/graphql` `valid` `BAD_USER_INPUT` rows and the single
`/metadata read-baseline none` row. `client.rs:856` pins that an object is not read as a message.

### Ledger classes measured from these captures

`diff-captures.py` folds `content-type` into body equality, so the summary it prints
(`rows-after.md`: 56 of 140 bodies match once `extensions` key order is ignored, up from 49, 28 of them byte-identical, 84 diverge) hides two classes. Reclassified from the raw
captures by status, byte-equal body, order-insensitive body and `content-type`:

| class | rows | which |
| --- | --- | --- |
| exact | 28 | `/graphql` `none` 14, `/metadata` `none` 6, `/graphql` `valid` 3, `/metadata` `valid` 5 - the parser commit added the last seven |
| `extensions` key order only | 42 | `/graphql` `garbage`, `bad-signature`, `expired` - 14 each |
| `extensions` key order **and** `content-type` | 44 | `/metadata` `garbage`, `bad-signature`, `expired` - 14 each - plus `/graphql` `valid` `bad-enum-literal`, `bad-filter-operator` |
| `content-type` only | 1 | `/graphql` `valid` `read-baseline` |
| content differs | 53 | 28 are the `garbage-jwt` class; 14 are `/metadata` validation rows whose message now matches and only `locations` are missing; 3 are `/metadata` (`deep-field` x2, `read-baseline` valid); 8 are `/graphql` `valid` decisions; the residue is fixture identity - each side has its own workspace/user ids, so a `valid` data row cannot be byte-equal across two databases |

Before the parser commit the same 168 rows read 21 exact / 42 key-order / 44 key-order +
`content-type` / 1 `content-type` only / 60 content-differs, and the 30-shape parser battery had
**0** exact rows. Both legs were re-run on the merged tree with the identical result.

### What this branch carries

| file | change | evidence |
| --- | --- | --- |
| `rust/crates/front-core/src/client.rs:41-117` | `ErrorAction` + `error_action()`: the reference's own predicates, recovered from its bundle - `SESSION_SUPERSEDED` wins, then `UNAUTHENTICATED` with `subCode: Unauthorized`, then the swallowed-code set, and **the first error decides** | `client.rs:662`, `:740`, `:761`, `:779`, `:822`, `:856` |
| `rust/crates/front-core/src/client.rs:164-211` | `ClientError::Response` gained `code`, and `action()` / `is_unauthenticated()` / `is_session_superseded()` / `is_swallowed()` / `user_friendly_message()` read the token instead of the status | `client.rs:681`, `:700`, `:719`, `:728`, `:833`, `:845` |
| `rust/crates/front-core/src/client.rs:540-589` | `decode_json_response` and `decode_graphql_response` keep `extensions` for a non-2xx GraphQL answer: a GraphQL error at HTTP 401/400 now reaches the caller as `ClientError::GraphQl`, so the transport decision comes from the reference's tokens. `has_graphql_errors` distinguishes a GraphQL body from a REST body - a REST `{"message":"Unauthorized"}` stays `Response` and still re-auths by 401 | `client.rs:640`, `:822` |
| `rust/crates/front-app/src/auth.rs:466-492` | `fetch_current_user_for()` acts on `ClientError::action()`: `ReAuthenticate` -> sign-out, `SupersededSession` -> sign-out, otherwise the message is surfaced. `fetch_current_user()` keeps its `Result<Value, String>` shape for the sign-in callers | browser legs below |
| `rust/crates/server/src/metadata/api/graphql.rs` (+509/-64) with `metadata/api/errors.rs:43` | the metadata parser answers like graphql-js: token-describing syntax messages at 1-based line/column of the offending token, the two variable rules carrying the operation name and the reference's coordinates, one undefined-variable row per use. Positions are now recorded on `VariableDefinition`, `ParsedOperation` and `ParsedDocument.unresolved_variables` | `parser-rows.md`: 26 of 30 shapes exact (2 of 30 had the right error list before, none carried a location); 7 main-battery rows moved content -> exact, including `/graphql syntax-error valid` because `query/entry/graphql.rs:33` imports this parser |
| `rust/crates/server/src/metadata/api/handlers.rs` | **not on this branch** - the file belongs to the core-workflows lane, which is adding a root arm to the same `dispatch` match. The measured fix (batch member-role fetch skips owner-less `roleTarget` rows, as the per-member fetch already does at `handlers.rs:2191-2203`) is handed over in commit `94bd60c4`, restored to base in `4341ad57` | `handlers.rs:6136` in `94bd60c4`; the row stays open until that lane takes it |

The handed-off test, `a_role_target_with_no_owner_leaves_the_member_role_batch_readable`
(`handlers.rs:6136` in `94bd60c4`), inserts the shape the parity database already holds - `31dbf99f-ee65-4b03-8653-a4d64270ec68` carries
`targetApplicationId` with a NULL `userWorkspaceId`, legal under `CHK_role_target_single_entity` - asserts
the batch decodes and that the orphan grant reaches no member, and is proven necessary by deleting the
guard: the test then fails with
`ColumnDecode { index: "user_workspace_id", source: UnexpectedNullError }`, the error the live server
returned. Before the guard, `/metadata read-baseline` with a valid token answered
`INTERNAL_SERVER_ERROR` for **every** workspace because the batch has no `workspaceId` predicate, and the
app shell cannot render against `nudge_ui_parity`; with it, the row returns and the shell renders
(`data-auth-result="ok"`, `data-auth-user="loaded"`, one grid row -
`/tmp/et-app-valid-shipped.png`, captured while that commit was live on :3022). On this branch's tip the
guard is absent again, so `port-after.json` still shows the decode error on that row. The existing `json_response_preserves_auth_error_messages`
(`client.rs:640-655`) was re-pointed at the measured contract with the same strictness - the full
status + message literal is kept and the new `code` binding plus `!error.is_unauthenticated()` were added,
nothing was loosened.

Browser legs on the lane bundle (`verify-reauth-browser.mjs`, `/tmp/et-app-expired-shipped.png`): an aged
token now logs the action, clears storage and navigates -
`Some(ReAuthenticate) graphql returned 1 error(s): Token has expired.`,
`{"href":"/welcome","tokenStored":false,"signOutVisible":true,"markers":{"data-auth-result":"err"}}`.
A run that reported the token still stored and no navigation was a wrong-bundle artefact:
`run-port-server.sh` preferred `/tmp/nudge-server.env`'s `NUDGE_FRONTEND_DIST`, which points at the main
checkout, so main's wasm was served (`1beb5591…` vs the lane's `8264ba7d…`). The lane dist now wins
unless `FRONTEND_DIST_OVERRIDE` says otherwise.

### Rows this lane could not close, with the patch main needs

1. **`garbage-jwt` (28 rows, `auth/jwt_service.rs:229-234`, `:265`)** - a structurally well-formed JWT whose
   payload is not JSON answers `INTERNAL_SERVER_ERROR` on the reference and `UNAUTHENTICATED`/"Token
   invalid." on the port: the crate deserialises the payload before checking the MAC, and both failures
   collapse into one error. Not an owned file here. Pin: the
   `node_signed_legacy_hs256_token_verifies` fixture with a non-JSON payload must classify as internal.
2. **`extensions` key order (86 rows)** - mirrored at both sites. Guard rows: reference
   `userFriendlyMessage, subCode, code` vs port `subCode, userFriendlyMessage, code`
   (`metadata/api.rs:76-105` `from_auth_error`, core-plane auth constructor). Executor rows: reference
   `subCode, userFriendlyMessage, code` vs port `userFriendlyMessage, subCode, code` because
   `friendly_graphql_error` (`query/entry/graphql.rs:590-603`) inserts `userFriendlyMessage` before
   `with_sub_code` adds `subCode`.
3. **`/metadata` validation rows carry no `locations` (14 rows)** - down from 16: `syntax-error`,
   `undeclared-variable` and `unused-variable` are byte-exact now. Every remaining row matches on
   **message** and differs only in the coordinates the reference attaches: `bad-variable` `[1:14, 1:39]`,
   `bad-variable-value` `[1:19, 1:46]`, `unknown-arg` `[1:17, 1:9]`, `unknown-input-field` `[1:27, 1:57]`,
   `bad-filter-operator` `[1:49, 1:76]`, `missing-required-arg` `[1:9]`, `bad-enum-literal` `[1:40]` - two
   rows per case across the `none` and `valid` states. Sites: `metadata/api/selection.rs:12074`, `:12181`,
   `:12224`, `:12238`, `:12261`, `metadata/api/validation_rules.rs:101`, `:109`, `:125`,
   `metadata/api/views.rs:321`. Reachable now: `metadata/api/errors.rs:43` `with_locations(&[(line, column)])`
   and the parser's field / operation-head / variable-declaration / unresolved-use coordinates. Still missing
   from the parser, because recording them changes structs whose every consumer sits in core-workflows files:
   argument-name positions and nested input-object field positions (`FieldSelection.arguments` is
   `Vec<(String, Value)>` at `metadata/api/graphql.rs:34`), literal positions (the `Lit` kind is dropped
   while parsing a value), and the use-site of a **declared** variable (`Parser.used_variables` is
   `Vec<String>` at `:664`).
4. **core-plane `valid` decisions (8 rows, `query/entry/graphql.rs`)** - `bad-variable`,
   `bad-variable-value`, `unknown-arg`: reference rejects with `subCode: INVALID_QUERY_INPUT` /
   `BAD_USER_INPUT` and `data.people: null` (`Invalid argument: "first" must be a number`,
   `Argument not allowed: notAnArg`), port coerces and answers `{"data":{"people":{"id":null}}}`.
   `missing-required-arg`: same message, port omits `subCode`/`userFriendlyMessage`.
   `unknown-input-field`: port answers `Field metadata not found for field: notAField` instead of the
   reference's filter-help sentence. `deep-field`, `undeclared-variable`, `unused-variable`: the reference
   returns data (the core plane runs neither the variable rules nor the metadata depth rule), the port
   errors.
5. **depth / introspection answer (2 rows)** - the wording half of this row is closed by the parser
   commit. What is left is that the reference answers a too-deep introspection document with
   `Maximum introspection depth exceeded` at `[1:9]` (and, in the `none` state, three
   `GraphQL introspection has been disabled, but the requested query contained the field "…"` rows) while
   the port answers `Too many nested fragment spreads.` with no location
   (`deep-3`/`deep-4`/`deep-6` of `excluded-rows.json`). That message is produced by the metadata selection
   layer, not the parser.
6. **the metadata plane never reports a field that does not exist (3 main-battery rows + 4 parser rows)** -
   on `bad-filter-operator`, `unknown-input-field` and the four multi-variable parser cases the reference
   **leads** with `Cannot query field "id" on type "ObjectConnection".` at the selection's own coordinate;
   the port answers nothing. The rule exists for roots - `unknown-root-field` is byte-exact with
   `Cannot query field "thisRootFieldDoesNotExist" on type "Query".` at `[1:9]` - so the gap is the same rule
   inside a connection/list type, in `metadata/api/selection.rs`.
7. **multi-root execution (2 rows, `excluded-rows.json`)** - the reference runs
   `query { currentUser { id } getView(id: "nope") { id } }` and returns `data.currentUser` plus a per-root
   `View (id: nope) not found` / `NOT_FOUND`; for a repeated resolver it answers
   `Duplicate root resolver: "getView"` / `BAD_USER_INPUT` with `userFriendlyMessage` as an **object**
   carrying the translation key `UrzTjS`. The port refuses either document with
   `Operation "Twice" has more than one root field.` / `GRAPHQL_VALIDATION_FAILED` and no `locations`
   (`metadata/api/graphql.rs:379-390`, owned here - but matching the reference means executing roots
   separately, which is `metadata/api/service.rs`/`handlers.rs` work).
8. **`content-type` / writer selection (67 rows differ on `content-type`, 45 of them on nothing else)** - the reference picks the writer per response: the
   `/metadata` guard answers bare `application/json` while the `/metadata` GraphQL layer answers with
   charset, and on `/graphql` the bare rows are exactly the ones whose envelope keeps `"data"`. The port
   has no bare `/metadata` answer at all because `routes/mod.rs:77`'s `json_content_charset` layer
   (`routes/json_charset.rs:11-37`, `keeps_bare_content_type` exempts only `/graphql` and `/rest`
   401/403) rewrites `metadata/api.rs:70`'s `JSON_CONTENT_TYPE` as written at `:975`/`:1855`; on
   `/graphql` the port stamps `SERIALISED_JSON` (`query/entry/graphql.rs:92`) at `:424`, `:436`, `:472`,
   `:615`. Neither file belongs to this lane. Patch: exempt the `/metadata` guard answers in
   `json_charset.rs`, and pass bare `application/json` into `error_response_with` whenever the payload
   keeps its `"data"` key - the `request_error`/`root_key` branch at `:448-460` already knows which
   envelope is being written.
9. **client call sites (no rows yet)** - `fetch_current_user_for()` needs the swap at the three sites that
   already hold an `AuthState`: `front-app/src/app.rs:218` (`fetch_current_user(&token)` ->
   `fetch_current_user_for(&auth, &token)`, clone at `:216`), `front-app/src/layout.rs:967`
   (clone at `:965`) and `front-app/src/pages/onboarding.rs:350` (inside `apply_session` at `:345`). Until those
   land the re-auth action runs during sign-in only - the proof above came from a temporary swap at
   `app.rs:218`, reverted so the branch carries only owned files. `front-core/src/sse.rs:358-363` reads
   no body on a non-200 and invents `"event stream request failed"`, so
   `EVENT_STREAM_ALREADY_EXISTS` cannot reach a caller; the reference's swallow set has no single home
   because port error toasts are raised per call site (`front-app/src/pages/onboarding.rs`,
   `front-app/src/records.rs`).

### Legs on this branch

`rust/parity/error-transport/run-quality-legs.sh`, log `/tmp/et-legs.log`, against the final
tree: `fmt_rc=0`, `front_core_test_rc=0` (156 passed / 0 failed), `graphql_test_rc=0`
(68 / 0, `metadata::api::graphql`), `errors_test_rc=0` (8 / 0, `metadata::api::errors`),
`entry_test_rc=0` (56 / 0, `query::entry::graphql` - the core plane shares the parser at
`query/entry/graphql.rs:33`, so this leg is the proof the rewrite moved no core behaviour
that file's own tests can see), `clippy_host_rc=0` (`-p nudge-server -p nudge-front-core
-p nudge-front-app --all-targets -- -D warnings`). `clippy_wasm_rc=101` is base-side, one
report: `front-core/src/file_upload.rs:369` `upload_file_with_progress` has 8 arguments, a
file with an empty diff against `5d7ad215` that the host leg cannot see because it is
wasm-only; remedy handed back (allow attribute, or fold `base_url` and the two progress
callbacks into one options argument). No existing assertion was weakened or deleted, and no
warning line appears in any leg. Re-run on the merged tree (`/tmp/et-legs-merged.log`, log
accepts a path argument): `fmt_rc=0`, front-core 159/0, `metadata::api::graphql` 68/0,
`metadata::api::errors` 8/0, `query::entry::graphql` 56/0, `clippy_host_rc=0`, and the same
single base-side wasm report - `file_upload.rs` has an empty diff against both `5d7ad215` and
`refs/heads/main`.

### Instrument notes for their owners

- `probe-error-transport.py:353` truncates `raw` to 3000 characters with no flag, so a wide answer (the
  reference's `deep-field` core response is a nested `__type` document) is compared on a prefix and shows
  as an unparseable body. Each row now also carries `raw_chars` (`:352`) so the truncation is at least
  visible in the diff; the comparison itself still needs to read the untruncated body.
- `diff-captures.py` folds `content-type` into body equality, which merges the two classes above into
  "content" rather than reporting the writer-selection difference as its own family.

