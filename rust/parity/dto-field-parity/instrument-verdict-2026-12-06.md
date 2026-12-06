# Verdict: (b) for 647, (a) for 113 — and the row leg is not the liar, the ratio is

Verified on the merged tip `6185fcc6` (merge of `origin/main` `316c2363`, 0 conflicts, no file of
this lane touched by main). Read directly out of `rust/tools/api-surface-diff.py`, not inferred from
an artifact: the differ is unchanged by BM6 (`git log` on that path in the merged range returns
nothing) and still 7,358 lines. No build, no server, no token mint.

## The premise, checked on the published ledger

The block at `rust/UI_PARITY.md:6921-6982` carries **15 rows, all `rest | route-extra`**, and
`0` rows of any `dto-field-*` kind, next to `DTO fields 3802/4562 (83.3%)` and
`DTO types 357/409 (87.3%)` — the cells `rust/UI_PARITY.md:6934` held when this was written. Batch BM12
has since published `4562/4562 (100.0%)` and `409/409 (100.0%)` at that same line, and the
`dto-field-*` family is still at `0` rows on both readings. So your framing holds: the instrument does
compare fields, and nothing in that family is open.

## Why the two numbers can both be true — they use different pairing rules

The **coverage** leg (`compute_coverage`, `:5217`) iterates **per root** with no dedup
(`:5224`) and charges a block for an unpairable pair (`:5272-5274`).
The **row** leg (`:4573-4613`) iterates per root too but dedups by `(refType, portType)`
(`:4586-4588`) and **skips silently** in four places. Those skips are the answer to your question:

| # | skip condition | anchor | consequence |
| --- | --- | --- | --- |
| 1 | `for kind in ("Query", "Mutation")` — Subscription never enters | `:4574` | 5 reference subscription roots, 21 field names, never row-compared |
| 2 | `if not ref_named or not port_named: continue`, where `port_named` is the **source** link | `:4582-4583` (link built at `:863-864`, `ROOT_TYPE_TEXTS` parsed at `:635`) | a root with no registry edge kills a type the port *does* declare |
| 3 | `entry = port_meta["typeRegistry"].get(port_named)`; `if not entry ...: continue` | `:4585-4587` | a type the port never declared produces no row |
| 4 | `elif entry["fields"][fname].get("namedType") and fmeta["namedType"] and ...` | `:4595-4596` | `dto-field-type` is unreachable unless **both** sides resolve a type name |

Replaying that leg by hand over the tracked halves
(`row-leg-replay-2026-12-06.json`): **193** distinct `(refType, portType)` pairs get compared and
the replay emits **`missing=0, extra=0, type=0`** — which is exactly why the ledger shows no
`dto-field-*` rows. The row leg is telling the truth about what it looks at.

## (a) or (b), per unit — 760 = 647 + 113

**(b) — 647 units, 38 root pairs, 14 types.** The type is in the port's own `TYPE_REGISTRY` **and**
in its served type list; both sides carry byte-identical field-name sets. It was never compared only
because skip #2 needs a source root→type edge. Re-pairing by type name files **0** missing and **0**
extra rows for all 38 pairs (measured, `dto-live-verdicts-2026-12-06.json`), so there is no hidden
field divergence here — the instrument charged 647 field misses for a pairing gap.

`Analytics` 1, `CommandMenuItem` 25×5, `FieldPermission` 7, `NavigationMenuItem` 24×7, `Object` 32,
`ObjectPermission` 10, `Role` 27×4, `RolePermissionFlag` 3, `ViewField` 19, `ViewFieldGroup` 12×5,
`ViewFilter` 13×2, `ViewFilterGroup` 9×2, `ViewGroup` 9×6, `WorkspaceMember` 16 = **647**.

**(a) — 113 units, 14 root pairs, 6 types.** Not in `TYPE_REGISTRY`, not in the served type list:
`Webhook` 10, `PermissionFlag` 10, `ValidationRule` 9, `AccessGroupPropagationProgress` 3,
`UpsertRowLevelPermissionRulesResult` 3, `FieldConnection` 2 (37 distinct names). The instrument has
nothing to diff, and the ledger is right to file no row; the work is MC declaring them
(anchor `rust/crates/server/src/metadata/api/selection.rs`, `TYPE_REGISTRY` block `:35-2626`).

**So the answer is (b) for 85.1% of the gap and (a) for 14.9%** — with one correction to the framing
in your message: (b) here is **not** an under-report of divergence. The row set is correct; the
**ratio** is what misleads — it books 647 field misses that are really 38 missing root links, so
83.3% understates field coverage (which is 3,802/3,802 = 100.0% over what is reachable, and
2,140/2,140 over declared types) while overstating field divergence.

## And the link gap itself is a real product divergence — do not fold it away

The reason skip #2 fires for 46 of those roots is not only a registry omission: the port's **served**
schema also answers `type: null` for them. Over the 477 roots both planes name, the port publishes
no return type for **60** while the reference names the type for all 60, and 0 go the other way
(`null-return-type-census-2026-12-06.json`). 8 of the 60 never reach any counter because of the
scalar guard at `:5255`. So both owners have work: MC publishes the root return type, the coordinator
stops letting a link gap be billed as field content.

## Two instrument findings the block does not currently score

1. **Subscription is outside the DTO row leg entirely** (skip #1, `:4574`). Measured today: all 5
   reference subscription types are field-identical two-sided (`onEventSubscription→EventSubscription`
   4, `logicFunctionLogs→LogicFunctionLogs` 3, `onAgentChatEvent→AgentChatEvent` 2,
   `eventLogsLive→EventLogRecord` 7, `exportRecords→RecordExport` 5 — `miss=[] extra=[]` for all), so
   the hole costs 0 rows now. It is latent, not empty: a future divergence on those types would be
   invisible to the ledger while still moving `dtoFields`.
2. **`dto-field-type` is structurally blind over most of the field pairs it reaches.** The comparison
   at `:4595-4596` needs a resolved type name on **both** sides. On the source-parsed half the row leg
   actually reads: 1,663 same-named `(type, field)` pairs, port declares a `namedType` for only **135**
   → **1,528** cannot fire. On the live-served half, over the same 193 pairs: 1,370 same-named pairs,
   **543** resolve both sides and **0 differ**, **826** fail because the port names no type, and the
   reverse direction is 0 (`type-layer-census-2026-12-06.json`). Three different denominators, one
   conclusion: the type layer that is measurable is clean, and the layer that is not measurable is
   unmeasurable because the port publishes no type name — not because a check ran and passed.

## The paragraph for the ledger

> `/metadata` **DTO fields 3802/4562 (83.3%)** and **DTO types 357/409 (87.3%)** are reachability
> figures, not field-divergence figures. The 760 charged field units decompose, measured on
> 2026-12-06, into **113 units over 6 reference types the port has never declared**
> (`Webhook`, `PermissionFlag`, `ValidationRule`, `AccessGroupPropagationProgress`,
> `UpsertRowLevelPermissionRulesResult`, `FieldConnection` — declaration is the open work, owned by
> meta-converge) and **647 units over 14 types both sides declare with byte-identical field-name
> sets**, penalised only because 38 roots publish no return type, so `compute_coverage`'s block
> charge at `api-surface-diff.py:5275-5281` bills their whole field list without comparing a single
> name. Over everything the ratio can reach, field-name parity is complete: **3,802/3,802 (100.0%)**,
> and deduplicated by type name **2,140/2,140 (100.0%)** across the 249 reference rich types the port
> declares. No `dto-field-missing` or `dto-field-extra` row is hidden by the current rule: replaying
> the row leg (`:4573-4613`) over the same halves emits 193 compared pairs and 0 rows, and re-pairing
> the 647 by type name also emits 0. What is genuinely unmeasured is the type layer — 1,528 of 1,663
> source-side same-named field pairs cannot produce a `dto-field-type` row because the port publishes
> no type name for them (`:4595-4596`) — and the 5 subscription roots never enter that leg at all
> (`:4574`).

## One more correction, aimed at the instrument's own prose

`rust/UI_PARITY.md:6926`, `:6939`, `:6941` and the row-leg note at `api-surface-diff.py:4560-4562`
state that the port's `/metadata` plane **serves no introspection**. That is contradicted by the
tracked capture: `dto-port-live-metadata-2026-12-06.json` holds **597 types** read from the running
server on :3077 (`kindCensus` = OBJECT 249, INPUT_OBJECT 225, ENUM 110, SCALAR 10, UNION 3), each with
its real field list — `Role`, `ViewFilter`, `Webhook`-adjacent types included. The accurate sentence is
*the plane serves introspection, but a type's field lists only come back through a per-type
`__type(name:)` request, so the port half has to be walked one type at a time* — which is what
`rust/tools/dto-field-parity-capture.py --side port-live` does (`bulkSchemaHollowTypes=0` in that
artifact is the walk's own completeness stamp, not evidence that the bulk query works).

Two adjacent claims from the capture session — that `__schema { types { fields } }` returns names with
**empty** field lists, and that a **multi-root** document is rejected with
`Operation "query" has more than one root field.` — were observed live but never persisted into a
tracked artifact, so they are **UNPROVEN here** and deliberately not load-bearing in the verdict above.
Re-probe when a RAM window opens (single curl each, no build):

```
curl -s -H "Authorization: Bearer $(python3 -c 'import json;print(json.load(open("/tmp/port-token-3077.json"))["token"])')" \
  -H 'content-type: application/json' -X POST http://127.0.0.1:3077/metadata \
  --data '{"query":"{ a: __type(name:\"Role\"){ name } b: __type(name:\"View\"){ name } }"}'
```

This does not change the verdict: the root→type link is null on the live plane too (`type: null` for
60 of 477 roots, `null-return-type-census-2026-12-06.json`), so introspecting instead of parsing source
would not repair the pairing.

## Field type layer, measured over the pairs the row leg reaches

Replaying the 193 `(refType, portType)` pairs against the port's **live** type nodes
(`type-layer-census-2026-12-06.json`): 1,370 same-named `(type, field)` pairs, of which **543 resolve a
type name on both sides and 0 of those differ** (0 kind deltas too). The remaining **826** are asymmetric
in one direction only — the reference names a type and the port's served node names none — and
`portResolvesRefDoesNot=0`. So over everything reachable, both the field-name layer and the type layer
are clean; the type layer is simply invisible for 826 pairs because of the `and`-guard at
`api-surface-diff.py:4595-4596`. `liveOnlyFieldNames=0` and `referenceNamesLivePortLacks=0`: the earlier
suggestion that the port serves extra DTO field names on these types does not reproduce against the
tracked halves.

