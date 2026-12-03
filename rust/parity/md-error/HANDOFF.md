# md-error lane — handoffs and measured residuals

Scope of the lane: the 16 `metadata/error` rows listed in `rust/parity/md-error/errrows.txt`, with the ledger slice they came from in `rust/parity/md-error/mderr-rows.txt`, plus the
union leaf/un-root rows they hang on. Files the lane may edit are
`metadata/api/page_layouts.rs`, `metadata/api/errors.rs`, `metadata/api/selection.rs`. Everything
below either needs a file another lane owns, or is a divergence this lane measured but did not
change; each item names the evidence and the exact line to start from.

## H1 — the differ's error-anchor self-check now points at literals this lane removed

`rust/tools/api-surface-diff.py:2612-2615` (inside `fidelity_selftest()`, defined at
`api-surface-diff.py:2084`) builds a `not_found` fixture whose anchor assertions
require whole-literal hits inside `INDEX_FILES`:

- `"subCode": "PAGE_LAYOUT_WIDGET_NOT_FOUND"` — after this lane the literal survives only in
  `rust/crates/server/src/rest_metadata/mod.rs:1527` and
  `rust/crates/server/src/rest_metadata/entities.rs:665`, and `INDEX_FILES`
  (`api-surface-diff.py:863-865`) globs `metadata/api/*.rs`, `metadata/*.rs`, `query/**`, `auth/*`,
  `routes/*`, `standard_objects/*`, `permissions/*` — `rest_metadata` is not in that list.
- `"message": "Page layout widget not found"` — the message is now
  `format!("Page layout widget with ID \"{}\" not found", …)` at
  `rust/crates/server/src/metadata/api/page_layouts.rs:219-225`, so no source line contains the old
  exact literal.

`value_line()` (`api-surface-diff.py`, the `valueLines` cache) returns `None` for both, so
`error_field_anchor("subCode"/"message"/"extensionKeys", not_found, "metadata")` falls back to the
shared envelope anchor and the self-check appends
`%s of a constructed error cites the shared envelope writer …`, which makes the differ refuse the
run. The fixture needs the new envelope: code `NOT_FOUND`, no `subCode`, keys
`["code","userFriendlyMessage"]`, `userFriendlyMessage: "An error occurred."`, and a message literal
that exists in a tabled file. Owner: the differ lane (`api-surface-diff.py` is outside this lane).

Reproduce on the merged tree (main `758ed690` synced in as of 2026-12-03; the differ flag was renamed by
`feature/deprecation-leg`, so `--self-check-only` no longer exists):

```
$ python3 rust/tools/api-surface-diff.py --differ-fidelity-selftest   # SELFTEST_RC=1
FAIL fidelity: message of a constructed error cites the shared envelope writer instead of the line that wrote the value: 'rust/crates/server/src/metadata/api/errors.rs:160'
FAIL fidelity: subCode of a constructed error cites the shared envelope writer instead of the line that wrote the value: 'rust/crates/server/src/metadata/api/errors.rs:160'
FAIL fidelity: extensionKeys of a constructed error cites the shared envelope writer instead of the line that wrote the value: 'rust/crates/server/src/metadata/api/errors.rs:160'
FAIL fidelity: the key-set row no longer cites the constructor that added the extra keys
differ-fidelity-selftest: 4 check(s) failed
```

(`/tmp/mderr-differ-selftest.txt`)

## H2 — `getPageLayout` / `getPageLayoutTab` still answer the wrong not-found envelope

Measured live on the read-only reference on 2026-12-03 with
`rust/parity/md-error/probe-malformed.py /tmp/ref-token-creds.json`, output
`rust/parity/md-error/reference-malformed-id.json` + `_malformed.txt`:

| probe | reference answer |
| --- | --- |
| `getPageLayoutTab(id:"not-a-uuid"){ id }` | `NOT_FOUND`, `Page layout tab with ID "not-a-uuid" not found`, keys `code,userFriendlyMessage`, friendly `An error occurred.`, `data: null` |
| `getPageLayout(id:"not-a-uuid"){ id }` | `NOT_FOUND`, `Page layout with ID "not-a-uuid" not found`, keys `code,userFriendlyMessage`, friendly `An error occurred.`, `data` present |

The port instead answers `invalid_input("id must be a valid UUID")` for a non-UUID id
(`page_layouts.rs:189-194`, called at `:476`, `:499`, `:731`, `:757`, `:812`, `:865`, `:1195`) and,
when the id parses but the row is absent,
`layout_not_found` / `tab_not_found` (`page_layouts.rs:200-215`) emit a flat message plus a
`subCode`. Upstream gives both roots the same treatment the widget now has:
`page-layout.exception.ts:53` and `page-layout-tab.exception.ts:53` build
`` `Page layout with ID "${value}" not found` `` /
`` `Page layout tab with ID "${value}" not found` ``, and
`page-layout-graphql-api-exception-handler.util.ts:30` and `:45` rethrow them as
`new NotFoundError(error.message)`; the string branch of `BaseGraphQLError`
(`graphql-errors.util.ts:87`) sets `extensions = { ...extensions, code }`, so no `subCode` survives.

Two things this lane did not resolve and a fixer must:
1. `getPageLayout` returns `data` alongside the error while `getPageLayoutTab` returns `data: null`
   — the difference lives in the resolver/writer, not in the helper, and needs its own capture.
2. The `id` arguments are declared `String!` by the port
   (`selection.rs:5232` `getPageLayout`, `:5233` `getPageLayoutTab`, `:5238` `getPageLayoutWidget`,
   `:5272` `destroyPageLayoutWidget`), so a UUID-shaped parse gate contradicts
   the port's own argument contract for the layout/tab roots too.

## H3 — the `INVALID_*` widget/tab/layout envelopes carry a subCode upstream never sends

`page_layouts.rs:196-198` (`invalid_input`) and `:246-251` (`invalid_widget_data`) attach
`subCode`; the existing pin is `page_layouts.rs:1519-1522`
(`assert_eq!(error.extensions["subCode"], "INVALID_PAGE_LAYOUT_WIDGET_DATA", …)`). Upstream maps
those codes through `UserInputError(error.message, { userFriendlyMessage: error.userFriendlyMessage })`
(`page-layout-graphql-api-exception-handler.util.ts:33-35`, `:47-49`, `:61-63`), and only the
CustomException-object branch of `BaseGraphQLError` (`graphql-errors.util.ts:69-70`) writes
`subCode`, so a string-message `UserInputError` yields keys `code,userFriendlyMessage` and keeps the
exception's own friendly text (`page-layout-widget.exception.ts:26-29`), not
`An error occurred.`.

This lane left it alone because it cannot be proven two-sided: every message in that family surfaces
only from `createPageLayoutWidget` / `updatePageLayoutWidget` / `destroyPageLayoutWidget`, and the
reference is read-only for this migration, so no capture exists for it. Closing it needs a writable
fixture and a decision on the pin at `page_layouts.rs:1519-1522`.

## H4 — the front app's command-menu query shape collides with the now-validated root

Two-sided capture of the same 16 queries on both sides
(`rust/parity/md-error/compare.py` over `reference-readonly.json` and `port-after.json`, output
`_twosided.txt`): 13 labels agree field-for-field, 3 do not, and all three are the argument shape of
this root:

| label | reference | port after this lane | port before this lane |
| --- | --- | --- | --- |
| `command-menu-edges` | `Unknown argument "paging" on field "Query.commandMenuItems".` | `Cannot query field "edges" on type "CommandMenuItem".` | accepted, returned data |
| `command-menu-inline-fragment` | same `Unknown argument "paging" …` | accepted, returned data | accepted, returned data |
| `command-menu-args` (`commandMenuItem(id:"00000000-4000-8000-…")`) | accepted, returned data | `NOT_FOUND` + `subCode: COMMAND_MENU_ITEM_NOT_FOUND` | same |

Both sides now reject the connection-shaped query, but with different text, and the port used to
accept it — so this root's caller must move rather than the validator being relaxed. Upstream never
sends a root-level `commandMenuItems` query: it reads the items as an `Application` field,
`Application.commandMenuItems: [CommandMenuItem!]!`
(`packages/twenty-front/src/generated-metadata/graphql.ts:423`, `:425`, `:446`), which is the shape
this lane's existing nested tests already validate
(`selection.rs:15927-15986`, `findManyApplications{ commandMenuItems{ payload … } }`).

Candidate fixes, all outside this lane's files:
1. `rust/crates/front-app/src/records.rs:62` and the request at `:251-256`
   (`RequestOptions::new(Endpoint::Metadata)`) — load the items through the application-content
   read instead of the root, which is what the reference does.
2. Or table the port-only root for the shapes the app uses: `ARG_SPECS ("commandMenuItems", …)`
   plus a `CommandMenuItemConnection` return type in `ROOT_FIELDS`/`TYPE_REGISTRY`. This keeps a
   divergence from the reference metadata plane and re-opens the
   `union-unknown-type-condition:CommandMenuItemPayload` and
   `union-real-member-condition:CommandMenuItemPayload` rows, because the differ probes
   `commandMenuItems{ payload … }` directly
   (`api-surface-diff.py:1148`, `metadata_union_cases` at `:3510-3520`).
3. The singular `commandMenuItem` root needs its own measurement before anyone changes it: the
   reference answers data, the port answers `NOT_FOUND` with a subCode
   (`metadata/api/handlers.rs`, not owned here).

In-repo callers that still send the connection shape, none of which reaches `validate()` because
`test_support::run` dispatches directly (`metadata/api/test_support.rs:160`), so the harness stays
green while the live server would reject them:
`rust/crates/server/src/metadata/api/service.rs:5560`, `:5651`, `:5696`, `:5789`, `:5823`, `:5843`,
`:5868`, `:5916`, `:5936`, `:5982`, `:6006` (the connection-shaped literals, re-listed on the merged tree),
`rust/crates/server/src/metadata/api/collections.rs:1446`,
`rust/crates/server/src/metadata/api.rs:1025` (routing assertion only,
`metadata/api.rs:1048-1049`).

`validate_arguments` returns early for a root with no `ARG_SPECS` entry
(`selection.rs:12245-12251`), and the `Unknown argument` wording is built at `:12257-12260`, which is why
the port reports the field error instead of the argument error.


## H5 — `union-leaf` rows for the other flattened unions

`selection.rs` now carries `("PageLayoutWidget","position","PageLayoutWidgetPosition")` (added next
to the `configuration` triple at `:3033-3034`), which is the triple the differ's pinned-pairs leg
looks for (`api-surface-diff.py:3287`, `union_leaf_verdict` at `:1156-1167`). Any union that
still shows `union-field-without-leaf-pin` needs the same one-line triple for its owner field; the
member-selection behaviour itself already routes through `UNION_REGISTRY`
(`selection.rs:2620+`). `PageLayoutWidget.gridPosition` → `GridPosition` is not such a case: the
reference does not declare `GridPosition` as a union (`reference-introspection.json`).


## H6 — #246 release proof, and the correction to H4's first candidate fix

Measured 2026-12-03, full evidence in `rust/parity/md-error/FRONT-QUERY-ACCEPTANCE.md`.

H4 candidate fix 1 is wrong as written. The reference does serve a root-level `commandMenuItems` on
`/metadata`: anonymous probes of the argless list document answered `Missing authentication token` on
`:3001` (it passed validation, so the root exists) while `findManyApplications` is not a root on
either plane. H4 candidate fix 2's `CommandMenuItemConnection` half is also wrong: the reference
answers a list (`rust/parity/ui/reference-command-menu-items.json`, `payload-type` →
`shape "list"`), and upstream declares `@Query(() => [CommandMenuItemDTO])` with no GraphQL args
(`command-menu-item.resolver.ts:142-149`).

The caller moved instead, which is what this handoff needs from the cmd-menu lane (#233):
`feature/cmd-menu-callers` `47d5a228` rewrites `rust/crates/front-app/src/records.rs:63-71` as the
argless list root plus a named `CommandMenuItemFields` fragment, and that document is accepted by
both sides (`Missing authentication token`, no selection error; bogus field rejected identically). The
branch has since moved to `ece97c7b`/`d016f094`, and `git diff --stat 47d5a228 d016f094` measures those
two commits against `rust/parity/cmd-menu/LEDGER-ROWS.md`, `REPORT-2026-12-03.md` and `flip-233.sh` only
— no source line, so the document pinned here is still the one that lane sends. It
is pinned in this lane by `the_command_menu_read_the_cmd_menu_lane_sends_validates`
(`metadata/api/selection.rs:16248`), and every other metadata-plane document the frontend emits is
pinned by `every_metadata_query_the_frontend_emits_meets_the_selection_validator`
(`metadata/api/selection.rs:16105`), which reads
`rust/parity/md-error/frontend-metadata-queries.json` (50 rows, 42 roots on the merged tree, up from
40/33 because main's auth-pages documents are `concat!`-built and the inventory tool now reads those) and calls
`selection::validate` directly rather than through `test_support::run` (`metadata/api/test_support.rs:160`).
Batch P then merged that lane: `47d5a228` is an ancestor of main `89fd74fe`, the inventory row for
`records.rs::COMMAND_MENU_ITEMS_QUERY` went from 1 literal piece to 8 (`git diff` on the regenerated JSON
shows it as the only changed row out of 62), and the per-row expectation in the test collapsed to an empty
message vector for every row — the frontend now emits only documents this validator accepts. So #233 owns
no part of this branch's merge condition, and its caller half is landed. That same merge is why the guard grew
an adjacency rule: once `records.rs::COMMAND_MENU_ITEMS_QUERY` became an 8-piece `concat!`, deleting a token
from the tail of one piece left that piece a valid prefix of the source literal, so the ordered cursor scan
alone could no longer see the tamper. The pieces must now be separated by `"`, `,` and `(` only
(`metadata/api/selection.rs:16196`), which is what the `TAMPER_PIECE` red run measures.

Three rows this lane measured and did not take:

1. **argument arity on `commandMenuItems`.** The port accepts `paging`/`filter` where the reference
   emits `Unknown argument "paging" on field "Query.commandMenuItems".` and the same for `filter`
   (`validate_arguments` returns early for a root with no `ARG_SPECS` entry, `selection.rs:12245-12251`;
   wording built at `:12257-12260`). One line closes it — `("commandMenuItems", &[]),` beside the other zero-arg
   metadata roots (`selection.rs:5223-5230`). It was left off because it changes a contract a live
   caller uses — and that reason is now half gone: after batch P no shipped frontend caller sends the
   arguments, so what stands between this row and the one-line fix is the service-layer sweep only. The
   lane did not take it because the caller landed while the batch P gate was already running
   (`/tmp/rest-routes-gate.sh`), so no leg could be measured for it in this turn. The remaining hazards are
   the service-layer command-menu tests, which drive the root through `run_query`
   (`metadata/api/service.rs:5560`, `:5651`, `:5696`, `:5789`, `:5843`, `:5916`, `:5936`), which never
   reaches `selection::validate`, so those tests keep passing whichever way the table goes and the gate
   cannot show whether another caller still sends the arguments; the differ battery gains three messages
   for the root. Whoever takes it should sweep
   `Endpoint::Metadata` senders first (`python3 rust/parity/md-error/frontend-metadata-queries.py`).
2. **`getRoles` bypasses the validator.** It is the only metadata root the frontend reads that is in
   neither `ROOT_FIELDS` nor `ARG_SPECS`, so the router skips `selection::validate` for
   `rust/crates/front-app/src/settings.rs` `ROLES_QUERY` entirely; the test pins that exception set at
   `metadata/api/selection.rs:16236-16244` so adding or dropping a root from the tables shows up as a red
   run. Registering the root is meta-converge's (#168 owns the `/metadata` view/role read paths).
3. **selection errors carry no `locations`.** For the same rejected document the reference emits
   `locations: [{line: 1, column: 26}]` (and `:50`, `:64`) on each `GRAPHQL_VALIDATION_FAILED` error
   while the port emits the `extensions.code` only
   (`rust/parity/md-error/command-menu-items-envelope-2026-12-03.txt`). The field and the builder exist
   (`metadata/api/errors.rs:26`, `:40`); `GraphQlError::validation` (`:97`) leaves it `None`, so this is
   the error-transport lane's constructor work, not a table change.


## H7 — the two main-side defects batch O carried, and where they were repaired

Syncing batch O's merges (`73f7be06` billing-divergences, `f6b70383` meta-converge-2, `a4857555`
deprecation-leg, `758ed690` app-behavior-captures) into the lane made the `nudge-server` **test target**
stop compiling, so no lane merging that tip could run a lib test leg:

```
error[E0422]: cannot find struct, variant or union type `LimitSpec` in this scope
  --> crates/server/src/app_billing/credits.rs:840:14     (also :762, :811)
```

Those three lines sit at `credits.rs:763`, `:812`, `:841` on the synced tree — main's import fix `88e9809d`
inserted a line at `credits.rs:430`, which shifts everything below it by one.

`feature/billing-divergences` added three `&LimitSpec { … }` literals to `mod db_tests`
(`credits.rs:416`) while that module imported only the `test_support` *functions*, not the struct declared
at `rust/crates/server/src/app_billing/test_support.rs:95`. `cargo fmt --all --check` was red for the same
reason the gate log says:

```
$ /usr/bin/tail -2 /tmp/batchO4.log      # 13:49, the batch O pre-merge legs
FMT_RC=1        # metadata/api/service.rs:7926 — an over-wrapped `view["viewFields"]` chain
CLIPPY_RC=101   # the same E0422 through --all-targets
```

Both are fixed **on main**, not here: `88e9809d` adds the import, `4996db01` collapses the assertion. The
lane takes them by merging main `4996db01` (merge commit `ee1f155f`), and its own tree now has exactly one
`LimitSpec` import. Nothing in this section needs a new commit — it is recorded because the failure mode is
invisible at merge time: the **bins** target compiles fine, so only a `--tests`/`--all-targets` build
reaches `mod db_tests`. That is the same class as `metadata/api/test_support.rs:160` in H4/H6 — a green leg
that never compiled the code path the app uses.


## H8 — the `rust/UI_PARITY.md` rows batch P's merges made stale (apply at merge)

The lane edits no line of `rust/UI_PARITY.md`, so these are recorded as ledger rows for the batch owner.
All quotes are verbatim from `git show main:rust/UI_PARITY.md` on the batch P main `89fd74fe`; the two
`#227`/`#233` sentences sat at `:9576-9578`/`:9579-9582` on main `4996db01` and moved to `:9706-9708` /
`:9709-9712` when batch P appended its own blocks (the batch O verdict stamp is at `:9960`).

### H8.1 — main:9706-9708, "#227 … has never been compiled"

> `metadata/api/**` belongs to the meta-converge lane, which also carries the salvaged `#227` public-auth
> slice as `8618cab7` (from `feature/md-error-envelope@17c93cc7`). That slice has never been compiled:
> the visibility of `service::stub_root` / `stub_root_value` is unverified, so `#227` stays OPEN.

The visibility question has a file:line answer on this tree: `pub const STUB_ROOTS` is declared at
`rust/crates/server/src/metadata/api/service.rs:11828`, `pub fn stub_root` at `:13576` and `pub fn
stub_root_value` at `:13580`, and the slice is built by the two legs recorded in the commands table of
`rust/parity/md-error/FRONT-QUERY-ACCEPTANCE.md` — `cargo clippy -j 2 -p nudge-server --all-targets --
-D warnings` (compiles the test target, so it reaches the `mod tests` that consume the helpers) and
`cargo test -j 2 -p nudge-server --lib -- metadata::api`. The consumers are
`metadata/api/handlers.rs:5181` `the_anonymous_metadata_roots_are_the_upstream_public_endpoint_guard_set`,
which asserts `PUBLIC_AUTH_ROOT_FIELDS` (declared `handlers.rs:1381`) equals the upstream
`PublicEndpointGuard` name set at `handlers.rs:5203` and probes every member at `:5211`, and
`metadata/api.rs:1219` `an_anonymous_auth_root_meets_the_operation_and_argument_gates_before_dispatch`,
which pins the gate order of `metadata/api.rs:308` → `:349` → the credential rejection behind it.

So the *reason* recorded in that sentence is stale, but the row's status is not: four of the nineteen names
answer from `STUB_ROOTS` with no backing implementation, and per the task brief they may only be declared
parity once `#154`/`#196` land. Suggested replacement:

> `metadata/api/**` belongs to the meta-converge lane, which also carries the salvaged `#227` public-auth
> slice as `8618cab7` (from `feature/md-error-envelope@17c93cc7`). The slice builds — `stub_root` /
> `stub_root_value` are `pub` (`metadata/api/service.rs:13576`, `:13580`) and are consumed by
> `metadata/api/handlers.rs:5181` and `metadata/api.rs:1219`. `#227` stays OPEN for a different reason: the
> four `STUB_ROOTS`-backed roots (`metadata/api/service.rs:11828`) answer a stub shape with no
> implementation, so they have no two-sided behaviour capture until `#154`/`#196` land. No parity is
> claimed for them.

### H8.2 — main:9709-9712, the `#233` blocker framing

> `#233` (front-app command-menu read → `Application.commandMenuItems`, `records.rs:62` + `:251-256`) is a
> merge BLOCKER for `feature/md-error-envelope`, not a follow-up: the port's current request shape is
> rejected by the reference (`Unknown argument "paging" on field "Query.commandMenuItems"`) and the harness
> cannot see it because `metadata/api/test_support.rs:160` bypasses `validate()`.

The premise is wrong as written and the harness blindness is now covered — both are measured in
`rust/parity/md-error/FRONT-QUERY-ACCEPTANCE.md` and H6:

- The reference read is **not** `Application.commandMenuItems`. Anonymous probes of the argless root-level
  list document passed validation on `:3001` (they stopped at `Missing authentication token`, which the
  guard emits only after the selection layer), while `findManyApplications` is not a root on either plane.
  Upstream declares `@Query(() => [CommandMenuItemDTO])` with no GraphQL args
  (`command-menu-item.resolver.ts:142-149`), and the captured reference payload is a list, not a
  connection (`rust/parity/ui/reference-command-menu-items.json`, `payload-type` → shape `list`).
- The caller moved and has since **landed**: `47d5a228` is an ancestor of the batch P main `89fd74fe`, where
  `rust/crates/front-app/src/records.rs:63-71` holds the argless list root plus a named
  `CommandMenuItemFields` fragment, issued through `RequestOptions::new(Endpoint::Metadata)` at `:259` with
  the document at `:270`. That document is accepted by both sides
  (`python3 rust/parity/md-error/probe-cmd-menu-read.py 3112`, output quoted in FRONT-QUERY-ACCEPTANCE.md).
- The `metadata/api/test_support.rs:160` blind spot is closed by a test that calls `selection::validate` through
  `graphql::parse_request` + `select_operation` instead:
  `metadata/api/selection.rs:16105` `every_metadata_query_the_frontend_emits_meets_the_selection_validator`
  over `rust/parity/md-error/frontend-metadata-queries.json` (50 metadata rows, 42 roots), pinned
  non-vacuously by the three red runs recorded in FRONT-QUERY-ACCEPTANCE.md.

So the blocker framing is retired twice over: the shape it warned about is no longer shipped, and the gap
that hid it is now a test. What genuinely remains open for `#233` is the root's own contract, not the
caller — the port still accepts `paging`/`filter` where the reference emits `Unknown argument …` (H6 row 1),
and main's ledger records the list-vs-connection disagreement at its `:5426-5428` and `:5507-5512`.
Suggested replacement:

> `#233` is no longer a merge BLOCKER for `feature/md-error-envelope` and its caller work has landed: main
> `89fd74fe` carries `47d5a228`, so `rust/crates/front-app/src/records.rs:63-71` sends the reference's
> argless `commandMenuItems` list document over `Endpoint::Metadata` (`:259`, `:270`), not
> `Application.commandMenuItems` (`command-menu-item.resolver.ts:142-149`). The `metadata/api/test_support.rs:160`
> blind spot that made the collision invisible is closed by `metadata/api/selection.rs:16105`, which drives
> every metadata-plane document the frontend emits through `selection::validate` directly. `#233` stays OPEN
> as a contract row for the root itself: the port accepts `paging`/`filter` the reference does not declare,
> and its list and connection roots still disagree on the field set.

### H8.3 — four `records.rs:62` citations that point at a document main no longer ships

`git show main:rust/UI_PARITY.md` still describes the rejected connection-shaped query at
`crates/front-app/src/records.rs:62` in four places: `:2841-2844` (`commandMenuItems(paging:filter:)` args
`(records.rs:62)`), `:3952-3953` ("otherwise the app's own query (`front-app/src/records.rs:62`, sent to
`Endpoint::Metadata` at `:251-258`) starts failing validation on `edges`"), `:5426-5428` ("the port's
client query (`crates/front-app/src/records.rs:62`) uses `paging`/`filter`/`edges` … rejected by the
reference on two counts") and `:5509` ("the port's client query (`records.rs:62`) and its metadata root
disagree in three places"). On the batch P tree, `records.rs:62` is
`const COMMAND_MENU_ITEMS_OPERATION: &str = "FindManyCommandMenuItems";`, the document is the `concat!` at
`:63-71`, and the request is built at `:259`/`:270`; the caller's own client-side pins sit at `:1709-1769`.
Only the divergence claims that are about the **root** survive the move — the `paging`/`filter` arity hole
and the list-vs-connection field-set gap — so these four rows need re-pointing from "the app's query is
rejected" to "the root accepts arguments the reference does not declare". The lane measured the surviving
half live: `probe-cmd-menu-read.py` shows the shipped document passing validation on both engines while a
single invented field is rejected identically.

### H8.4 — `main:10106-10108` still records this lane as held, and the reason is now met

The batch P stamp `eb1ae633` writes, verbatim:

> Excluded from this batch, with the reason measured rather than assumed: `feature/md-error-envelope` is held
> by #246 until #233's caller regression is visible to the harness (`test_support.rs:160` bypasses
> `selection::validate`);

Both halves of that condition are now measured. `47d5a228` is an ancestor of main, so the document the harness
could not see is no longer the one the app sends, and the blind spot itself is a test:
`metadata/api/selection.rs:16105` drives all 50 inventoried `Endpoint::Metadata` documents through
`selection::validate` without `test_support::run`, and it goes red three separate ways (validator bypassed,
inventory text edited, inventory pieces edited — `BYPASS_RC=101`, `TAMPER_JOIN_RC=101`, `TAMPER_PIECE_RC=101`
in `/tmp/mderr-nonvac-p7.log`). The two-sided capture on the batch P tree answers 50/50 rows with no
selection-layer error on each engine and `selection-message disagreements between the two sides: 0`. Legs on
that tree: `FMT_RC=0`, `SELECTION_RC=0` (83/0), `METADATA_API_RC=0` (333/0), `CLIPPY_RC=0` with 0 warning
lines. So the sentence can become:

> `feature/md-error-envelope` was held by #246 while the port's own `/metadata` documents were invisible to
> the harness; that is closed on the batch P tree — `metadata/api/selection.rs:16105` runs all 50 inventoried
> rows through `selection::validate` and three red runs prove it is not vacuous, and `#233`'s caller landed as
> `47d5a228`. The lane is mergeable; what remains is its own contract work (H6 rows 1-3) and the differ fixture
> in H1.

