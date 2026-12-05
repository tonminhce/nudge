# Scoring a root's return type — the leg, plus the corrected mechanism behind DT-2's 57 units

Everything here re-derived on my merged tip `9ec328c4` (contains `origin/main` `316c2363`) with the
differ's **own** source parser loaded via `importlib` — no copy of the rule, no HTTP, no build, no
token mint. Reproduce with:

```
python3 rust/tools/dto-field-parity-rootleg.py --out /tmp/leg.json   # rc 0
```

## Reference-half integrity, checked before any of this

Per your token note: all four reference-bearing artifacts were scanned for GraphQL error frames.
**No `UNAUTHENTICATED` string exists in any artifact**, and the `"errors"` keys that do exist are DTO
fields literally named `errors` (`SendInvitations.errors`, `CompleteApplicationFileUploadsResult.errors`,
`CreateApplicationFileUploadsResult.errors`) — not response frames. `dto-behavior-probes-2026-12-06.json`
carries 54 non-empty `errors` arrays and those are the intentional `Unknown argument "thisArgumentDoesNotExist"`
refusals that ARE its measurement. `deprecated-root-visibility-2026-12-06.json` has 6 `errors` nodes,
all empty. The reference half itself is positive: 722 types, 372 with non-empty field lists, roots
163/309/5, `Role` 27 fields, `capturedAt 2026-12-06T00:56:01+0700` = **17:56Z**, i.e. before your
~18:40Z risk window; nothing HTTP-captured from the reference after it (my two newest artifacts,
`row-leg-replay` 19:04Z and `type-layer-census` 19:08Z, are pure JSON replays of already-tracked halves).

## (b) The 57 units: the mechanism is NOT the live `"!"` rendering — DT-2 needs correcting

DT-2 attributed the 6 roots to the served plane answering the root's type text as a bare `"!"`. That
observation is real (tracked in `root-return-type-two-sided-2026-12-06.json`) but it is **not what
charges them**, because the pairing never reads served type text: `compute_coverage` takes the port
type name from the source-parsed op (`api-surface-diff.py:5127`, built at `:862-864` from
`ROOT_TYPE_TEXTS` parsed at `:635-639`) and then looks it up in the registry at `:5130`.

Re-derived on the current tip, all 6 are `edgeNamesUndeclaredType`:

| root | type named by the edge | `selection.rs` edge | reference field units |
| --- | --- | --- | --- |
| `Mutation/createWebhook` | `Webhook` | `:4610` | 10 |
| `Mutation/deleteWebhook` | `Webhook` | `:4616` | 10 |
| `Mutation/updateWebhook` | `Webhook` | `:4626` | 10 |
| `Mutation/createValidationRule` | `ValidationRule` | `:4605` | 9 |
| `Mutation/deleteValidationRule` | `ValidationRule` | `:4614` | 9 |
| `Mutation/updateValidationRule` | `ValidationRule` | `:4621` | 9 |

So the mechanism is one line: **the edge resolves to a name that `typeRegistry` does not contain** —
`registry_types.get(port_type_name or "")` at `:5130` returns `None` for `Webhook`/`ValidationRule`
(verified absent from the 248 keys on this tip), so `port_fields` stays empty and the block charge at
`:5137-5141` bills the reference type's whole field list. `Webhook` = 10 fields, `ValidationRule` = 9
in the tracked reference half → 3×10 + 3×9 = **57**, and 6 type units.

The two classes are therefore the **same product cause** — a type the port has never declared — seen
from two directions: DT-1's 46 roots fail earlier (no edge at all, so the name is `""`), DT-2's 6 roots
get a name and fail at the registry lookup. Both land in the identical `if not port_fields:` branch,
which is exactly why the published ratio cannot tell them apart. Re-derived split: `noEdge` 46 roots /
703 units / 20 distinct types, `edgeNamesUndeclaredType` 6 roots / 57 units / 2 distinct types,
`703 + 57 = 760` and `46 + 6 = 52` — both tie to the published cells, and 0 roots fall in the other two
cause buckets.

## (a) The leg that makes a missing edge a named row

Prototype: `rust/tools/dto-field-parity-rootleg.py` (mine, tracked). Measured output on this tip
(`root-return-type-leg-2026-12-06.json`):

```
REPLAY richRoots=409 paired=357 unpaired=52 fieldUnits=3802 nameHits=3802 chargedUnits=760
CAUSE noEdge                   roots=46 fieldUnits= 703 types=20
CAUSE edgeNamesUndeclaredType  roots= 6 fieldUnits=  57 types=2
TIE_OUT_OK=true
```

Row schema it emits per penalised root — the piece the ledger is missing today:

```
kind, root, refType, refFieldUnits, portReturnNamedType, cause, typeInPortRegistry,
sourceEdgeLine (selection.rs:LINE of the ROOT_TYPE_TEXTS/ROOT_FIELDS entry, or null)
```

Suggested integration in `compute_coverage`, next to the existing block charge (`:5135-5141`) — one new
row kind so the gap is attributable instead of anonymous:

```python
if not port_fields:
    total["dtoFields"] += len(ref_type["fields"])
    mismatched["dtoFields"] += len(ref_type["fields"])
    add("metadata/dto", "%s.%s/returnType" % (kind, op),
        "reference returns %s (%d fields)" % (ref_named, len(ref_type["fields"])),
        "noEdge" if not port_type_name else "typeAbsentFromRegistry",
        line_for(port_meta["rootTypeLines"].get(op), op, "dto", "metadata"),
        "dto-root-return-type")
    continue
```

plus one extra denominator so the ratio says what it means: `total["dtoRootLinks"] += 1` next to
`:5134`, `hit["dtoRootLinks"] += 1` next to `:5142`, rendered as a new cell
**`DTO root links 357/409 (87.3%)`** — the same split the `dtoTypes` cell already computes, but now
paired with **52 rows carrying the root name and the `selection.rs` line** instead of 760 anonymous
field units. Nothing is removed from `dtoFields`, so the change is additive and the old cells stay
comparable across batches.

Anti-gaming property, asserted in code rather than in prose (this is what stops 83.3% from standing
still while edges go missing):

```
unpairedRoots        == dtoTypesDenominator - dtoTypesNumerator      (52 == 409 - 357)
chargedUnits         == dtoFieldsDenominator - dtoFieldsNumerator    (760 == 4562 - 3802)
sum(rows.refFieldUnits) == chargedUnits                              (760)
fieldUnits == nameHits == dtoFieldsNumerator                          (3802 == 3802, on the paired set)
```

`--expect-types` / `--expect-fields` carry the published cells in; if the identities stop holding the
tool exits **3** with one `TIE_OUT_FAIL` line per broken identity. Flip proof, run just now:

```
python3 rust/tools/dto-field-parity-rootleg.py --expect-types 409/409 --expect-fields 4562/4562
FLIP_RC=3   TIE_OUT_FAIL unpaired=52 != 0
            TIE_OUT_FAIL chargedUnits=760 != published dtoFields gap 0
            TIE_OUT_FAIL fieldUnits=3802 nameHits=3802 != published dtoFields numerator 4562
            TIE_OUT_OK=false
```

Three flip pins worth landing with the leg: (1) delete one `ROOT_TYPE_TEXTS` entry → `noEdge` roots +1,
`dtoFields` numerator unchanged, **and a new row appears** (today that edit moves only a percentage);
(2) rename one registry key so a resolvable edge points at a non-existent type → `noEdge` unchanged,
`edgeNamesUndeclaredType` +1; (3) add an edge for one of DT-1's 46 roots → `dtoRootLinks` numerator +1
and `dtoFields` numerator +that type's field count, which is the coupling that makes the field column
move when the root layer moves.

## The one thing the leg must not lose: membership comes from the live probe

`--no-live` (source `kinds` instead of the served-plane probe) reproduces the **penalty** but not the
**denominator**: `richRoots=395 paired=343 fieldUnits=3762` while `unpaired=52` and `chargedUnits=760`
stay identical, and it exits 3 on the tie-out. That 14-root / 40-unit difference is the
`kindsLive` filter (`:5182`, applied at `:4870`) doing real work, and the 14 roots are:

`checkCustomDomainValidRecords`, `checkPublicDomainValidRecords` (→`DomainValidRecords`), `checkoutSession`
(→`BillingSession`), `getAuthTokensFromLoginToken`, `getAuthTokensFromOTP`,
`getAuthTokensFromSSOExchangeToken`, `getAuthTokensFromTwoFactorAuthenticationRecoveryCode`,
`getAuthorizationUrlForSSO`, `getLoginTokenFromCredentials` (auth/billing returns), and all five
Subscription roots `eventLogsLive`, `exportRecords`, `logicFunctionLogs`, `onAgentChatEvent`,
`onEventSubscription`. Zero roots go the other way.

Two consequences: the leg must keep the live membership input (a source-only variant silently drops 14
roots, mostly auth — the same files the 15 open `rest | route-extra` rows live in), and the Subscription
roots only reach the *coverage* denominator through that probe, which is another reason DT-14's row-leg
hole (`:4444`) is worth closing while the same lines are being edited.
