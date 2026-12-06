# The DTO columns' counting rule, the commit that changed it, and the 52 outside the compared set

Written under the RAM hold: no build, no server boot, no process-spawning tool. Everything here is
read out of `rust/tools/api-surface-diff.py` at lane tip `11b4dc01` plus the artifacts already
tracked in this directory. Line numbers are on the current tip.

## (a) The exact numerator/denominator rule

Two columns, one function. `compute_coverage` is defined at
`rust/tools/api-surface-diff.py:5217`; the metadata plane calls it at
`api-surface-diff.py:5005-5007`:

```
"metadata": compute_coverage(ref_meta, port_meta_roots, registry_types=port_meta["typeRegistry"])
```

So the two halves are mixed **by field, not by plane** — this is the single most important thing to
know before reading either number:

| input | where it comes from | anchor |
| --- | --- | --- |
| reference roots + types + field names | live authenticated introspection of the reference `/metadata` | `fetch_live_surface` |
| port root **membership** (which op, which kind) | live per-name probe `query { op { __typename } }`, skipping only `Cannot query field "<op>"` | `probe_port_metadata_ops` `:5293-5315`, `kindsLive` at `:5312`, filter at `:5000` |
| port root **return type** (the link the pairing needs) | **source registries only** | `:4999` copies `m.get("returnNamedType")` from `port_meta["ops"]`, built at `:863-864` |
| port field **content** | **source `TYPE_REGISTRY`** | `registry_types=port_meta["typeRegistry"]`, consumed at `:5259-5262` |

The port root's return type is therefore never observed from the running server: it is
`root_types.get(op) or (root_fields.get(op) or "")` (`api-surface-diff.py:863`) with the wrapper
characters stripped at `:864` (`re.sub(r"[\[\]!]", "", ...)`), where `root_types` is the
`ROOT_TYPE_TEXTS` table parsed at `:635` and `root_fields` the `ROOT_FIELDS` table ending at `:630`.
An op missing from both yields `""`, and `""` reads as "no type" downstream.

The pair loop and the counters, in order:

1. `:5224` — `for kind, ref_ops in ref_surface["roots"].items(): for op, meta in ref_ops.items():`
   One iteration per **(root, reference type) pair**. There is no dedup by type anywhere in the leg:
   a type reached by 7 roots is scored 7 times.
2. `:5226-5227` — `port_op = port_roots.get(kind, {}).get(op)`; `if port_op is None: continue`.
   A root the port does not serve contributes to **neither** column (that is the `ops` column's job).
3. `:5251-5253` — `ref_named = meta.get("returnNamedType")`; if the reference itself publishes no
   named type for the root, the pair is skipped with no charge.
4. `:5254-5256` — the reference type must exist and be `OBJECT` or `INTERFACE`, else skip with no
   charge. This is the guard hiding 8 ports of the defect (DT-9).
5. `:5257-5260` — `port_type_name = port_op.get("returnNamedType")`, then look it up in the source
   registry (`:5259-5262`, taken when `registry is not None`, i.e. always for `/metadata`) or in the
   core `types` map (`:5263-5266`). `port_fields` stays `{}` if the name is absent or its entry has
   no fields.
6. `:5268` — `total["dtoTypes"] += 1`. **Every pair surviving step 4 enters the DTO-types
   denominator.** Nothing else increments it.
7. `:5272-5274` — the miss branch. If `port_fields` is empty:
   `total["dtoFields"] += len(ref_type["fields"])` and `mismatched["dtoFields"] += ` the same, then
   `continue`. The pair is charged as **one block** — every reference field name of that type,
   without ever being compared.
8. `:5275` — `hit["dtoTypes"] += 1`. So the DTO-types numerator is exactly the number of pairs whose
   port side resolves to a non-empty field map.
9. `:5276-5281` — the per-field test: `total["dtoFields"] += 1`, then `hit["dtoFields"] += 1` if
   `fname in port_fields`, else `mismatched`. The test is **name membership only** — no type text,
   no nullability, no argument list.
10. `:5282-5288` — `referenceDeclared = total[key]`, `portMatches = hit[key]`,
    `pct = round(100.0 * hit / total, 1)`. `:5289` attaches `mismatched` but the renderer does not
    print it.
11. `:1727-1733` — the cell text: `"%s/%s (%s%%)" % (portMatches, referenceDeclared, pct)` inside the
    `| plane | operations | arguments | argument order | DTO fields | DTO types |` table opened at
    `:1721`.

Consequences that follow from those lines alone, before any measurement:

- `dtoTypes` numerator == count of pairable roots; `dtoFields` numerator ⊆ the field volume of
  exactly those pairs. The two columns are not independent.
- A pair contributes either `0` or `len(ref fields)` to `dtoFields` when it is unpairable — so the
  leg cannot distinguish "type absent" from "type present with 27 of 27 names" for those pairs.
- Nothing in the leg compares a field's **type**, so a nullability divergence can only appear as a
  name miss or not at all.

## (b) The commit that changed the rule

`git log -S 'dtoFields' -- rust/tools/api-surface-diff.py` returns exactly two commits:

```
1dab0dcbd Count an unpublished type as a coverage miss instead of skipping it
005d8ccbf Add the API surface differ that replaces the hand-made backend estimate
```

`1dab0dcbd` (Minh Nguyễn, **2026-12-04 17:17:14 +0700**, `rust/tools/api-surface-diff.py | 6 +++++, 1 -`,
nothing else in the commit) is the rule change. Its hunk, now living at `:5268-5274`:

```diff
+            total["dtoTypes"] += 1
             if not port_fields:
+                # The port publishes no fields for this type: that is a MISS, not a comparison to
+                # skip. Counting it as a hit reported 100% dtoTypes coverage for a surface the port
+                # does not serve.
+                total["dtoFields"] += len(ref_type["fields"])
+                mismatched["dtoFields"] += len(ref_type["fields"])
                 continue
-            total["dtoTypes"] += 1
             hit["dtoTypes"] += 1
```

Two edits, both mechanical: `total["dtoTypes"] += 1` moved **above** the guard, and the guard grew
the two `dtoFields` increments. Before it, an unpairable pair vanished from all four counters, which
is why the older tracked artifact reads `3802/3802 (100.0%)`. The commit message states the motive:
"compute_coverage skipped a reference type whose fields the port does not publish, so the published
dtoTypes/dtoFields coverage read 100% while 32 reference core types were missing."

So the `+760` fields and `+52` types between the two artifacts are **the same surface, newly
charged** — not 760 divergences discovered on 2026-12-04.

## (c) The 52 outside the compared portion

Premise correction first: **52 is a count of `(root, reference type)` pairs, not of types.** They
touch **20 distinct reference types**, and the field-unit total is 760 (= the published gap).
Deduplicated by type name the picture is different again: of the reference's **372** rich types the
port declares **249** and has never declared **123**, and over the 249 the field-name parity is
`2140/2140 (100.0%)` — `rust/parity/dto-field-parity/declared-type-parity-2026-12-06.json`.

### 14 pairs / 113 units — the reference type is absent from the port schema entirely

| reference type | units | roots (kind) |
| --- | --- | --- |
| `Webhook` | 50 | `createWebhook` M, `deleteWebhook` M, `updateWebhook` M, `webhook` Q, `webhooks` Q |
| `ValidationRule` | 45 | `createValidationRule` M, `deleteValidationRule` M, `updateValidationRule` M, `validationRules` Q, `validationRulesReadingField` Q |
| `PermissionFlag` | 10 | `getPermissionFlags` Q |
| `AccessGroupPropagationProgress` | 3 | `accessGroupPropagationProgress` Q |
| `UpsertRowLevelPermissionRulesResult` | 3 | `upsertRowLevelPermissionRules` M |
| `FieldConnection` | 2 | `fields` Q |

Of these, 6 roots **do** have a `ROOT_TYPE_TEXTS` edge naming the type
(`selection.rs:4902`, `:4907`, `:4911`, `:4913`, `:4918`, `:4923` — `Webhook!` / `ValidationRule!`),
and the type is registered nowhere. 8 more roots have neither the edge nor the type. This is the
**(a)** bucket: the port must declare them.

### 38 pairs / 647 units — the type IS declared, the root link is not

| reference type | refFields | pairs | roots (kind) |
| --- | --- | --- | --- |
| `NavigationMenuItem` | 24 | 7 | `navigationMenuItem` Q, `createNavigationMenuItem` M, `updateNavigationMenuItem` M, `deleteNavigationMenuItem` M, `createManyNavigationMenuItems` M, `updateManyNavigationMenuItems` M, `deleteManyNavigationMenuItems` M |
| `CommandMenuItem` | 25 | 5 | `commandMenuItem` Q, `createCommandMenuItem` M, `updateCommandMenuItem` M, `deleteCommandMenuItem` M, `resetCommandMenuItem` M |
| `ViewFieldGroup` | 12 | 5 | `createViewFieldGroup` M, `updateViewFieldGroup` M, `deleteViewFieldGroup` M, `destroyViewFieldGroup` M, `createManyViewFieldGroups` M |
| `Role` | 27 | 4 | `getRole` Q, `getRoles` Q, `createOneRole` M, `updateOneRole` M |
| `ViewGroup` | 9 | 6 | `createViewGroup` M, `updateViewGroup` M, `deleteViewGroup` M, `destroyViewGroup` M, `createManyViewGroups` M, `updateManyViewGroups` M |
| `ViewFilter` | 13 | 2 | `deleteViewFilter` M, `destroyViewFilter` M |
| `ViewFilterGroup` | 9 | 2 | `createViewFilterGroup` M, `updateViewFilterGroup` M |
| `Object` | 32 | 1 | `updateManyObjects` M |
| `WorkspaceMember` | 16 | 1 | `updateWorkspaceMemberRole` M |
| `ObjectPermission` | 10 | 1 | `upsertObjectPermissions` M |
| `FieldPermission` | 7 | 1 | `upsertFieldPermissions` M |
| `RolePermissionFlag` | 3 | 1 | `upsertPermissionFlags` M |
| `ViewField` | 19 | 1 | `destroyViewField` M |
| `Analytics` | 1 | 1 | `trackAnalytics` M |

Every one of these 14 types exists in the port's live schema with the **same field-name set** as the
reference (`dto-live-verdicts-2026-12-06.json`: `missingFields` empty, `extraFields` empty for all
38). None of the 38 roots has a `ROOT_TYPE_TEXTS` edge, and the served plane publishes **no type
node at all** for them.

### The 8 the rule never sees (same defect, filtered out at `:5255`)

`deleteOneRole -> String`, `deleteView -> Boolean`, `deleteViewFilterGroup -> Boolean`,
`deleteViewSort -> Boolean`, `destroyView -> Boolean`, `destroyViewFilterGroup -> Boolean`,
`destroyViewSort -> Boolean`, `updateWorkspaceMemberSettings -> Boolean` — from
`null-return-type-census-2026-12-06.json` (`sharedRoots=477`, `portNullRefNamed=60`,
`portNamedRefNull=0`). 60 = 52 charged + 8 invisible.

## The decisive question, answered

> 760 field kia là field của type mà port phải có nhưng chưa khai báo, hay field của type
> reference-only mà port đúng là không có?

**Neither, for 647 of the 760; (a) for 113.**

- **113 units** are the **(a)** case: 6 reference types the port must declare and does not.
- **647 units** are **not** "fields of a reference-only type" — the port declares all 14 types
  involved, with byte-identical field names, and they are not reference-internal either. What the
  port does not provide is the **root → return type** fact for those 38 roots, in the source registry
  (`ROOT_TYPE_TEXTS`, 46 of 52) and in its own served introspection (60 roots answer `type: null`).
- So the answer to the second half of the question is **yes: 83.3% is an instrument defect of the
  kind you described** — the leg charges field *content* for a *pairing* failure, so the number
  reads as "16.7% of the reference's field names are wrong" while the truth is "0 of the 3,802
  compared field names diverge; 52 of 409 roots are unreachable". The block charge at `:5275-5281`
  is the mechanism. (The 43.6% figure belongs to a different layer: 933 of 2,140 port fields publish
  no usable type text, DT-10.)
- But the block is not *only* an instrument problem, and this is the part that must not be lost by
  re-scoping the ledger: the unlinked roots are a real served-schema divergence (the reference names
  a return type for 60/60, the port for 0/60), and it has an observable behavioural cost — the port
  stops validating subfield selection on exactly those roots (`ledger-rows.md` DT-4).

Re-scoping recommendation: keep `dtoFields 3802/4562` for continuity but add the two legs in
`differ-leg-proposal.md` (`dtoRootLink 357/409`, `dtoFieldsOverDeclared 2140/2140`), so the
reachable-vs-reachable distinction is a number the fleet scores instead of a sentence in a doc.

Continuity was overtaken: batch BM12 published `4562/4562` / `409/409` for these columns, so the
`dtoRootLink` cell lands at `409/409` and the argument for the legs is attribution rather than a
baseline — a lost edge now moves a named root's row, not 760 anonymous units. The `60/60` vs `0/60`
served-schema sentence under *The decisive question, answered* is DT-9's **pre-fold** reading and is
being re-probed.
