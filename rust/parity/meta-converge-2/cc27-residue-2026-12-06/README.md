# CC-27 residue re-count on this lane tip (2026-12-06T13:33:10Z)

CC-27's row is framed as "evidence, not a divergence class", and the evidence it carries is a null count
over the shared `/metadata` types. Re-walking the same buckets against `:3077` on this tip gives a concrete
remaining surface, so the row can be judged on a number instead of a narrative.

Instrument `/tmp/mc-cc27-recount.py` (bucket verdicts) and `/tmp/mc-cc27-inventory.py` (per-type list,
written to `port-null-type-inventory.json`). Both reuse the census instrument's own `FIELD_Q` selector text
and its null rule - a field's return type is unresolved when no `name` appears anywhere in the `ofType`
chain - which is what makes these counts comparable with
`rust/parity/coverage-census-2026-12-05/backend/cc-field-enum-divergences.json` rather than a new class.

| bucket (census figure) | now on this tip | edges still required |
| --- | --- | --- |
| `spec_meta_per_type_absent` 6 | **0** (all six resolve as OBJECT, field lists equal to the reference in name and order) | 0 - closed by CC-28 |
| `mutation_null_returns` 49 | **8** still answer no type name | 8 |
| `all_null_field_types` 160 | 156 still every field unresolved | 782 |
| `partial_null_field_types` 40 | 43 partially unresolved (1 type of the 200 walked is now clean) | 91 |

Total unresolved field-type edges over the 200 bucket types: **873**.

Still-null `Mutation` returns: `deleteOneRole`, `deleteView`, `deleteViewFilterGroup`, `deleteViewSort`,
`destroyView`, `destroyViewFilterGroup`, `destroyViewSort`, `updateWorkspaceMemberSettings`.

The work is an authored table, not a design question. `PORT|Webhook|fields=10|type_resolved=9`,
`PORT|PermissionFlag|fields=10|type_resolved=10`, `PORT|ObjectRecordEvent|fields=6|type_resolved=6` prove
the mechanism CC-19..CC-23 used works; `PORT|McpServer|fields=13|type_resolved=0`,
`PORT|AgentChatChannel|fields=9|type_resolved=0`, `PORT|TimelineConfiguration|fields=1|type_resolved=0`
are types whose edges were never authored. Nothing about the answer path is broken - the edges are missing.

One measurement hygiene note: an earlier probe of mine read "reference 299 mutations / 162 queries, so the
authored root tables (309/163) are wrong". That was my own query shape: I asked `fields{name}` while the
capture asks `fields(includeDeprecated:true){name}`. The reference's own capture stamps
`rootFieldCounts = {Mutation: {withDeprecated: 309, withoutDeprecated: 299}, Query: {withDeprecated: 163,
withoutDeprecated: 162}}`, and three host labels on the live reference agree with it. The authored tables
are right; the discrepancy was a selector mismatch, recorded here so nobody re-files it.
