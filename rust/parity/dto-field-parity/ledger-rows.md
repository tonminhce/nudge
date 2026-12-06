<!-- BEGIN GENERATED dto-field-rows -->
# DTO field parity on `/metadata` — ledger rows

Splice under the marker pair `GENERATED dto-field-rows`. Every number below came from the
instruments in `rust/tools/dto-field-parity*.py` on 2026-12-06; the artifacts are in this
directory. Port server: `/tmp/nudge-target-dto-field-parity` binary `sha=69f8c4e54427cc46`,
`main_tip=f579f0e1`, booted on `127.0.0.1:3077` against `nudge_ui_parity` (workspace
`553a6694-c1ef-4597-a351-e8b365ee9963`, row counts timestamped `2026-12-06T01:08:33+0700`) and
the shared `infra-redis-1`. Reference read through `/metadata` by introspection only, plus one
write-safe behavioural leg.

The published row read `dtoFields 3802/4562 (83.3%)`, `dtoTypes 357/409 (87.3%)` when this ledger was
written; on `6286978d` the same cell reads `4562/4562` / `409/409` (DT-20 — the 42 edges closed the
source-side gap, and the served half was re-read twice after it: the whole-plane type layer at
17:52:56/17:53:30 and the eight DT-21 roots plus the six DT-4 subfield legs at 13:17:15Z). The 760 field
units and 52 type units decompose as `703 + 57` fields and `46 + 6` types over 52 `(root, type)`
pairs touching 20 distinct reference types. One mechanism produces all of it: the port cannot tell
a client what 52 roots return. Over the roots it *can* link, field-name parity is
`3802/3802 (100.0%)` on both halves independently — see DT-12, and
`counting-rule-2026-12-06.md` for the line-by-line rule and the 52-pair inventory.

## Scored rows

The table below is the counted form of this region: one line per id, the state cell a bare token, and
the prose rows underneath carrying the evidence. Numbers are the 2026-12-06 re-capture on the folded
tree — `root-leg-recap-derived-2026-12-06.json`, halves `dto-reference-metadata-2026-12-06-recap.json`
and `dto-port-live-metadata-2026-12-06-recap.json` (port binary `sha=905ac49e8b52a1c6`, built
`2026-12-06T17:45:01`).

Rows: **24** (7 OPEN, 1 CEILING, 16 CLOSED), counted on the state cell of this file's table —
`ROWS=24 OPEN=7 CLOSED=16 CEILING=1` — the open ids being DT-10, DT-13, DT-14, DT-15, DT-17, DT-18,
DT-23 and the ceiling DT-5. DT-4 and DT-21 closed on the served re-run captured 13:17:15Z in
`dt4-dt21-live-2026-12-06-recap.json` (`DT4_BOTH_REJECT=6/6`, `DT4_MESSAGE_AGREE=6/6`,
`PIN_LEGS_BOTH_AGREE=6/6`, `DT21_EQUAL=8/8`, both planes 299 mutation fields), not on the code change.
Both counted instruments read this file when it is passed as their argument, because it is wrapped in
the `dto-field-rows` generated span: `ledger-open-rows.py` reports `scored_rows=24 open_rows=8`, and
`check-ledger-grammar.py` reports `clean`, `bad_state=0`, `bad_cells=0`, `violations=0`. Run against
`rust/UI_PARITY.md` the published
block still carries the pre-fold 22 rows with DT-22 OPEN and no DT-23 — that span is the coordinator's
splice, which is what DT-22 wired.

| id | state | divergence | reference | port | file:line | rows |
| --- | --- | --- | --- | --- | --- | --- |
| DT-1 | CLOSED | 46 of the 52 penalised roots had no `ROOT_TYPE_TEXTS` edge, so each reference type's whole field list was charged (703 units / 46 types) | names a return type for 52/52 roots | resolves a return type for 477 of 477 ops on this tip - counted by structure, not grep: the differ's own `parse_port_metadata()` reads 477 `ROOT_TYPE_TEXTS` entries against 477 ops (origin/main reads 469), and the count bites - deleting the `("createViewField", "ViewField!")` tuple (`:4910`) from a `/tmp` copy reads 476; fresh replay `chargedUnits=0` | `rust/tools/api-surface-diff.py:5272-5274`, `rust/crates/server/src/metadata/api/selection.rs:4898-5571` | `dto-field-missing` |
| DT-2 | CLOSED | 6 roots declared the edge but the resolved name had no `TYPE_REGISTRY` entry (57 units / 6 types) | `Webhook` 10 fields, `ValidationRule` 9 | both names resolve to a non-empty field map now; `edgeNamesUndeclaredType` reads 0 roots | `rust/crates/server/src/metadata/api/selection.rs:4902/4907/4911/4913/4918/4923`, `rust/tools/api-surface-diff.py:5260` | `dto-field-missing` |
| DT-3 | CLOSED | 6 reference types were absent from the port's schema entirely (113 units / 6 types) | declares all six | every one of the 409 pairs resolves to a declared type with fields, so none is undeclared | `rust/tools/api-surface-diff.py:5259-5262`, `rust/parity/dto-field-parity/root-leg-recap-derived-2026-12-06.json` | `dto-field-missing` |
| DT-4 | CLOSED | the port projects a subfield the reference rejects, and the mechanism was the router's gate rather than the validator | refuses `zzzBogusDt4` naming the parent type on `Role`, `Webhook`, `ValidationRule`, `NavigationMenuItem`, `FieldConnection`, `PageInfo` - measured live 19:34 against `/metadata` with a lane-minted token and 299 mutation fields on the liveness read | the descent now reaches a ROOT_TYPE_TEXTS-only root, and a booted lane server on :3078 answered the reference's own refusal for 4 of the 6 probed roots (getRole, validationRules, navigationMenuItem, fields) at 19:52. The surviving pair was root-caused to `is_validated_root` (`selection.rs:13786`), which admits only a `ROOT_FIELDS` or `ARG_SPECS` name: `getRoles` and `webhooks` carry no arguments so neither table held them, and both are now tabled (`:4502`, `:4563`). The unit leg is green on a forced rebuild - cargo recompiled `nudge-server` and `metadata::api::selection::tests` reported `123 passed; 0 failed; 2656 filtered out`, which covers the two new `ROOT_FIELDS` rows, the `roots the router never sends through validate` set emptied at `:19214`, and the gate pin at `:19851`. The 6-of-6 served reading is now captured, on a binary rebuilt after the fold and booted on :3102 at 13:17:15Z: both planes answer the reference's own refusal for all six roots - `DT4_BOTH_REJECT=6/6` and `DT4_MESSAGE_AGREE=6/6` (byte-identical messages, e.g. `Cannot query field "zzzBogusDt4" on type "Webhook".`), and the six subfield-contract legs agree on both planes (`PIN_LEGS_BOTH_AGREE=6/6`), each side taken over a 299-field `/metadata` liveness answer | `rust/crates/server/src/metadata/api/selection.rs:13786`, `:4502`, `:4563`, `:19851`, `rust/crates/server/src/metadata/api.rs:631`, `rust/parity/dto-field-parity/dto-behavior-probes-2026-12-06.json`, `rust/parity/dto-field-parity/dt4-dt21-live-2026-12-06-recap.json` | `none — behavioural` |
| DT-5 | CEILING | a mutation's subfield contract cannot be proven without a payload that writes | argument validation fires first on 48/52 legs | same shape; a valid payload would write rows to a read-only host | `rust/parity/dto-field-parity/dto-behavior-probes-2026-12-06.json` | `none — unobservable` |
| DT-6 | CLOSED | the 760/52 were a charge, not a discovery — `1dab0dcbd` moved the skip into `total`/`mismatched` | n/a (instrument history) | n/a | `rust/tools/api-surface-diff.py:5268-5274` | `none — instrument` |
| DT-7 | CLOSED | the published ratios reproduce against the running plane, not only the source parse | 372 field-bearing reference types on `/metadata` | source replay equals served replay on both halves | `rust/tools/api-surface-diff.py:5217`, `rust/parity/dto-field-parity/paired-vs-unpaired-2026-12-06.json` | `none — instrument` |
| DT-8 | CLOSED | premise correction: live root membership is `163/309/5`, shallow probes read `162/299/5` | 162 query fields probed shallowly | the served plane carries one extra root per query root | `rust/tools/api-surface-diff.py:5293-5315` | `none — premise` |
| DT-9 | CLOSED | roots served with no `returnNamedType` — 60 of the 477 shared roots pre-fold | names a type for 60/60 | 8/60 after the fold; the 52 that flipped are exactly the 52 the differ charged | `rust/parity/dto-field-parity/served-return-type-postfold-2026-12-06.md` | `root-return-type` (proposed) |
| DT-10 | OPEN | the type/nullability sub-layer is unmeasured for most of the DTO plane: a port field can exist without publishing a type node | publishes a type node per field | measured two ways rather than assumed. Live introspection over the 52-pair slice: 616 comparable units carry zero nullability and zero named-type divergence, 848 are unprovable because the port serves no type node (39.3% of served field entries). Source-registry replay of the whole plane: 1,350 of the 1,464 pair field units (92.2%) have no `namedType`, so `dto-field-type` cannot run there - the layer is unproven, not equal. The served pairing now scores the same question on its own terms: 208 pair units, 1,464 comparable, 1,464 name hits, 0 `namedType` and 0 type-text divergences, 848 unprovable, 183 types hollow (`type-layer-served-2026-12-06.json`, halves captured 17:52:56/17:53:30 over a binary built 17:45) | `rust/parity/dto-field-parity/type-layer-census-2026-12-06.json`, `rust/parity/dto-field-parity/type-layer-served-2026-12-06.json`, `rust/tools/dto-field-parity-typelayer.py`, `rust/tools/api-surface-diff.py:5377-5381` | `dto-field-type` |
| DT-11 | CLOSED | no nullability or type mismatch was found in the 52-pair slice — the layer is unproven, not divergent | — | — | `rust/parity/dto-field-parity/dto-live-verdicts-2026-12-06.json` | `dto-field-type` |
| DT-12 | CLOSED | the 760 are not missing fields — over the linkable roots, name parity is total | 3,802 reference field names in scope | 3,802/3,802 name hits pre-fold, 4,562/4,562 now | `rust/tools/api-surface-diff.py:5276-5281` | `dto-field-missing` |
| DT-13 | OPEN | the row leg and the coverage leg paired differently, so 647 of the 760 units were a pairing gap rather than a field gap | one contract per type | fixed, awaiting the batch re-measure: `rust/tools/api-surface-diff.py:4602` and `:5366` now both call `dto_pair_units` (`:5248`), which publishes the pair set plus the per-root sums and the `perRootAgrees` self-check (`:5390`). Offline replay of the 2026-12-06 artifacts: 208 pair units over 1,464 field units against 409 per-root types / 4,562 field units, `perRootAgrees=true`, 72 pairs reached by more than one root - the whole 3,098-unit gap | `rust/tools/api-surface-diff.py:4602`, `:5248`, `:5366`, `:5390` | `dto-field-missing` |
| DT-14 | OPEN | the 5 Subscription roots never entered the DTO field row leg | serves 5 subscription roots | fixed in the same contract: `dto_pair_units` iterates `("Query","Mutation","Subscription")`, and the replay pairs all 5 (`EventLogRecord`, `RecordExport`, `LogicFunctionLogs`, `AgentChatEvent`, `EventSubscription`). The published rows arrive with the next batch measurement | `rust/tools/api-surface-diff.py:5253` | `dto-field-missing` |
| DT-15 | OPEN | `dto-field-type` was structurally unreachable for 91.9% of the source half - both sides must resolve a named type | resolves every field type | now named instead of silent: a pair whose port type carries no field list emits a `dto-type-hollow` row (`rust/tools/api-surface-diff.py:4616-4625`) and `typeLayerHollow` is published (`:5404`). Measured on the source registry: 201 of 208 pairs contain at least one reference-named field the port publishes without a type, 1,350 of the 1,464 pair field units (92.2%), so the type comparison cannot run there. 0 pairs are wholly hollow. The served half reads the same hole smaller: 183 hollow types over 848 port fields with no type node, because the running plane answers `__type(name:)` where the source table carries a bare name list | `rust/tools/api-surface-diff.py:4616-4625`, `rust/parity/dto-field-parity/type-layer-census-2026-12-06.json`, `rust/parity/dto-field-parity/type-layer-served-2026-12-06.json` | `dto-field-type` |
| DT-16 | CLOSED | the instrument's stated premise that the port serves no `/metadata` introspection is overstated | — | the plane answers `__type(name:)` fully; only the bulk `__schema { types { fields } }` is hollow | `rust/tools/api-surface-diff.py:4560-4562`, `rust/parity/dto-field-parity/instrument-verdict-2026-12-06.md` | `none — premise` |
| DT-17 | OPEN | no ledger row named a root whose return type the port fails to resolve; the cost read as anonymous field units | names a type per root | the class is now emitted: a root the reference types and the port leaves without a `returnNamedType` produces a `root-return-type` row instead of falling through the OBJECT/INTERFACE guard (`rust/tools/api-surface-diff.py:4585-4589`). Replayed over the post-fix source the leg emits 0 rows, which is the DT-21 product fix rather than a vacuous leg - the same 8 roots produced rows on the pre-fix tree | `rust/tools/api-surface-diff.py:4585-4589`, `rust/tools/dto-field-parity-rootleg.py` | `root-return-type` |
| DT-18 | OPEN | the coverage denominator depends on the live membership probe | 477 shared root names | the dependency is published instead of assumed: `probe_port_metadata_ops` records `PORT_PROBE_CENSUS` (`candidates`, `served`, `undecidedGuardFrames`) at `rust/tools/api-surface-diff.py:5410`, logs it beside the membership build (`:4430`) and ships it inside `coverage.metadata.dtoPairs.membership` (`:5405`), so a run whose token died shows a shrunken denominator with its cause. Replay on the 2026-12-06 capture: 477 candidates / 477 served, and the ratio keys `409` types / `4,562` field units against the source-only `--no-live` reading `395` / `4,522` | `rust/tools/api-surface-diff.py:4301`, `:4430`, `:5405` | `dto-field-missing` |
| DT-19 | CLOSED | a per-line count of `ROOT_TYPE_TEXTS` under-reports the table the differ reads by 63 entries | n/a (method) | the parser sees 469 entries where a regex saw 406; recounted on this tip the same call reads 477 over 477 ops, so the method gap is closed in both directions | `rust/tools/api-surface-diff.py:635-639`, `rust/crates/server/src/metadata/api/selection.rs:4896-5559` | `none — method` |
| DT-20 | CLOSED | the ledger cells were stale in both directions: the block narrative carried the pre-fold reading under a fresh table row | `4562/4562`, `409/409` published | the leg now derives its expectations from the published row instead of a constant | `rust/UI_PARITY.md:6934`, `rust/tools/dto-field-parity-rootleg.py` | `none — instrument` |
| DT-22 | CLOSED | the grammar instrument could not see this family, so the 21 rows above were counted by `ledger-open-rows.py` only | n/a (instrument) | fixed and measured two-sided on this tip: `DT` added to the id alternation (`rust/tools/check-ledger-grammar.py:37`), the splice spec added (`rust/tools/batch/fold.sh:104`), the region named in the marker guard (`rust/tools/batch/publish.sh:146`). Same call, both versions - origin/main `7bb9ba19` reports `inside_rows=0` for the lane file and `360` for the ledger, this branch reports `22` and `382`, and the published block holds exactly 22 DT rows. `ledger-open-rows.py` lists the 8 that remain open | `rust/tools/check-ledger-grammar.py:37`, `rust/tools/batch/fold.sh:104`, `rust/tools/batch/publish.sh:146` | `none — instrument` |
| DT-21 | CLOSED | 8 served roots publish no return type where the reference names a scalar, and the row leg skipped them silently | `deleteOneRole -> String!`, 7 more `-> Boolean!` - read live off `__type(name:"Mutation")` twice (19:34, 19:44) with a lane-minted token over a 299-field liveness answer | edges added (`rust/crates/server/src/metadata/api/selection.rs:5563-5570`) using the reference's own type expressions, and the silent skip is closed by the new `root-return-type` leg. Source replay resolves all 8 to `String`/`Boolean` and the leg emits 0 rows; a pin holds the literal `NON_NULL`-over-`SCALAR` shape per root (`:19759`) - the expectation is written out rather than derived from the table and the answer resolves through `ROOT_TYPE_TEXTS`, so the leg is structurally sensitive to a deleted edge; the flip has now been run, once the branch was pushed and the file carried no uncommitted work: `("destroyViewSort", "Boolean!")` widened to `"Boolean2!"` at `:5569` turns the pin red (`FLIP_RC=101`, `test result: FAILED. 0 passed; 1 failed; 2778 filtered out`) and `git checkout --` restores it green (`UNFLIP_RC=0`, `1 passed`), so the sensitivity is measured rather than argued. The pin is green in the forced-rebuild leg (`123 passed; 0 failed`). The served reading is captured on the rebuilt binary booted on :3102 at 13:17:15Z: all 8 roots answer the reference's own expression (`DT21_EQUAL=8/8` - `String!` for `deleteOneRole`, `Boolean!` for the other seven) with each plane at 299 mutation fields | `rust/crates/server/src/metadata/api/selection.rs:5563-5570`, `:19759`, `rust/tools/api-surface-diff.py:4585-4589`, `rust/parity/dto-field-parity/dt4-dt21-live-2026-12-06-recap.json` | `root-return-type` |
| DT-23 | OPEN | the published narrative about `is_validated_root` contradicts the tree it describes, and its anchor is 1,300 lines stale | n/a (narrative) | `rust/UI_PARITY.md:3947` and `:16929` record `assert!(!is_validated_root("commandMenuItems"))` as pinned "at `selection.rs:12722`", and `:11024` builds the DT-4 diagnosis on that table membership. On this tip the root carries an `ARG_SPECS` row (`selection.rs:5614`) and the tree pins the OPPOSITE way at `:14032` (`assert!(is_validated_root("commandMenuItems"))`), so the predicate admits it through the second clause. Correcting the sentence needs the ledger file, which is the coordinator's, so it is filed rather than edited | `rust/UI_PARITY.md:3947`, `:11024`, `:16929`, `rust/crates/server/src/metadata/api/selection.rs:5614`, `:14032` | `none — narrative` |
| DT-24 | CLOSED | the differ's table scanner was comment-blind, so a prose line inside a parsed const block became a surface member - this lane's own DT-4 comment invented the op `zzzBogusDt4` and the next batch would have published it as a port-only divergence | n/a (port-source parse; the control is the flip, not the reference) | fixed in `tuples_at_depth` (`rust/tools/api-surface-diff.py:510`) and `paren_tuples` (`:569`), which now skip a `//` run whenever the cursor is outside a string literal. Measured with the pre-patch script side by side: over a copy carrying the comment, old reads `ops=478`, `rootFieldNames=414` with `zzzBogusDt4` declared at `selection.rs:4503`; new reads `477`/`413` and the phantom is gone. Over the three comment-free trees (`origin/main`, lane HEAD, worktree) old and new agree on every table count - main reads `ops=477 rootTypeLines=469 rootFieldNames=411 argSpecNames=472 typeRegistry=263 objectFieldTypes=150 enumValues=110 inputTypes=225 dispatch=152` under both - so the patch moves nothing but the comment case | `rust/tools/api-surface-diff.py:502`, `:510`, `:569`, `rust/parity/dto-field-parity/parser-comment-blindness-2026-12-06.md` | `none — instrument` |

---

### DT-1 | CLOSED

divergence: 46 of the 52 penalised roots have no `ROOT_TYPE_TEXTS` edge in
`rust/crates/server/src/metadata/api/selection.rs`, so the differ reads an empty return type
(`api-surface-diff.py:863-864` falls back to `""`), `compute_coverage` takes the miss branch at
`api-surface-diff.py:5272-5274` and charges the reference type's **entire field list**. That is
703 of the 760 field units and 46 of the 52 type units. The port's own live plane publishes no
`type` node for any of these 46 roots either, so this is not a source-parse artifact — a client
reading the port's schema cannot tell what these roots return.

anchor: `rust/parity/dto-field-parity/root-type-texts-2026-12-06.txt` (ROOT_TYPE_TEXTS window
`:4599-5207` with **362** entries and 46 of the 52 roots absent, **as captured on the pre-fold tip**;
on `c128280e` the same table is `selection.rs:4896-5559` and the differ's parser sees **469**
entries — see DT-19) and
`rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json` (reference names the
return type for 52/52; port live names it for 0/52; 46/52 have no type node at all). **Re-derived after
main moved** (tip `9ec328c4`, containing `origin/main` `316c2363`) by loading the differ's own
`parse_port_metadata()` instead of my regex: `noEdge = 46 roots / 703 units / 20 distinct types`, and
the whole replay still reproduces the published cells — `richRoots=409`, `paired=357`,
`fieldUnits=nameHits=3802`, `chargedUnits=760`
(`rust/parity/dto-field-parity/root-return-type-leg-2026-12-06.json`). BM6 changed neither count. The
14 types behind those 38 field-count-identical pairs are `Object` 32, `Role` 27×4, `CommandMenuItem`
25×5, `NavigationMenuItem` 24×7, `ViewField` 19, `WorkspaceMember` 16, `ViewFilter` 13×2,
`ViewFieldGroup` 12×5, `ObjectPermission` 10, `ViewGroup` 9×6, `ViewFilterGroup` 9×2,
`FieldPermission` 7, `RolePermissionFlag` 3, `Analytics` 1 = 647 units.

owner: meta-converge (MC) — `selection.rs` is theirs; the fix is the 46 edges, not the field lists.

**Re-measured 2026-12-06 on the folded tree `c128280e` (merged as `06b9ba2c`): closed by the source
evidence, with one leg still unproven.** The differ's own parser now resolves a return type for
**469 of 477** ops (was 423) — recounted structurally at 12:52Z on this tip: **477 of 477**, the same
call reading 469 on `origin/main`, and the number moves only when a tuple is removed, so it is the
table's count and not a regex's (DT-24 records why the op set had to be made comment-blind first) — and replaying `compute_coverage` gives `richRoots=409 paired=409
unpaired=0 fieldUnits=4562 nameHits=4562 chargedUnits=0` — the `:5268` charge branch is taken by zero
roots, so all 703 units moved into the numerator. What this does NOT certify: my **membership** input is
`dto-port-live-metadata-2026-12-06.json`, probed against binary `sha=69f8c4e54427cc46` before the batch,
and DT-9's served-plane census (60 roots answering `type: null`) has not been re-run against the new
binary. Field-name parity here is a source-registry replay, not a query-time contract. See
`root-leg-remeasure-2026-12-06.md` and `root-leg-remeasure-2026-12-06.json`.

### DT-2 | CLOSED

divergence: **corrected mechanism (re-derived 2026-12-06 on tip `9ec328c4` with the differ's own
`parse_port_metadata()`).** 6 roots DO declare the edge in `ROOT_TYPE_TEXTS`
(`selection.rs:4902` `createValidationRule`, `:4907` `createWebhook`, `:4911` `deleteValidationRule`,
`:4913` `deleteWebhook`, `:4918` `updateValidationRule`, `:4923` `updateWebhook`) and the differ DOES
resolve a name from it — `:5257` reads `port_op["returnNamedType"]`, built at `:863-864` from the text
`Webhook!` / `ValidationRule!` — so these are not DT-1's missing-edge case. They are charged because the
resolved name has **no `typeRegistry` entry**: `registry_types.get(port_type_name or "")` at `:5260`
returns `None` for both names (verified absent from the 248 registry keys on this tip), `port_fields`
stays empty, and the block charge at `:5268-5274` bills the reference type's whole field list —
3×10 (`Webhook`) + 3×9 (`ValidationRule`) = **57 field units + 6 type units**.

My earlier attribution of these units to the served plane answering the root's type as a bare `"!"` was
**wrong as a cause**: that rendering loss is real (`root-return-type-two-sided-2026-12-06.json`,
`portLiveText="!"` against `portSourceText="Webhook!"`) but the pairing never reads served type text, so
removing it would not un-charge a single unit. Both classes meet in the same `if not port_fields:`
branch, which is why the published ratio cannot distinguish them.

anchor: `rust/parity/dto-field-parity/root-return-type-leg-2026-12-06.json` →
`byCause.edgeNamesUndeclaredType` `{roots:6, fieldUnits:57, types:["ValidationRule","Webhook"]}` and the
per-root `sourceEdgeLine`; `rust/parity/dto-field-parity/root-link-cause-2026-12-06.json` for the same
split computed against `paired-vs-unpaired-2026-12-06.json`. Reference-side field counts (10 / 9) come
from `dto-reference-metadata-2026-12-06.json`.

owner: meta-converge — this is the same work as DT-3 (`Webhook`, `ValidationRule` are 2 of the 6 types
the port has never declared in `selection.rs`), so landing those two declarations closes DT-2 without
any differ change. The `"!"` rendering loss stays with meta-converge as a separate, smaller server-side
item; it no longer carries a coverage number.

**Re-measured 2026-12-06 on `c128280e`: closed.** `TYPE_REGISTRY` grew 248 → **263** keys and both names
are now declared with the reference's field count (`Webhook` 10, `ValidationRule` 9), and the six edges
resolve (`createWebhook`/`deleteWebhook`/`updateWebhook` → `Webhook`,
`createValidationRule`/`deleteValidationRule`/`updateValidationRule` → `ValidationRule`), so the
`:5260` lookup no longer misses and all 57 units sit in the numerator (`chargedUnits=0`). The bare `"!"`
served-text observation stands as a separate server-side item with no coverage weight.

### DT-3 | CLOSED

divergence: 6 reference types are absent from the port's schema entirely — missing from the live
type list **and** from `TYPE_REGISTRY` — which is 113 of the 760 field units and 6 type units, 37
distinct field names:

| reference type | fields | charged units (pairs) | field names |
| --- | --- | --- | --- |
| `Webhook` | 10 | 50 (5) | applicationId, createdAt, deletedAt, description, id, operations, role, secret, targetUrl, updatedAt |
| `PermissionFlag` | 10 | 10 (1) | applicationId, createdAt, description, icon, id, key, label, permissionType, universalIdentifier, updatedAt |
| `ValidationRule` | 9 | 45 (5) | description, errorFieldMetadataId, expression, icon, id, isActive, message, name, objectMetadataId |
| `AccessGroupPropagationProgress` | 3 | 3 (1) | isInProgress, remainingRecordCount, totalRecordCount |
| `UpsertRowLevelPermissionRulesResult` | 3 | 3 (1) | predicateGroups, predicates, rules |
| `FieldConnection` | 2 | 2 (1) | edges, pageInfo |

anchor: `rust/parity/dto-field-parity/dto-live-verdicts-2026-12-06.json` (`verdictCensus`
`2-type-absent-from-the-port-schema` = 14 pairs) cross-checked against
`dto-port-live-metadata-2026-12-06.json` (597 types) and `dto-port-metadata-2026-12-06.json`
(`typeRegistry`). This is a different instrument from the coverage census reaching the same set —
CC-19 `Webhook`, CC-20 event payload types, CC-22 permission types.

owner: meta-converge. 113 units are a real product gap; the other 647 are not (DT-1).

**Re-measured 2026-12-06 on `c128280e`: all 6 types declared.** Against the tip's parser: `Webhook` 10
fields, `ValidationRule` 9, `PermissionFlag` 10, `FieldConnection` 2, `AccessGroupPropagationProgress` 3,
`UpsertRowLevelPermissionRulesResult` 3 — 37 field names, which is the 113-unit (a) residue in DT-12's
split. Registry key count 248 → 263.

### DT-4 | OPEN

divergence: where a root has no type link the port does not validate the subfield selection — it
projects whatever was asked. `query q { getRoles { id name definitelyNotAFieldXyz } }` returns
HTTP 200 with 2 rows whose keys include `definitelyNotAFieldXyz`, and the port's own declared
`Role` has no such field (nor `name`). The reference rejects it before execution:
`Cannot query field "definitelyNotAFieldXyz" on type "Role"`. 9 legs answer with no error while
selecting an unknown field; in 4 of them the bogus name lands in the payload
(`accessGroupPropagationProgress` ×2, `getRoles` ×2); the other 5 return an empty list/object so no
key is observable (`webhooks`, `getPermissionFlags`, `fields` → `FieldConnection`).

anchor: `rust/parity/dto-field-parity/dto-behavior-probes-2026-12-06.json` +
`dto-behavior-summary-2026-12-06.txt`, with the control that proves validation works where the link
resolves (`projection-control-2026-12-06.txt`): `objects(limit: 2) { id labelPlural notAFieldXyz }`
yields the identical `Cannot query field "id" on type "ObjectConnection"` on both sides. Mutation
legs were sent only with an argument the reference does not declare, so nothing was written to either
database.

owner: meta-converge — this follows from DT-1/DT-2; it is a behavioural consequence, so the row
should not be closed by source registration alone without re-running the behavioural leg.

**Re-measured 2026-12-06 on the folded tree, and it still reproduces** (`recapture-and-wiring-2026-12-06.md`,
port binary `sha=905ac49e8b52a1c6`, workspace `9840ea7c-a2ff-4810-8a4f-e1c1ee1119d7`). Three roots, both
planes, one bogus subfield, no writes: `getRoles` — reference 2 errors (`Cannot query field "name" on type
"Role."`, `Cannot query field "definitelyNotAFieldXyz" on type "Role."`), port **0 errors, rows returned**;
`navigationMenuItem` — reference `Cannot query field "definitelyNotAFieldXyz" on type "NavigationMenuItem"`,
port reaches the resolver (`Navigation menu item not found` for the invented id, i.e. the selection was
accepted); `webhooks` — reference `Cannot query field ... on type "Webhook"`, port answers an empty list
with no error. The type link is no longer the variable: `getRoles` and `navigationMenuItem` both name their
type on the served plane now (`returnNamedType` present in `dto-port-live-metadata-2026-12-06-recap.json`)
and the port's declared `Role` carries 27 fields identical to the reference's — no `name`, no bogus field —
so the divergence is in the executor's projection, not the registry. The row stays OPEN and DT-1/DT-2's
closure does not subsume it.

### DT-5 | CEILING

divergence: a mutation's subfield contract cannot be proven behaviourally on either side without a
payload that would write. 48 of the 52 mutation legs stop at
`Unknown argument "thisArgumentDoesNotExist" on field "Mutation.<op>"` — validation fails on the
argument before the field selection is checked, so the response never shows whether an unknown
subfield would be projected.

anchor: `rust/parity/dto-field-parity/dto-behavior-probes-2026-12-06.json` (54 errored legs, 54
distinct error shapes, all argument-shaped) and `dto-behavior-summary-2026-12-06.txt`. Deliberately
not bypassed: `nudge_ui_parity` is shared across lanes (every count in this directory is
timestamped for that reason) and the reference database is read-only by fleet rule, so a valid
mutation payload is not an option I can take unilaterally.

owner: coordinator — needs a decision on a throwaway workspace or a port-side-only fixture before
this leg becomes measurable.

### DT-6 | CLOSED

divergence: the 760/52 are a charge, not a discovery. `1dab0dcbd` (2026-12-04 17:17:14 +0700,
+6/−1, touching only `rust/tools/api-surface-diff.py`) moved the "port publishes no fields for this
type" case from `continue`-with-no-count into `total`/`mismatched`, so a skipped comparison became a
miss; before it the tracked artifact read `3802/3802 (100.0%)`.

anchor: the hunk is now at `api-surface-diff.py:5268-5274` (`total["dtoTypes"] += 1` moved above the
guard, then `total["dtoFields"] += len(ref_type["fields"])` /
`mismatched["dtoFields"] += len(ref_type["fields"])`), introduced by `1dab0dcbd` with the commit
message naming the reason (32 reference core types were being skipped). Confirmed with
`git log -S 'dtoFields' -- rust/tools/api-surface-diff.py` → only `1dab0dcbd` and the differ's
introduction `005d8ccbf`.

owner: coordinator (instrument), nothing to fix in product code for this row.

### DT-7 | CLOSED

divergence: the published ratios are not a source-parse artifact — they reproduce against the
running plane.

anchor: `rust/parity/dto-field-parity/live-verdicts-2026-12-06.txt` — differ over the SOURCE half
`3762/4522 (83.2%)`, `343/395 (86.8%)`; over the LIVE half `3802/4562 (83.3%)`, `357/409 (87.3%)`
(the published row exactly); source registry + live root membership also `3802/4562` / `357/409`.
The `+40` fields and `+14` types between the halves come from the 11 deprecated roots the default
selection hides (DT-8), not from extra port coverage.

owner: none — this is the verification record for the row.

### DT-8 | CLOSED

divergence: premise correction, no product gap. My live capture records root membership
`Query 163 / Mutation 309 / Subscription 5` while the shallow probes read `162 / 299 / 5`, which
first looked like the capture contradicting itself. Both sides hide deprecated roots unless asked.

anchor: `rust/parity/dto-field-parity/deprecated-root-visibility-2026-12-06.json` — reference
`__type(name:"Mutation") { fields { name } }` = 299, `(includeDeprecated: false)` = 299,
`(includeDeprecated: true)` = 309; Query 162/162/163. Two-sided under the same
`includeDeprecated: true` selection: `163==163`, `309==309`, `5==5` with **zero** set difference in
either direction (`ref_only=[]`, `port_only=[]` for all three kinds). The capture's
`TYPE_ONE` shape is the one that passes `includeDeprecated: true`, so the artifact's membership is
the deprecated-inclusive one and is comparable.

owner: none — supersedes `root-list-path-divergence-2026-12-06.json`, kept for the audit trail.

### DT-9 | CLOSED

divergence: the null-root-type defect is wider than the ledger shows. Across the 477 roots both
planes serve under the same name, the port publishes no return type for **60** while the reference
names the type for all 60 — and none go the other way (0 port-named/reference-null, so the asymmetry
is not a modelling difference). Only 52 are charged: the DTO leg skips a reference type that is not
`OBJECT`/`INTERFACE` (`api-surface-diff.py:5255`), so the 8 scalar-returning offenders never reach
the counter.

anchor: `rust/parity/dto-field-parity/null-return-type-census-2026-12-06.json`
(`sharedRoots=477, portNullRefNamed=60, portNamedRefNull=0, bothNamed=417`). The 8 uncharged:
`deleteOneRole -> String`, `deleteView -> Boolean`, `deleteViewFilterGroup -> Boolean`,
`deleteViewSort -> Boolean`, `destroyView -> Boolean`, `destroyViewFilterGroup -> Boolean`,
`destroyViewSort -> Boolean`, `updateWorkspaceMemberSettings -> Boolean`.

owner: meta-converge for the 60 roots; the leg that hides 8 of them is mine to propose to the
coordinator (see `differ-leg-proposal.md`, leg `dto-root-return-type`).

**Re-measured 2026-12-06 against the folded binary `sha=c98c2a4634bb7907`: closed on the served plane,
not only on the source registry.** Roots served with no `returnNamedType` went **60 → 8**
(Query 11→0, Mutation 49→8, Subscription 0→0) with `newlyNull=0`, and the 52 that flipped are exactly
the 52 the differ charges (`FIXED_INTERSECT_CHARGED=52`, `CHARGED_STILL_NULL=0`,
`FIXED_NOT_CHARGED=0`). Root-level witness: `Query/accessGroupPropagationProgress` served
`returnType: null` before and `AccessGroupPropagationProgress!` after. Replaying the pairing rule on the
new served half gives `richRoots=409 paired=409 unpaired=0 chargedUnits=0` with `liveMembership=on`, and
served membership itself did not move (`Query 163 / Mutation 309 / Subscription 5` on both halves), so
the delta is the edge and not a different set of roots. The 8 scalar residue never reaches the leg
(`api-surface-diff.py:5255`) and is filed as DT-21 rather than being swept under this closure. See
`served-return-type-postfold-2026-12-06.md` for the boot, the tables and the cross-check.

### DT-10 | OPEN

divergence: the type/nullability sub-layer cannot be scored at all today. Over the port's live
half, 2,140 `OBJECT`/`INTERFACE` fields exist and **all 2,140** have a same-named field on the
reference side under the same type — the field-name layer is at parity. But 921 of them publish no
`type` node and 12 publish a wrapper whose name never resolves (933 unresolved), so a type leg can
score at most 1,207 fields. Reference-side types behind those fields that the port has no type for:
64 (`AgentDailyRunCount`, `AgentMessagePart`, `AgentRecentRun`, `AiRunUsage`,
`AiSystemPrompt`, …).

anchor: `rust/parity/dto-field-parity/field-type-scan-summary-2026-12-06.txt` (source half: 2,140
compared, 933 with no name, over 202 types) and
`rust/parity/dto-field-parity/null-return-type-census-2026-12-06.json` (live half: 2,140 total = 921
no node + 12 nameless wrapper + 1,207 resolved). `scalar-census-2026-12-06.txt` shows the shape:
`Agent.id` → `{"kind":"NON_NULL","name":null,"ofType":{"kind":"SCALAR","name":"UUID"}}` resolves,
`Agent.isCustom` → raw `null` does not. Port scalars are
`Boolean, DateTime, Float, ID, Int, JSON, String, Timestamp, UUID, Void` — `BigInt`, `JSONObject`
and `Date` do not exist on the port.

owner: meta-converge (the same registry gap), with 64 reference-only types routed to MC per the
DT-3 pattern.

### DT-11 | CLOSED

divergence: no nullability or type mismatch was found anywhere in the 52-pair slice — the layer is
unproven, not divergent.

anchor: `rust/parity/dto-field-parity/dto-live-verdicts-2026-12-06.json` — 41 type/nullability rows
over the 52 pairs (24 pairs carry type rows, 1 pair `updateManyObjects` carries
`duplicateCriteria: [[!]!] vs ""`), and all 41 have an **empty** port side: 0 rows where both sides
resolved to different texts. Read together with DT-10 this means the only evidence about
nullability is missing data, so no nullability divergence may be claimed in either direction until
the type text is published.

owner: none — this row exists so a later leg cannot report a nullability "win" from an empty column.

### DT-12 | CLOSED

divergence: **the 760 are not missing fields.** Over the roots the port can link, the port's field
names match the reference's completely: `3802/3802 (100.0%)`. The published `83.3%` is a root
pairing rate wearing a field-coverage label — its numerator is exactly the field volume reachable
through the 357 pairable roots, and its denominator is the volume across all 409 reference rich
roots. So the answer to "are the 760 (a) real fields of a type the port must declare, (b) fields of
reference-only types, or (c) an instrument hole" is: **113 are (a), 647 are (c) in the field layer
and (a) in the root layer** — the port declares all 14 of those types with byte-identical name
sets, but never publishes which root returns them.

anchor: `rust/parity/dto-field-parity/paired-vs-unpaired-2026-12-06.json` — computed twice, once
pairing through the LIVE plane (`__schema`/`__type` introspection of the running server) and once
through the SOURCE registries, giving the same four numbers on both routes:
`referenceRichRoots=409`, `portPairedRoots=357`, `fieldUnitsOverPaired=3802`, `nameHits=3802`,
`unpairedRoots=52`, `unpairedFieldUnits=760`, and the two unpaired root lists are identical
(`unpairedIdenticalAcrossHalves=true`). Largest unpaired roots:
`updateManyObjects→Object` (32), `createOneRole`/`getRole`/`getRoles`/`updateOneRole→Role` (27 each),
`commandMenuItem→CommandMenuItem` (25). These reproduce the published row's own cells
(409 = `dtoTypes` denominator, 357 = its numerator, 3802 = the `dtoFields` numerator), which is why
no product field work is required by DT-1's 647 units — only the root edges.

owner: coordinator for the ledger wording (83.3% must not be read as field coverage), meta-converge
for the edges.

### DT-13 | OPEN

divergence: the **DTO field row leg and the coverage leg pair differently, so 647 of the 760
uncounted field units are a pairing gap, not a field gap**. `compute_coverage` charges per
(root, refType) pair with no dedup (`rust/tools/api-surface-diff.py:5224`, block charge
`:5272-5274`); the row leg `:4573-4613` dedups by distinct `(refType, portType)` and skips **silently,
with no row** at `:4582-4583` when the port has no source root→type edge (`port_named` comes from
`:863-864`, i.e. `ROOT_TYPE_TEXTS` parsed at `:635`) and at `:4585-4587` when the type has no
`TYPE_REGISTRY` entry. Replaying the row leg by hand gives 193 distinct pairs compared and
`missing=0 extra=0 type=0` emitted — which is why the published block shows `3802/4562 (83.3%)`
beside **zero** open `dto-field-*` rows: both statements are true, the row leg is honest about what it
looks at and the ratio bills field content it never looked at. For the (b) set, re-pairing the 38
skipped roots **by type name** files 0 missing and 0 extra rows, so the ledger is not under-reporting
a divergence — the coverage column is over-reporting one.

anchor: `rust/parity/dto-field-parity/row-leg-replay-2026-12-06.json` —
`rowLegSourceLink.pairs` (193 entries) with `wouldFileMissing=0`, `wouldFileExtra=0`,
`wouldFileType=0`; `setB` = `{pairs:38, units:647, types:[14 names], wouldFileMissing:0,
wouldFileExtra:0}`; `setA` = `{pairs:14, units:113, types:[6 names]}`; the skip list itself is echoed
in `skipConditions`. Plus `rust/parity/dto-field-parity/instrument-verdict-2026-12-06.md` for the
per-skip table.

owner: coordinator — the fix lives in `api-surface-diff.py` (pair the row leg by type name so a link
gap cannot be billed as 647 field misses); meta-converge owns the underlying link gap itself, which is
real product work and is tracked as DT-1/DT-2.

**Status on the folded tree `c128280e`: dormant, not fixed.** Re-running the leg there gives
`unpaired=0` and `chargedUnits=0`, so the ratio has no gap left to mislabel — but the pairing rule itself
is unchanged (`:4574`, `:4582-4583`, `:4585-4587`, `:4588` and the block charge at `:5272-5274`), so the
first root that loses its edge will again cost its whole field list in anonymous units. The leg I shipped
(`rust/tools/dto-field-parity-rootleg.py`) reproduces the pre-fold cells exactly and now exits 0 on
`409/409` + `4562/4562`.

### DT-14 | OPEN

divergence: **the 5 Subscription roots never enter the DTO field row leg.** `:4574` iterates
`for kind in ("Query", "Mutation")`, so any reference subscription type is outside the row family
even though its fields are inside the coverage denominator. Measured two-sided on 2026-12-06, all
five are field-identical today — `onEventSubscription→EventSubscription` 4 names,
`logicFunctionLogs→LogicFunctionLogs` 3, `onAgentChatEvent→AgentChatEvent` 2,
`eventLogsLive→EventLogRecord` 7, `exportRecords→RecordExport` 5, each with `miss=[] extra=[]` — so
this hole currently costs **0** ledger rows. It is latent rather than empty: a future divergence on
those 21 field names would move `dtoFields` while emitting no row, which is exactly the class of
silent drift the row leg exists to catch.

anchor: `rust/parity/dto-field-parity/row-leg-replay-2026-12-06.json` → `subscription` (5 entries,
each with `root`, `refType`, `refFields`, `portServes`, `portDeclaresByName`, and empty
`missingVsLive`/`extraVsLive`); rule at `rust/tools/api-surface-diff.py:4574`.

owner: coordinator (one-line widening of the kind tuple, plus a pin that a subscription-type field
rename files a row).

### DT-15 | OPEN

divergence: **`dto-field-type` is structurally unreachable for 91.9% of the source half.** The row
leg's type comparison at `:4595-4596` requires BOTH `entry["fields"][fname]["namedType"]` (port) and
`fmeta["namedType"]` (reference) to be non-empty, else the field falls through with no row. Counted
over the source-parsed half: 1,663 same-named `(type, field)` pairs exist, and the port declares a
type name for only **135** of them — the other **1,528** cannot produce a row no matter how wrong the
type is. This is a different denominator from DT-10's live-half `933/2,140` unresolved and the two
must not be quoted as one number; both say the same thing about the type layer: it is unmeasured, not
clean.

anchor: `rust/parity/dto-field-parity/row-leg-replay-2026-12-06.json` → `typeLeg`
(`sameNamed=1663`, `portHasNamedType=135`, `cannotFileType=1528`) for the source half the row leg reads,
and `rust/parity/dto-field-parity/type-layer-census-2026-12-06.json` for the same 193 pairs against the
port's **live** nodes: `sameNamedFieldPairs=1370`, `bothResolveNamedType=543`, `differingNamedTypes=0`,
`differingKinds=0`, `refResolvesPortDoesNot=826`, `portResolvesRefDoesNot=0`. Guard at
`rust/tools/api-surface-diff.py:4595-4596`; DT-10's `933/2,140` is a third denominator (all served roots)
and the three must not be quoted as one number.

owner: meta-converge for the missing port-side type names (`TYPE_REGISTRY` at
`rust/crates/server/src/metadata/api/selection.rs:35-2626` emits field names without a resolved type
for most DTOs), coordinator for making the instrument stamp how many pairs the type leg can even
reach.

### DT-16 | CLOSED

divergence: **the instrument's stated premise about the port's `/metadata` plane is overstated.** The
row-leg note at `rust/tools/api-surface-diff.py:4560-4562` and the published block at
`rust/UI_PARITY.md:6926`, `:6939`, `:6941` assert the port serves **no** introspection, which is the
stated reason the port half is parsed from source plus per-name acceptance probes. The tracked capture
contradicts that: `dto-port-live-metadata-2026-12-06.json` holds **597 types** read from the running
server on :3077 (`kindCensus` OBJECT 249 / INPUT_OBJECT 225 / ENUM 110 / SCALAR 10 / UNION 3), each
with a real field list obtained through a per-type `__type(name:)` request. The accurate claim is
narrower: *the plane does serve introspection, but field lists only come back per type, so the port
half must be walked one `__type(name:)` at a time.* Two further observations from that capture session —
that the bulk `__schema { types { fields } }` walk returns names with empty field lists, and that a
multi-root document is rejected with `Operation "query" has more than one root field.` — were **not
persisted into any tracked artifact**, so they are recorded here as unproven and are deliberately not
load-bearing; the re-probe is one curl each once a RAM window opens. Closing this as a premise
correction rather than a parity divergence: it changes no row, and it does not change DT-13, because the
root→type link is null on the LIVE plane too (`returnNamedType` null for 60 of the 477 roots the two
planes share, `null-return-type-census-2026-12-06.json`), so swapping introspection in for source
parsing would not repair the pairing.

anchor: `rust/parity/dto-field-parity/dto-port-live-metadata-2026-12-06.json` (597 types, roots
163/309/5 — walked one type at a time by `rust/tools/dto-field-parity-capture.py --side port-live`) and
`rust/parity/dto-field-parity/instrument-verdict-2026-12-06.md`.

owner: coordinator — the three sentences in `rust/UI_PARITY.md` and the note at
`api-surface-diff.py:4560-4562` are inside the generated block's explanatory prose, so they should be
re-worded there rather than answered with product code.

### DT-17 | OPEN

divergence: **no ledger row names a root whose return type the port fails to resolve — the cost is
only visible as 760 anonymous field units.** Both DT-1 and DT-2 classes reach the same branch in
`compute_coverage`: `if not port_fields:` at `rust/tools/api-surface-diff.py:5268`, which does
`total["dtoFields"] += len(ref_type["fields"])` and `mismatched["dtoFields"] += len(...)` then
`continue` — no `add(...)` call, so no row is ever filed for the root itself. That is the asymmetry the
coordinator asked me to close: `DTO fields 3802/4562` moves by 32 units when
`Mutation/updateManyObjects` gains an edge, and nothing in the ledger says which root.

Delivered as a runnable prototype rather than a request:
`rust/tools/dto-field-parity-rootleg.py` loads the differ's **own** `parse_port_metadata()` by
`importlib` (no copy of the rule, so it cannot drift when `:635`/`:863` change), replays the pairing at
`:5251-5281`, and emits one row per penalised root carrying `root`, `kind`, `refType`, `refFieldUnits`,
`portReturnNamedType`, `cause`, `typeInPortRegistry`, `sourceEdgeLine`. On the pre-fold tip it
reproduced the then-published cells exactly — `REPLAY richRoots=409 paired=357 unpaired=52 fieldUnits=3802 nameHits=3802
chargedUnits=760`, `CAUSE noEdge roots=46 fieldUnits=703 types=20`, `CAUSE edgeNamesUndeclaredType
roots=6 fieldUnits=57 types=2`, `TIE_OUT_OK=true`. **Re-run on the folded tip it reads
`paired=409 unpaired=0 chargedUnits=0 fieldUnits=nameHits=4562` and exits 0 against
`--expect-types 409/409 --expect-fields 4562/4562`; the canonical instrument agrees — batch BM12
published `dtoFields 4562/4562 (100.0%)` and `dtoTypes 409/409 (100.0%)` at
`rust/UI_PARITY.md:6934` on `6286978d`, so the replay is tied out by the instrument, not only by my
offline read.** Suggested splice into the differ (additive, keeps the
old cells comparable across batches): an `add(..., "dto-root-return-type")` inside the `:5268` branch
before the `continue`, plus a `dtoRootLinks` counter beside `:5267`/`:5275` rendered as
`DTO root links 357/409 (87.3%)`.

The leg asserts a property, not a snapshot: `unpairedRoots == dtoTypesDenominator -
dtoTypesNumerator`, `chargedUnits == dtoFieldsDenominator - dtoFieldsNumerator`,
`sum(rows.refFieldUnits) == chargedUnits`, `fieldUnits == nameHits == dtoFieldsNumerator`; broken
identities exit 3. **Flip re-derived on the folded tip (`root-leg-flip-postfold-2026-12-06.txt`):
with the live-membership input held constant and only the expectation moved back to the pre-fold
cells, the leg goes `FLIP_RC=3` on 4 identities (`paired=409 != 357`, `unpaired=0 != 52`,
`chargedUnits=0 != 760`, `fieldUnits=4562 != 3802`) — so the pin still bites, in the opposite
direction.** A third reading came out of the same suite: with `--no-live` the denominator itself drops
to `richRoots=395 paired=395 fieldUnits=nameHits=4522`, i.e. **14 roots and 40 field units are
membership-only**, which is DT-18's claim reproduced on the folded tree (409−395=14, 4562−4522=40).

anchor: `rust/parity/dto-field-parity/root-return-type-leg-2026-12-06.json` (`totals`, `byCause`,
`rows[52]`, `tieOutFails=[]`), `rust/parity/dto-field-parity/root-link-cause-2026-12-06.json`
(independent classification of the same 52 against the tip's parser: 46/703/20 + 6/57/2, both other
buckets 0), `rust/parity/dto-field-parity/root-return-type-leg-2026-12-06.md` (the splice site and the
three flip pins to land with it).

owner: coordinator — `api-surface-diff.py` is yours; the 46 `selection.rs` edges stay MC's (ordered by
you), and DT-2's 6 close on their own once `Webhook`/`ValidationRule` are declared.

### DT-18 | OPEN

divergence: **the coverage denominator depends on the live membership probe, so a source-only re-run
silently drops 14 roots and 40 field units.** `port_meta_roots` keeps an op only `if kind in
m["kindsLive"]` (`rust/tools/api-surface-diff.py:5000`, stamped at `:5312`). Replaying my leg with the
source `kinds` arrays instead (`--no-live`) gives `richRoots=395 paired=343 fieldUnits=3762` while
`unpaired=52` and `chargedUnits=760` stay **identical** — the penalty is membership-independent, the
coverage is not. The 14 roots enter only through the probe: `checkCustomDomainValidRecords`,
`checkPublicDomainValidRecords` (→`DomainValidRecords`), `checkoutSession` (→`BillingSession`),
`getAuthTokensFromLoginToken`, `getAuthTokensFromOTP`, `getAuthTokensFromSSOExchangeToken`,
`getAuthTokensFromTwoFactorAuthenticationRecoveryCode`, `getAuthorizationUrlForSSO`,
`getLoginTokenFromCredentials`, plus all five Subscription roots. 0 roots go the other way. Direction
matters for how this is read: `dtoFields 3802/4562` is **not** reachable by source parsing alone, so any
future instrument that drops the probe loses those 40 units from both numerator and denominator and
would report a *better-looking* number for less measurement.

anchor: `rust/parity/dto-field-parity/root-return-type-leg-2026-12-06.json` (live-membership run) and
`rust/parity/dto-field-parity/root-return-type-leg-source-membership-2026-12-06.json` (the `--no-live`
run, `totals.richRoots=395`, `paired=343`, `fieldUnits=3762`, `unpaired=52`, `chargedUnits=760`,
`tieOutFails` = 3 entries) — reproduce with `python3 rust/tools/dto-field-parity-rootleg.py --no-live`
(rc 3 by design). Note which identity survives: **`chargedUnits` stays 760 while `fieldUnits` falls to
3762**, which is the measured proof that the penalty is membership-independent and the coverage is not.
Root lists re-derived from `dto-reference-metadata-2026-12-06.json` against
`dto-port-live-metadata-2026-12-06.json` and against `parse_port_metadata()["ops"][*]["kinds"]`.

owner: coordinator — keep the probe as a leg input and stamp its availability in the block; no product
work implied.

### DT-19 | CLOSED

divergence: **a per-line count of `ROOT_TYPE_TEXTS` under-reports the table the differ actually reads —
by 63 entries on the current tree.** Your census says 406 entries (up from 364) and names two roots still
without an edge. Both numbers are real and both are wrong about the instrument: the table mixes two
formattings — 406 entries written as a one-line `("name", "Type!")` tuple and **63 written across
multiple lines** (open paren, then the two string literals on their own lines, e.g.
`selection.rs:5513` for `accessGroupPropagationProgress`). The differ parses the block with
`lines_of("const ROOT_TYPE_TEXTS: &[(&str, &str)] = &", 2)` at `rust/tools/api-surface-diff.py:635`, which
is formatting-agnostic, and returns **469** entries. Both roots you listed are inside the 63:
`accessGroupPropagationProgress -> AccessGroupPropagationProgress` and
`upsertRowLevelPermissionRules -> UpsertRowLevelPermissionRulesResult` resolve through `root_types`
(`ROOT_FIELDS` is not involved — `inROOT_FIELDS=False` for both) and both target types are in the
registry (3 fields each). That is why my replay lands on `unpaired=0` rather than `unpaired=2`: the
pre-fold disagreement is the same size and direction (364 counted vs 423 parsed = 59). Recorded as a
method correction, no product work: it changes how a future edge census must be taken, and it explains
why `root-type-edges-verified-2026-12-06.json` can list a row as still-missing while the instrument sees
it as satisfied.

anchor: `rust/parity/dto-field-parity/root-leg-remeasure-2026-12-06.json`
(`rootTypeTextsEntriesPerParser=469`, `rootTypeTextsEntriesPerLineRegex=406`) and
`rust/parity/dto-field-parity/root-leg-remeasure-2026-12-06.md` §3 for the per-root table.

owner: coordinator — worth restating inside your own census artifact so the next batch does not re-derive
406 and conclude two edges are outstanding.

### DT-20 | CLOSED

divergence: **the DTO cells are now fresh on main, but the served-plane half of this lane's evidence
is still a pre-fold reading.** Resolved since I filed this row: batch BM12 ran the canonical instrument
on the folded tree and `rust/UI_PARITY.md:6934` on `6286978d` (run label
`2026-12-05-ee768905-seeded`) publishes `dtoFields 4562/4562 (100.0%)` and `dtoTypes 409/409 (100.0%)`
— the same cells my offline replay produced, so the ratio leg needs no further argument. What is still
pre-fold: my membership input `dto-port-live-metadata-2026-12-06.json` was probed against binary
`sha=69f8c4e54427cc46`, so DT-9's `60 roots with type: null` and DT-18's 14 membership-dependent roots
are readings of the old server. If the 42 edges also made the served schema publish return types, DT-9
closes; if they only moved the Rust table, DT-9 stays open and the client-visible divergence remains.
The folded tree does confirm DT-18's size independently of that probe: the same rule with source-only
membership gives `richRoots=395 paired=395 fieldUnits=nameHits=4522` against the live half's
`409/4562` — 14 roots and 40 units are membership-only, and `343/395`, `3762/4522` were the pre-fold
source-half cells at `rust/UI_PARITY.md:10063`.

Second half of this row, for the coordinator: **main's `dto-field-rows` block is entirely pre-fold.**
Between `<!-- BEGIN GENERATED dto-field-rows -->` (`rust/UI_PARITY.md:9904`) and its END (`:10327`) the
text still cites `api-surface-diff.py:5137`, `:5137-5141`, `:5121-5147`, `:5134`/`:5142` and asserts
`3802/4562 (83.3%)` / `357/409 (87.3%)` (`:9915`, `:9960`, `:10048`, `:10266`, `:10280-10282`) while the
table nearly three thousand lines above it reads `4562/4562` / `409/409`. My commit `1ace994b`
re-anchors and
re-numbers the source file this block is spliced from, so the next batch's splice replaces it; nothing
else in the fleet touches those lines.

anchor: `rust/parity/dto-field-parity/root-return-type-leg-406-2026-12-06.json` (0 rows, 0 byCause),
`rust/parity/dto-field-parity/root-leg-remeasure-2026-12-06.json`, and
`rust/parity/dto-field-parity/root-leg-flip-postfold-2026-12-06.txt` (the three readings above); the
un-re-proven legs are DT-9 and DT-18 in this file.

owner: coordinator for the canonical re-measure (a batch publish is the only place that number is
authored); this lane for the served-plane re-probe once the harness releases the machine.

**Both legs are now measured, so this row closes.** Leg (1) landed without action from me: batch BM12
ran the instrument on the folded tree and published `4562/4562` / `409/409`. Leg (2) ran at 08:43 after
the harness released the machine — the gate's own binary (`sha=c98c2a4634bb7907`) booted against
`nudge_ui_parity` on port 3101, re-captured the served half, and it shows the **served** return types
moved with the source table: 60 roots with no `returnNamedType` → 8, the 52 that flipped being exactly
the 52 charged roots, `newlyNull=0`. DT-9 is closed on that evidence and the 8-root scalar residue is
DT-21. What this row does not settle stays where it was already tracked: the `dto-field-rows` narrative
on `origin/main` still carries the pre-fold cells until the next splice replaces it from this file.

### DT-21 | OPEN

divergence: **8 served `/metadata` roots publish no return type where the reference publishes a
scalar.** `deleteOneRole -> String`, and `deleteView`, `deleteViewFilterGroup`, `deleteViewSort`,
`destroyView`, `destroyViewFilterGroup`, `destroyViewSort`, `updateWorkspaceMemberSettings` →
`Boolean`. Measured on the folded binary `sha=c98c2a4634bb7907` (`returnType: null` on the port, the
reference naming the scalar), and the same 8 were null on the pre-fold binary — the 42-edge batch did
not touch them. Zero ledger weight by construction: the DTO leg skips a reference type that is not
`OBJECT`/`INTERFACE` (`rust/tools/api-surface-diff.py:5255`), so `dtoTypes`/`dtoFields` cannot move
when these are fixed, which is why they must be their own row rather than a footnote on DT-9.

anchor: `rust/parity/dto-field-parity/served-return-type-postfold-2026-12-06.md` (`POST_NULL_NOT_CHARGED`
table), `rust/parity/dto-field-parity/null-return-type-census-2026-12-06.json` (`uncharged`, the same 8
with the reference's scalar names).

owner: meta-converge — the carrier is the same `ROOT_TYPE_TEXTS`/`ARG_SPECS` region; a scalar return type
needs the served schema to name it, so this is server-side registration work, not a ledger edit. No
behavioural leg is needed to accept it: the two-sided return-type leg
(`rust/tools/api-surface-diff.py:4563-4569`) already fires when `returnType` differs, but its `add` is
guarded by `if ref_named and port_named and ref_named != port_named:` at `:4566`, so a port side that is
`null` skips **silently** — which is why main's published block files 0 `return-type` rows today
(`Rows: 15`, all `rest-route-extra`).
<!-- END GENERATED dto-field-rows -->
