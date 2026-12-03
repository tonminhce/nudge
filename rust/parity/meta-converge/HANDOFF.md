# meta-converge lane handoff — metadata/api convergence cluster (#154 / #160 / #168 / #196)

Read from the repository, not from a lane report. This lane made **no source edits** — the
mechanism for every task below lands inside files the live `feature/core-workflows` lane
(`91b13310-…`) exclusively owns (see `rust/parity/RESUME-2026-12-03.md:26`), and `service.rs`
carries an unmerged core-workflows change (`d78ce011`, recorded at `rust/UI_PARITY.md:8713-8715`)
that is not in this base (`59ab276e`). Editing those files here would hand one file to two lanes,
which is the collision the same recipe warns against (`RESUME-2026-12-03.md:85-86`). So each row
records the proven mechanism + exact locus, the owner, and the decision it waits on. No row is
claimed closed.

Branch: `feature/meta-converge` @ `59ab276e`. Commits over `origin/main`: none.

---

## #154 — stub-responder roots (declared defaults never take effect)

**Mechanism (proven, in-core-workflows files).** Every root listed in the `STUB_ROOTS` table
(`rust/crates/server/src/metadata/api/service.rs:10755`, `struct StubRoot { name, kind,
return_type }` at `:10749`) is caught by the dispatch arm
`name if super::service::stub_root(name).is_some() => stub_root(ctx).await`
(`rust/crates/server/src/metadata/api/handlers.rs:254`). `stub_root` resolves the entry then calls
`stub_root_value(root.return_type)` (`handlers.rs:295` → `service.rs:12507`). It passes **only the
return type, never the root name**, so a per-root declared default cannot select on the name and
the generic default is always returned:

```
[Type]            -> []
nullable          -> null
Boolean           -> false
Int | Float       -> 0
String|ID|UUID|DateTime|Timestamp|TSVector -> ""
other             -> { "__typename": Type }
```

`handlers.rs:262-264` additionally collapses a null stub to `Value::Null` before projection, so a
root the reference answers with a populated object still renders as `null`/empty on the port.

**AI-family roots still answered by the generic stub** (each `service.rs` line is its `STUB_ROOTS`
entry): `agentChatChannelRoles` 10757, `agentChatChannelSummaries` 10762,
`agentChatChannelThreadIds` 10767, `agentChatChannels` 10772, `agentChatOpenThreadsSummary` 10777,
`agentRunInsights` 10782, `agentRunSummaries` 10787, `agentRuns` 10792, `aiChatUsage` 10797,
`aiChatUserCreditsUsage` 10802, `chatMessages` 10892, `chatStreamCatchupChunks` 10897,
`findWorkspaceAiStats` 11037, `getAiSystemPromptPreview` 11062, `mcpServer` 11177, `mcpServers`
11182, `skill` 11267, `skills` 11272. (`chatThread` 10902 is NOT stubbed — it is routed to
the real `crate::ai::dispatch` at `handlers.rs:253`.)

**Why it cannot land in this lane.** Two prerequisites, both outside this lane:
1. The per-root resolver + the dispatch arm live in `handlers.rs` and the `STUB_ROOTS`/`stub_root_value`
   pair live in `service.rs` — core-workflows-owned, with pending `service.rs` work.
2. The reference answer for the AI roots is not two-sided-capturable with the parity credential: only
   3 of 48 AI roots resolve for the read-only parity workspace (the rest are entitlement-gated →
   `FORBIDDEN`), so the target shape is not observable from this lane. Measured evidence is in
   `ref-probe-ai-query.json` (the roots that resolved) and `ref-probe-all-query.json` (all 115 Query
   roots classified).

**Landing recipe for the owner (core-workflows).** For each AI-family root, either (a) give it a real
resolver and a dedicated dispatch arm above `handlers.rs:254`, or (b) extend `stub_root_value` to take
`name` and consult a `name → default Value` table so a declared default can differ from the type
generic. Both are `handlers.rs`/`service.rs` edits, so they ride the core-workflows `service.rs`
sequence, not a parallel lane.

**Decision it waits on:** the user's writable/entitled reference for the AI roots (tracked alongside
`RESUME-2026-12-03.md:74` "blocked on the user"), OR a core-workflows owner that already holds the
AI behaviour and can supply the target shapes without a fresh reference capture.

---

## #160 — custom object `searchVector` is `to_tsvector('simple', NULL)`

**Mechanism (proven by code path — deterministic, not estimated).** When a custom object is created
over the GraphQL plane, `create_one_object`
(`rust/crates/server/src/metadata/api/handlers.rs:455`) builds the migration matrix from **only two
entities**:

```
add_to_create(&mut matrix, object_entity(&transpilation.entity));   // handlers.rs:466
if let Some(name_field) = &transpilation.name_field {               // handlers.rs:468
    add_to_create(&mut matrix, field_entity(name_field));           // handlers.rs:469
}
run_migration(ctx, matrix, ...).await                               // handlers.rs:472
```

`transpile_create_object` (`service.rs:472`) returns `ObjectCreateTranspilation { entity, name_field }`
(`service.rs:467-470`) — the name field is `is_searchable: true` (`service.rs:536`) and the object is
`is_searchable: true` (`service.rs:557`), but **no TsVector-type field and no `SearchFieldMetadata`
entity are ever produced** for a GraphQL-created object. The side-effect pass
`expand_matrix_with_side_effects` (`rust/crates/server/src/metadata/builders/matrix.rs:51`) only
cascades **deletions** (options / search-field rows / unique indexes of fields being removed); it never
synthesises a create-side search row.

Consequence: `apply_search_field_create` (`workspace_migrations/runner.rs:2901`) is never invoked, so
`core."searchFieldMetadata"` gets no row for the custom object. `search_vector_expression`
(`runner.rs:746`) reads that table (`:751-757`), finds zero rows, and
`compute_search_vector_as_expression([])` returns `to_tsvector('simple', NULL)`
(`workspace_migrations/tsvector.rs:89-95`). The reference instead builds
`to_tsvector('simple', COALESCE(public.unaccent_immutable("name"), ''))` for a searchable name field.

**Why it cannot land in this lane.** The fix must emit BOTH a TsVector-type field and a
`SearchFieldMetadata` create action, and the create-side assembly lives in `handlers.rs`
(`create_one_object`, core-workflows-owned). A blanket synthesis inside the owned `matrix.rs` would
work only if `build_workspace_migration` consumes a synthesized TsVector field + search row in the
correct order, and the create-side validation in `builders/search_field.rs:87-124` requires the TsVector
field to already resolve in `optimistic_maps` — an ordering guarantee owned by the
`aggregate.rs`/`build_workspace_migration` path (`aggregate.rs` already deprioritises TsVector creates
to run last, `:222`). Standard objects already seed this via `standard_objects.rs:591`
(`search_field_create_action`) on a separate `UniversalAction` path, so the gap is specific to the
GraphQL create handler.

**Two-sided DDL capture not possible read-only.** Proving the target expression for a *custom* object
requires creating that object on the reference and reading its generated DDL — a **write** to the
reference DB, which the parity rules forbid (`feedback-live-reference-parity-capture`,
`RESUME-2026-12-03.md:74`). The reference's standard-object search rows (read-only) confirm the expected
shape, but a fresh custom object has no read-only counterpart.

**Decision it waits on:** core-workflows lands the create-side emission in `create_one_object`
(their file); the two-sided DDL verdict additionally waits on a writable reference copy to create and
compare a custom object.

---

## #168 — `/rest/metadata` DTO key naming + `workspaceId` value

**DTO key naming: already CLOSED (measured).** The rest-metadata lane's own instrument proves it:
`rust/tools/capture-rest-metadata-port.py` + `rust/tools/diff-rest-metadata-captures.py`, last artifacts in
`rust/parity/backend/rest-metadata-crud-2026-12-03/dto-diff.txt:58` → **"surfaces compared: 20, key-order
deltas: 0"**, and every entity row is `row keys: identical [...]` (e.g. `dto-diff.txt:4` objects, `:14`
views). So there is no key-naming or key-order divergence to fix — the remaining #168 scope is purely the
`workspaceId` **value**.

**Architecture (proven).** The `/rest/metadata` plane is a **REST facade over the `/metadata` GraphQL
plane**, not an independent DTO. `dispatch_node` (`rest_metadata/mod.rs:732`) builds a `FieldSelection`
from a `Sel` spec and calls the metadata `dispatch(&ctx)` (`:751`). The spec (`rest_metadata/entities.rs`)
drives the tree via `tree()` (`mod.rs:781`), which sets a GraphQL alias only when `key != src`
(`mod.rs:785`); every leaf today is `Sel::f(name)` (`key == src`, `entities.rs:8`). `workspaceId` is a
selected key on all relevant specs (e.g. `VIEW_SEL` `entities.rs:237`, `OBJECT_SEL` `:228`), so its value
is exactly what the `/metadata` resolver returns.

**The measured `workspaceId` gap (port null vs reference uuid), from the captures:**

| entity (Source) | port `workspaceId` | reference `workspaceId` | verdict |
| --- | --- | --- | --- |
| objects (FlatObject) | uuid (`225e7928-…`, 653 rows) | uuid (693 rows) | matches (counts differ by workspace data only) |
| fields (FlatField) | uuid (60/1) | uuid (60/1) | matches |
| apiKeys (ApiKey) | uuid (row-derived, `mod.rs:986`) | uuid | matches |
| views (Metadata) | **null × 171/5, uuid × 0** | uuid × 188/4 | **GAP** |
| viewFields (Metadata) | **null × 60/1, uuid × 0** | uuid × 60/1 | **GAP** |
| pageLayouts (Metadata) | **null × 0/3, uuid × 0** | uuid × 14/11 | **GAP** |
| pageLayoutTabs (Metadata) | **null × 0/2, uuid × 0** | uuid × 2/2 | **GAP** |
| pageLayoutWidgets (Metadata) | **null × 0/1, uuid × 0** | uuid × 1/1 | **GAP** |

(The Metadata view-family children `viewFilters`/`viewFilterGroups`/`viewGroups`/`viewSorts` are on the
same `Source::Metadata` dispatch path and share the gap.) So `workspaceId` is null for **every
`Source::Metadata` entity** and correctly populated for `FlatObject`/`FlatField`/`ApiKey`.

**Root cause + why it is not a `rest_metadata` fix.** The null originates in the `/metadata` GraphQL
resolver that `dispatch` calls (the rest-metadata lane recorded exactly this: "Port metadata DTOs emit
`workspaceId: null` where the reference fills the uuid — **lives in `metadata/api`, out of this lane's
reach**", `project-rest-metadata-crud-lane.md:43-44`). The tempting "fix" is to inject the workspace UUID
in the REST facade — `dispatch_node` already receives `workspace_id: Uuid` (`mod.rs:735`) — but that is
the **wrong layer**: it would patch only `/rest/metadata` and leave the underlying `/metadata` GraphQL
plane still returning `workspaceId: null`, creating fresh divergence on the `/metadata` side (the reference
fills it on both planes because they share one NestJS DTO). The correct single-point fix is the shared
metadata DTO builder in `metadata/api` (`service.rs`/`handlers.rs`), which repairs both planes at once.

**Why it cannot land in this lane.** The fix is a `metadata/api` (`service.rs`/`handlers.rs`) change —
core-workflows-owned (`RESUME-2026-12-03.md:26`), with pending unmerged `service.rs` work (`d78ce011`).
Editing it here collides. The `rest_metadata/**` layer is this lane's file but is the wrong place to fix
it (see above).

**Decision it waits on:** core-workflows fills `workspaceId` in the Metadata-source DTOs (views family +
pageLayouts family) in `metadata/api`; then re-run
`capture-rest-metadata-port.py` → `diff-rest-metadata-captures.py` to confirm the null count drops to 0
against the reference (read-only, both sides).

---

## #196 — metadata API routing seam

Same wall as #154/#160: the routing lives in `metadata/api/handlers.rs` and `query/entry/graphql.rs`, both
core-workflows-owned (`RESUME-2026-12-03.md:26`). `handlers.rs` is in this lane's FORBIDDEN list. Not
actionable from `feature/meta-converge`.

---

## Evidence produced this session

- `ref_probe.py` — read-only `/metadata` probe (loads `/tmp/ref-token-creds.json`; writes nothing).
- `ref-probe-ai-query.json` — AI-family root answers for the parity credential (3/48 resolve; rest
  `FORBIDDEN`).
- `ref-probe-all-query.json` — all 115 `/metadata` Query roots classified (stub vs real vs data-dependent).
- `ref-probe-object-roots.json` — object-family roots; notes `getPublicWorkspaceDataByDomain` is
  data-dependent, so not a portable fixed default.

Commands used to read the mechanism (all read-only):
```
grep -n "pub fn stub_root_value\|STUB_ROOTS\|struct StubRoot" .../metadata/api/service.rs
sed -n '12503,12530p' .../metadata/api/service.rs
sed -n '455,502p' .../metadata/api/handlers.rs        # create_one_object matrix assembly
grep -n "fn expand_matrix_with_side_effects" .../metadata/builders/matrix.rs
sed -n '746,777p' .../workspace_migrations/runner.rs  # search_vector_expression
sed -n '87,209p' .../metadata/builders/search_field.rs
sed -n '730,795p' .../rest_metadata/mod.rs            # dispatch_node / selection / tree
```

## Bottom line for the integrator

Nothing in this cluster is landable from `feature/meta-converge` without editing a file that the live
`feature/core-workflows` lane owns and has pending unmerged work in. #154 and #160 are fully root-caused
with exact loci above for that lane to implement; #154 additionally needs the AI entitlement, #160 needs a
writable reference for the two-sided DDL verdict, and #168 needs a ruling on the `/rest/metadata` contract
plus a behaviour-based REST capture. Recommend routing this handoff into `feature/core-workflows` (or
formally transferring `metadata/api/handlers.rs`, `metadata/api/service.rs`, and the REST-contract
decision to `feature/meta-converge` if this lane is intended to be the owner).

## 4. #196 — the AI root routing landed HERE, in a file this handoff said was owned elsewhere

The task addition for #196 was accepted on the basis that the stub responder region is this lane's, and it
did require an edit to `metadata/api/handlers.rs`, i.e. the file the paragraph above names as belonging to
`feature/core-workflows` (`91b13310`). So the ownership question in the bottom line is no longer
hypothetical: this lane has one commit in that file.

What the change is (full diff in `AI-ROOTS-196.md` §2/§3 and in the commit): the nine AI root names moved
ahead of the stub catch-all in `dispatch`, so they reach `crate::ai::dispatch` instead of
`stub_root_value`. `STUB_ROOTS` keeps its nine entries because `metadata/api.rs:608` and
`operation_kind.rs:161`/`:189` read that table to declare the roots — deleting them would undeclare the
schema, which is the opposite of the goal.

If `feature/core-workflows` re-touches the same match arm, merge notes:
- the AI arm must stay ahead of `name if super::service::stub_root(name).is_some() => stub_root(ctx).await`;
- dropping the local `if ctx.is_query` guard on `chatThread` is safe: a kind mismatch is rejected before
  `dispatch` reaches any handler, from the `STUB_ROOTS` kind declaration. Measured identical on the pre-fix
  binary, this lane's binary and the reference — `mutation { chatThread(id: $id) { __typename } }` gives
  `Cannot query field "chatThread" on type "Mutation".` and `query { stopAgentChatStream(threadId: …) }`
  gives `Cannot query field "stopAgentChatStream" on type "Query".`;
- the null-collapse block after the match still applies `project()` to real non-null AI payloads;
- the pin is `metadata::api::handlers::ai_root_routing_tests`, which fails if a root returns the stub body
  *or* if its document is rejected before execution (the vacuity guard).

Two measured follow-ups this lane did NOT take, both outside its region:

1. `metadata/api/selection.rs:12074-12082` — a quoted string at an enum position loses the reference's
   suggestion clause. Reference: `Enum "RunAgentMessageRole" cannot represent non-enum value: "user". Did
   mean the enum value "user"?` Port: same sentence without the clause. The builder already exists at
   `selection.rs:11788` and is used by the sibling branch at `:12084`. Existing pins that assert the
   current wording: `:14851`, `:14863`, `:14869` — they need re-measurement against the reference, not a
   blind update. Captures: `reference-quoted-enum.json`, `post-fix-port-quoted-enum.json`.
2. `/metadata` multi-error ordering: `query { chatThread { __nuke } }` produces the reference's two
   messages in the opposite sequence (the port validates arguments before selections). Same set, different
   order, predates #196. Captures: `reference-declared.json`, `post-fix-port-declared.json`.

Reproducing this lane's measurements and gate legs:

```
export CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge          # the script also needs the relative path
mkdir -p rust/target && ln -sfn "$CARGO_TARGET_DIR/debug" rust/target/debug   # test-workspace.sh hardcodes ./target/debug/nudge-server
cd rust && cargo test -j 2 -p nudge-server --lib ai_root_routing_tests -- --test-threads=1 \
  # needs NUDGE_TEST_DATABASE_URL + TEST_REDIS_URL + TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15
bash rust/tools/test-workspace.sh          # refuses to start while port 3040 is held by another harness run
```

The routing arm follows the file's existing idiom: the sibling domain dispatchers
(`validation_rules::dispatch` at `handlers.rs:134`, `page_layouts::dispatch` at `:211`, `menus::dispatch`
at `:224`, `roles::dispatch` at `:237`, `collections::dispatch` at `:243`, `chart_data::dispatch` at `:245`)
are all multi-name alternation arms placed ahead of the same `stub_root` catch-all. There is exactly one
catch-all in the file, so `/rest/metadata` inherits this fix through its `/metadata` facade.

The pin test in `handlers.rs` reads `STUB_ROOTS` itself, so it constrains two things the next editor of
this file may otherwise undo:

- Every one of the nine names must stay declared in `STUB_ROOTS`. The test rebuilds the expected stub body
  from `service::stub_root(root)` and `service::stub_root_value(return_type)` and fails with "is not
  declared in `STUB_ROOTS`, so this pin no longer proves a routing gap" if an entry is deleted. Deletion is
  the wrong convergence move anyway: `metadata/api.rs:608` and `operation_kind.rs:161`/`:189` take the
  declaration and the operation kind from that same table, so removing an entry undeclares the root.
- The field selection on each object root must keep at least one field beyond `__typename`. The stub's
  answer is projected over the selection, and a `__typename`-only projection is byte-identical for the stub
  and for a resolver that reports a failed generation, so such a probe passes without proving anything.
  The test states that as its own failure condition.
