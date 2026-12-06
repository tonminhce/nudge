# Proposed `api-surface-diff.py` legs for the DTO layer

Proposal only — `rust/tools/api-surface-diff.py` is the coordinator's file and this lane has not
touched it. Every number is measured with the instruments in this directory
(`dto-field-parity-capture.py`, `dto-field-parity.py --live`, `dto-field-parity-behavior.py`).

## What the current leg cannot see

> Status 2026-12-06: the numbers below are the **pre-fold** reading that motivated the leg. The 42-edge
> batch landed and batch BM12 published `dtoFields 4562/4562` / `dtoTypes 409/409`, so this proposal now
> buys attribution, not coverage — with the gap at zero, a `dto-field-*` row can only appear by deletion,
> and the `dto-root-return-type` leg is what makes a future edge loss visible per root instead of as 760
> anonymous units.

`compute_coverage` (`rust/tools/api-surface-diff.py:5217`, DTO branch `:5251-5281`) charges a whole
reference type's field list when the port side does not resolve (`:5272-5274`). Measured against
2026-12-06 artifacts that yields `dtoFields 3802/4562 (83.3%)`, `dtoTypes 357/409 (87.3%)`, and the
numerator turns out to be *definitionally* the field volume behind the 357 pairable roots
(`paired-vs-unpaired-2026-12-06.json`: paired units `3802`, name hits `3802` → `100.0%`). Two
consequences make the single ratio uninformative:

1. **An all-or-nothing block.** For the 38 unlinked-but-declared pairs (647 units) the leg cannot
   distinguish a port type holding 27 of 27 reference names from one holding 0 — either way it
   charges 27. Deleting field names from `TYPE_REGISTRY` for those 14 types moves nothing.
2. **A free win.** Adding a `ROOT_TYPE_TEXTS` edge moves `dtoFields` by that type's whole field
   count with no field work at all — which is exactly the +40 fields/+14 types the LIVE-vs-SOURCE
   halves differ by (DT-7/DT-8).

## Legs to add

### `dtoRootLink` — new, the real subject of the 760

- **Input:** reference half `roots` + `types`; port half `roots[].returnNamedType` and the port's
  declared type names. Both from the tracked artifacts, not a live fetch.
- **Rule:** denominator = reference roots whose `returnNamedType` is `OBJECT`/`INTERFACE` (409
  today). Numerator = those where the port's root names a type **and** that type resolves with a
  non-empty field list (357 today).
- **Output:** `dtoRootLink 357/409 (87.3%)` plus a closed-set miss census that must sum to the
  denominator difference: `noEdge=46`, `edgeNamesUndeclaredType=6` (`selection.rs:4902/4907/4911/
  4913/4918/4923` — the served text is the bare `"!"`), `scalarReturnSkipped=8` (the `:5255` guard
  hides `deleteView -> Boolean` and 7 siblings, DT-9), `unattributed=0`.

### `dtoFields` — keep the denominator, split the numerator's provenance

- **Input:** same halves.
- **Rule:** denominator unchanged = `Σ refFieldCount` over every reference rich root (4562).
  Numerator = names matched where the pair resolves (3802). **Add** the second ratio
  `dtoFieldsOverDeclared`, deduplicated by type name instead of by root: denominator = reference
  field names over the reference rich types the port declares by name (measured `2140` units over
  `249` types), numerator = the same names found in the port's type (measured `2140`, i.e. `100.0%`).
  Reference rich types total 372, so this ratio also exposes the **123 reference rich types the port
  has never declared** — invisible in `dtoFields`, where an unreached type is charged once per root
  instead of once per type. Anchor:
  `rust/parity/dto-field-parity/declared-type-parity-2026-12-06.json`.
- **Output:** two lines instead of one, so the ledger can say "field content is at parity, root
  reachability is not" without inventing a composite score.

### `dtoTypeLayer` — new, only over resolvable chains

- **Input:** port live field entries (`type`, `namedType`) against the reference's.
- **Rule:** denominator = port fields whose type text resolves (1,207 of 2,140 live,
  `null-return-type-census-2026-12-06.json`: 921 no type node + 12 nameless wrappers); numerator =
  same-named reference field whose wrapper shape (`[T!]!` vs `T!` vs `T`) is identical.
- **Output:** `dtoTypeLayer n/1207` plus `unresolvable=933`. Today the residue is invisible, so a
  lane could report `0 nullability divergences` while 43.6% of the field types were never compared
  (DT-10/DT-11).

## Why this stops 83.3% from standing still

- **Every miss carries a class.** Assert `noEdge + edgeNamesUndeclaredType + scalarReturnSkipped +
  unattributed == 52` and `unattributed == 0`; a new miss shape fails the leg (rc≠0) instead of
  being absorbed into a percentage. That follows the fleet rule that an instrument asserts a
  property rather than snapshotting the tree.
- **Arithmetic tie-out.** Assert `fieldUnits(paired) + fieldUnits(unpaired) == dtoFields.denominator`
  (3802 + 760 == 4562). A rule edit that silently changes the denominator goes red on the spot.
- **Anti-gaming coupling.** Fail if `dtoFields` moves while both `dtoRootLink` and
  `dtoFieldsOverDeclared` are unchanged: a ratio that moves without either layer changing is a
  counting bug, not progress.
- **Reference staleness is visible.** Stamp `capturedAt` and the decoded `tokenExp` of the reference
  half into the generated line. A dead token returns HTTP 200 with an `errors` frame, so the
  reference half must be checked by payload, and a re-measure against an expired token must not
  quietly overwrite an intact half with `UNAUTHENTICATED`.

## Flip pins to land with the legs (each must go red on its own)

1. Delete one field name from a declared-but-unreached type (e.g. `Role.name`-class entry) in
   `TYPE_REGISTRY` → `dtoFieldsOverDeclared` drops, `dtoFields` unchanged. Proves the block-charge
   hole is closed.
2. Add one `ROOT_TYPE_TEXTS` edge for any of the 46 → `dtoRootLink` +1 and `dtoFields` + that type's
   reference field count, `dtoFieldsOverDeclared` unchanged. Proves the free win is now attributed.
3. Make one root publish a nameless `NON_NULL` wrapper → `edgeNamesUndeclaredType`/`noEdge` census
   moves and `unattributed` stays 0. Proves the classification is load-bearing, not decoration.

## Cost

No live reference call in the leg, so the gate stays independent of the ~30-minute token TTL. The
port live half needs the lane server booted against `nudge_ui_parity` on a non-3040 port, which the
measure path already does for the ledger; the counts must stay timestamped because that database is
shared. The capture walk is one `__type(name:)` request per type (597 types, one request each)
because the port's `__schema { types { fields } }` answers type names with empty
field lists while `__type(name:)` on the same type returns the real list — a bulk fetch would
fabricate a `0 fields` surface.
