# #304b — the answering arm behind `__Type.possibleTypes` (core-introspection, 2026-12-04)

Lane `feature/core-introspection`, sole owner of `rust/crates/server/src/query/**`. Producer is
meta-converge's `union_member_types` (#304a). Base merged for this batch: `79ec2578`, merge commit
`71a1cfd1`.

## What changed — one `.rs` file

`rust/crates/server/src/query/entry/graphql.rs`, `168` added / `1` removed:

| site | what |
| --- | --- |
| `:41` | `use crate::metadata::api::selection::union_member_types;` — the first import of `metadata::api::selection` into `graphql.rs` |
| `:5640`-`:5658` | the `"possibleTypes"` arm, previously `"possibleTypes" => Value::Null,` at `:5639`: gate on `kind == "UNION"`, take the name, `union_member_types(name)`, then one `introspect_type` object per member so the client's own subselection decides the member shape, `.map(Value::Array).unwrap_or(Value::Null)` |
| `:7820` | pin `the_possible_types_leg_answers_the_declared_union_and_stays_null_for_other_kinds` |
| `:7963` | test helper `declared_type_answer(name, kind, query)` — parses a document, selects the operation and answers through `introspect_type` for a synthetic spec |

Nothing under `metadata/**`, and no change to `rust/UI_PARITY.md`, `rust/FEATURE-PARITY.md`,
`rust/tools/**`. The meta-type declaration `meta_field("possibleTypes", "[__Type!]", &[])` at `:4320`
already existed, so no meta-type shape moved.

## Pin legs

| leg | line | assertion |
| --- | --- | --- |
| membership | `:7830` panic, legs `:7842`/`:7850`/`:7859` | sorted member names of each union equal the lists the reference answers today: `CommandMenuItemPayload` 2, `PageLayoutWidgetPosition` 3, `WidgetConfiguration` 29 |
| registry sum | `:7894`-`:7896` | the three lengths add to `34`, the whole `UNION_REGISTRY` |
| member shape | `:7911` | a `possibleTypes { kind name }` leg — every entry answers `kind == "OBJECT"` and a string `name` |
| non-union kinds | `:7916`-`:7927` | `Person`/OBJECT, `BarChartConfiguration`/OBJECT, `String`/SCALAR, `WorkflowRunInput`/INPUT_OBJECT each answer `null` |
| name collision | `:7938`-`:7944` | the three union names declared with kind OBJECT answer `null` — kind, not name, decides |

Membership compares sorted lists deliberately: the reference's `possibleTypes` order is its declaration
order, the port registry order is alphabetical, so an ordered golden here would turn red the day
meta-converge fixes the registry order. Order is the producer's contract, not the arm's.

## Flip proof — four flips, each biting a different leg

`FLIP-MARKERS.txt` holds the raw markers; `flip-and-gate.sh` is the script that produced them. A flip
counts only if its literal matches exactly once (`FLIPn_HITS=1`), the red log has zero `^error[` lines,
and the restore is byte-exact (`cmp -s` against the pre-flip copy).

| flip | break | hits | red rc | `^error[` | panics | restore | green rc | leg that bites |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| FLIP1 | `.and_then(\|name\| union_member_types(name))` → `None::<Vec<&'static str>>` | 1 | 101 | 0 | 1 | exact | 0 | `:7830` — `CommandMenuItemPayload answers no possibleTypes: {"possibleTypes":null}` |
| FLIP2 | `.unwrap_or(Value::Null)` → `.unwrap_or_else(\|\| Value::Array(vec![]))` | 1 | 101 | 0 | 1 | exact | 0 | `:7927` — `Person declared OBJECT answered possibleTypes: {"possibleTypes":[]}` |
| FLIP3 | member spec `{"kind":"OBJECT","name":m}` → `{"name":m}` | 1 | 101 | 0 | 1 | exact | 0 | `:7911` — `left: Null`, `right: String("OBJECT")` |
| FLIP4 | `.filter(\|kind\| kind.as_str() == Some("UNION"))` → `.filter(\|_kind\| true)` | 1 | 101 | 0 | 1 | exact | 0 | `:7944` — the collision leg sees the member list leak through an OBJECT kind |

`PRE_RC=0` before the suite and every `FLIPn_GREEN_RC=0` after the restore. No assertion was changed to
make a leg pass and no timeout was raised. Two earlier candidates were rejected rather than reported: a
`.and_then(\|_name\| None)` break that failed to compile (`error[E0282]`, a fake red) and a
`.unwrap_or(Value::Null),` break matching 13 sites.

## Gate legs (targeted only)

| leg | verdict |
| --- | --- |
| pin alone | `test result: ok. 1 passed; 0 failed; 2602 filtered out` |
| `query::entry::graphql::tests` module, private DB + private redis `:6411` | `MODULE_RC=0`, **74 passed / 0 failed / 0 FAILED lines**, 12.45 s, `MODULE_START=2026-12-04T07:21:46Z` |
| `cargo fmt -p nudge-server -- --check` | `RUSTFMT_RC=0`, `RUSTFMT_DIFF_LINES=0` |
| `cargo clippy -j 2 -p nudge-server --lib -- -D warnings` | `CLIPPY_RC=0`, `CLIPPY_CHECKING_LINES=1`, `CLIPPY_WARNING_LINES=0`, `CLIPPY_ERROR_LINES=0` |
| disk | `avail_kb=52742316` |

`rust/tools/test-workspace.sh` was not run (port `3040` is the gate mutex). The test binary from my own
target dir was killed right after each measurement.

## Reference measurement — the brief's premise expired

The brief said every two-sided leg was unmeasurable because `:3001` was down. It is up again:
`http 200`, docker socket ping `200`, and a stored access token is still alive. Captured read-only
(every document is a query, the reference database is never written), in
`possible-types-pair-2026-12-04.json`; `capture-reference-reachability-304b.py` records the auth state
that produced it.

| leg | measurement |
| --- | --- |
| reference `/metadata __schema{types}` (authenticated) | `730` types — `OBJECT 378`, `INPUT_OBJECT 225`, `ENUM 112`, `UNION 3`, `SCALAR 12`; the union names are exactly `CommandMenuItemPayload`, `PageLayoutWidgetPosition`, `WidgetConfiguration` |
| reference `/metadata __type(name:"WidgetConfiguration")` | `kind=UNION`, `possibleTypes` = 29 objects, requested keys `kind`/`name` |
| reference `/metadata __type(name:"PageLayoutWidgetPosition")` | `kind=UNION`, 3 objects |
| reference `/metadata __type(name:"CommandMenuItemPayload")` | `kind=UNION`, 2 objects |
| reference `/metadata __type` non-unions | `BarChartConfiguration` → OBJECT, `possibleTypes: null`; `PageInfo` → OBJECT, `possibleTypes: null`; `Person` → `__type: null` |
| reference `/graphql __schema{types}` (authenticated) | `664` types, **zero** `UNION` |
| reference `/graphql __type(name:"WidgetConfiguration")` | `__type: null` — the core plane does not publish these names |
| reference `/metadata` unauthenticated | `__schema` and `__type` both refused: `GraphQL introspection has been disabled, but the requested query contained the field "__schema"` / `"__type"` |
| `POST /rest/auth/sign-in` | `403`, `/auth/sign-in` `404` — a fresh reference token is not mintable from this lane, the live one came from a stored file |

Membership against the port `UNION_REGISTRY`:

| union | port | reference | set equal | order equal |
| --- | --- | --- | --- | --- |
| `CommandMenuItemPayload` | 2 | 2 | yes | **no** |
| `PageLayoutWidgetPosition` | 3 | 3 | yes | **no** |
| `WidgetConfiguration` | 29 | 29 | yes | **no** |

No port-only and no reference-only member. Reference order is declaration order
(`WidgetConfiguration`: `Aggregate, StandaloneRichText, Pie, Line, Iframe, Bar, Calendar, …,
WorkflowVersion`; `PageLayoutWidgetPosition`: `Grid, VerticalList, Canvas`; `CommandMenuItemPayload`:
`Path, ObjectMetadata`); the port registry is alphabetical.

## Wire reachability of this arm today

Both planes captured against the lane server on `:3091` (that process runs the #288 build; no rebuild
was needed because the arm changes no wire answer — see the two core-plane rows below):

| leg | port | reference |
| --- | --- | --- |
| `/graphql __schema{types}` | `632` types, zero `UNION` | `664` types, zero `UNION` |
| `/graphql __type(name:"WidgetConfiguration")` | `__type: null` | `__type: null` |
| `/metadata __type(name:"WidgetConfiguration"){ kind possibleTypes }` | `kind=UNION`, `possibleTypes: null` | `kind=UNION`, 29 objects |
| `/metadata __schema{types}` | refused with the introspection-disabled message | answered, `730` types |

So the coordinator's and meta-converge's coordinate `"possibleTypes" => Value::Null` at
`query/entry/graphql.rs:5617` was stale twice over: the arm sits at `:5639` on this tip, and it is the
**core-plane** resolver — the live `/metadata` answer comes from `metadata/api/selection.rs:12920`
(the `_ => Value::Null` fall-through inside `introspection_type_answer`), reached from
`metadata/api.rs:245`, which is meta-converge's `metadata/api/**`.

## Rows this batch opens or unblocks

| row | status | where the fix sits |
| --- | --- | --- |
| `/metadata __type(...).possibleTypes` answers `null` for all three unions | OPEN, now measurable two-sided with goldens in this artifact | `metadata/api/selection.rs:12920` — meta-converge owns `metadata/api/**` |
| union member ORDER differs from the reference on all three unions | OPEN | `selection.rs:2621` `UNION_REGISTRY` declaration order. Meta-converge's #304a pin also freezes the current order (its `f5 .rev()` flip), so both pins move together; mine is order-agnostic by design |
| port `/metadata __schema` refuses an authenticated request the reference answers with 730 types | OPEN | meta-converge's introspection guard, not `query/**` |
| reference-side `possibleTypes` values ("blocked on the reference" in `meta-converge/LEDGER-ROWS.md:316`) | now MEASURED | this artifact; no reference write was needed |
| `Person` does not resolve by name on the `/metadata` plane | matches | measured equal both sides |
| core plane publishes zero unions | matches | measured equal both sides, so the new arm stays dormant on `/graphql` by contract |
| interfaces' `possibleTypes` (implementors) | OPEN by construction | no interface registry on the port |

## Coordinates that moved

The differ anchors on `const CORE_ROOT_FIELDS:` — now `query/entry/graphql.rs:3678` (the published
ledger row anchors `3655` from an older tip). `api-surface-diff.py:313-314` derives `portFileLine` from
that literal at measure time, so the differ self-heals; only hand-written ledger prose needs the splice.
