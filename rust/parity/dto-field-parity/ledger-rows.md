# DTO field parity on `/metadata` — ledger rows

Splice under the marker pair `GENERATED dto-field-rows`. Every number below came from the
instruments in `rust/tools/dto-field-parity*.py` on 2026-12-06; the artifacts are in this
directory. Port server: `/tmp/nudge-target-dto-field-parity` binary `sha=69f8c4e54427cc46`,
`main_tip=f579f0e1`, booted on `127.0.0.1:3077` against `nudge_ui_parity` (workspace
`553a6694-c1ef-4597-a351-e8b365ee9963`, row counts timestamped `2026-12-06T01:08:33+0700`) and
the shared `infra-redis-1`. Reference read through `/metadata` by introspection only, plus one
write-safe behavioural leg.

The published row is `dtoFields 3802/4562 (83.3%)`, `dtoTypes 357/409 (87.3%)`. The 760 field
units and 52 type units decompose as `703 + 57` fields and `46 + 6` types over 52 `(root, type)`
pairs touching 20 distinct reference types. One mechanism produces all of it: the port cannot tell
a client what 52 roots return. Over the roots it *can* link, field-name parity is
`3802/3802 (100.0%)` on both halves independently — see DT-12, and
`counting-rule-2026-12-06.md` for the line-by-line rule and the 52-pair inventory.

---

### DT-1 | OPEN

divergence: 46 of the 52 penalised roots have no `ROOT_TYPE_TEXTS` edge in
`rust/crates/server/src/metadata/api/selection.rs`, so the differ reads an empty return type
(`api-surface-diff.py:863-864` falls back to `""`), `compute_coverage` takes the miss branch at
`api-surface-diff.py:5138-5144` and charges the reference type's **entire field list**. That is
703 of the 760 field units and 46 of the 52 type units. The port's own live plane publishes no
`type` node for any of these 46 roots either, so this is not a source-parse artifact — a client
reading the port's schema cannot tell what these roots return.

anchor: `rust/parity/dto-field-parity/root-type-texts-2026-12-06.txt` (ROOT_TYPE_TEXTS window
`:4599-5207`, 362 entries, 46 of the 52 roots absent) and
`rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json` (reference names the
return type for 52/52; port live names it for 0/52; 46/52 have no type node at all). The 14 types
behind those 38 field-count-identical pairs are `Object` 32, `Role` 27×4, `CommandMenuItem` 25×5,
`NavigationMenuItem` 24×7, `ViewField` 19, `WorkspaceMember` 16, `ViewFilter` 13×2,
`ViewFieldGroup` 12×5, `ObjectPermission` 10, `ViewGroup` 9×6, `ViewFilterGroup` 9×2,
`FieldPermission` 7, `RolePermissionFlag` 3, `Analytics` 1 = 647 units.

owner: meta-converge (MC) — `selection.rs` is theirs; the fix is the 46 edges, not the field lists.

### DT-2 | OPEN

divergence: 6 roots DO declare the edge in `ROOT_TYPE_TEXTS`
(`selection.rs:4605` `createValidationRule -> ValidationRule!`, `:4610` `createWebhook ->
Webhook!`, `:4614` `deleteValidationRule`, `:4616` `deleteWebhook`, `:4621` `updateValidationRule`,
`:4626` `updateWebhook`) yet the served plane answers the root's type text as the bare string
`"!"` — the `NON_NULL` wrapper survives and the inner type name is dropped. The source half and the
live half therefore disagree about the same root, and the differ's pairing (`api-surface-diff.py:5127`)
resolves to nothing: 57 field units + 6 type units charged.

anchor: `rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json` — for each of the
6, `portSourceText="Webhook!"`/`"ValidationRule!"` against `portLiveText="!"`, while the reference
answers `Webhook!` / `ValidationRule!` for the same root. Distinct from DT-1: the registration
exists, the introspection rendering loses it.

owner: meta-converge to confirm which registry the served schema builder reads for a root's return
type; the rendering loss is a server-side metadata schema-builder defect, not a ledger-rule problem.

### DT-3 | OPEN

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

anchor: the hunk is now at `api-surface-diff.py:5137-5144` (`total["dtoTypes"] += 1` moved above the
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

### DT-9 | OPEN

divergence: the null-root-type defect is wider than the ledger shows. Across the 477 roots both
planes serve under the same name, the port publishes no return type for **60** while the reference
names the type for all 60 — and none go the other way (0 port-named/reference-null, so the asymmetry
is not a modelling difference). Only 52 are charged: the DTO leg skips a reference type that is not
`OBJECT`/`INTERFACE` (`api-surface-diff.py:5125`), so the 8 scalar-returning offenders never reach
the counter.

anchor: `rust/parity/dto-field-parity/null-return-type-census-2026-12-06.json`
(`sharedRoots=477, portNullRefNamed=60, portNamedRefNull=0, bothNamed=417`). The 8 uncharged:
`deleteOneRole -> String`, `deleteView -> Boolean`, `deleteViewFilterGroup -> Boolean`,
`deleteViewSort -> Boolean`, `destroyView -> Boolean`, `destroyViewFilterGroup -> Boolean`,
`destroyViewSort -> Boolean`, `updateWorkspaceMemberSettings -> Boolean`.

owner: meta-converge for the 60 roots; the leg that hides 8 of them is mine to propose to the
coordinator (see `differ-leg-proposal.md`, leg `dto-root-return-type`).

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
