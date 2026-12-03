# The `@deprecated` contract leg

Ledger #229. `rust/tools/api-surface-diff.py` scores what each side's schema *says* about deprecation,
not just which members exist. Before this leg the differ only scored deprecation on `ENUM` values
(`enum-value-deprecated`, `enum-value-deprecation-reason`); a field, root field, argument or input field
the reference marks `@deprecated` was invisible unless its name also differed.

## What it emits

Four row kinds, one per divergent `(type, member)` pair, on surfaces `metadata/field`,
`metadata/root-field`, `metadata/argument`, `metadata/input-field` and the four `core/…` equivalents:

| kind | member class |
| --- | --- |
| `field-deprecated` | an `OBJECT`/`INTERFACE` field |
| `root-field-deprecated` | a `Query`/`Mutation`/`Subscription` field |
| `argument-deprecated` | an argument of a root field |
| `input-field-deprecated` | an `INPUT_OBJECT` field |

A pair is **divergent** when `isDeprecated` differs, or when both sides mark it deprecated and their
`deprecationReason` strings differ. A member both sides deprecated with the same reason is parity and
emits nothing.

The enum kinds are unchanged: `PageLayoutTabLayoutMode.CANVAS` stays the enum leg's row, so this leg's
denominator is the reference's 51 `/metadata` deprecations minus that one value.

## Members that exist on only one side

A member one schema does not declare at all gets **no deprecation row** here. That gap is the name-set
legs' (`dto-field-missing`, `input-field-missing`, `op-missing`, and their `-extra` twins), and a second
row for the same absence would read as two divergences.

Measured exception: a deprecated member whose **enclosing type appears in no row of the run** is not
covered by any leg, so the leg emits a `deprecation-unmeasurable` marker row naming the type rather than
passing silently. The check is against the rows already collected in the same run, so it cannot go stale
if another leg later learns to file that type.

`deprecation-unmeasurable` is also the kind used for the `/metadata` plane's single-sidedness: the port's
`/metadata` rejects `__schema`/`__type` with `GRAPHQL_VALIDATION_FAILED` (see
`rust/parity/deprecation/port-live-2026-12-03.json`), so its port half comes from the Rust registries the
differ parses out of `rust/crates/server/src/metadata/api/selection.rs`, and those registries carry a
deprecation only for enum values (`ENUM_VALUE_DEPRECATIONS`). One marker per member class says so on the
ledger. Marker rows carry a `measurement gap:` note, so they are counted in `totals.measurementGaps` and
stay out of `totals.apiDivergences`.

## Evidence in this directory

| file | what it is |
| --- | --- |
| `reference-live-2026-12-03.json` | every deprecation the running reference publishes, per plane, from `rust/tools/measure-reference-deprecations.py` |
| `port-live-2026-12-03.json` | the same query against the port: 2 rows on `/graphql`, and the `/metadata` introspection refusal |
| `upstream-census.json` | `@deprecated` declarations counted in the pinned Twenty source tree (`rust/tools/deprecation-census.py`) |

The reference capture answers "what is the contract"; the census answers "where is it declared". A
decorator that is never mounted on a plane appears in the census and not in the capture, so the capture is
what the leg is scored against.

## Re-measuring

```sh
python3 rust/tools/mint-reference-token.py    # writes /tmp/ref-token-creds.json
python3 rust/tools/mint-port-token.py http://127.0.0.1:3000 /tmp/nudge-token-mine.json
python3 rust/tools/measure-reference-deprecations.py /tmp/ref-token-creds.json \
    > /tmp/reference-deprecations.json        # read-only introspection, no mutating operation
OUT_DIR=/tmp/dp-run UI_PARITY_MD=/tmp/dp-run/UI_PARITY.md python3 rust/tools/api-surface-diff.py
python3 rust/tools/api-surface-diff.py --deprecation-selftest   # server-free
```

Both `OUT_DIR` and `UI_PARITY_MD` must be redirected when the tool is run from a lane worktree: their
defaults write `rust/parity/backend/api-surface-diff-<date>.json` and the generated block inside
`rust/UI_PARITY.md`, which belong to the integrator.

`--deprecation-selftest` needs no server. It asserts the three introspection selections still ask for
`isDeprecated`/`deprecationReason`, that parity and one-side-only members emit nothing, that a changed
flag, a changed reason, a root field, an argument and an input field each fire with their own kind, and
that a single-sided plane adds its marker rows.

## Measured numbers (2026-12-03, branch base `1441a87b`)

Reference side, live introspection: 51 deprecations on `/metadata` (30 object fields, 11 root fields,
1 argument, 8 input fields, 1 enum value) and 4 on core `/graphql` (1 object field, 3 input fields).

Port side, live: 2 on core `/graphql`, none on `/metadata` (introspection refused; the registries declare
no deprecation for these four classes).

| | before | after |
| --- | --- | --- |
| `totals.rows` | 142 | 198 |
| `totals.apiDivergences` | 142 | 189 |
| `totals.measurementGaps` | 0 | 9 |
| ledger groups | 70 | 113 |

New rows: 47 divergence rows (`field-deprecated` 28, `root-field-deprecated` 11,
`input-field-deprecated` 7, `argument-deprecated` 1, all on the `/metadata` plane) plus 9
`deprecation-unmeasurable` markers (4 port-side-source and 3 type-absent on `/metadata`, 2 type-absent on
core). Core emits 0 divergence rows: `RichTextCreateInput.blocknote` and `RichTextUpdateInput.blocknote`
carry the reference's reason verbatim, and `RichText.blocknote` / `RichTextFilterInput.blocknote` are
reference-only types.

The 142 pre-existing rows are byte-identical between the two runs - same cases, same order, same `byKind`
counts, no kind removed - so the leg is additive. Re-prove it with the two artifacts and:

```sh
python3 - <<'EOF'
import json
NEW = {"field-deprecated", "root-field-deprecated", "argument-deprecated",
       "input-field-deprecated", "deprecation-unmeasurable"}
a = json.load(open("/tmp/dp-before/api-surface-diff-2026-12-03.json"))
b = json.load(open("/tmp/dp-after/api-surface-diff-2026-12-03.json"))
assert [json.dumps(r, sort_keys=True) for r in a["rows"]] == \
       [json.dumps(r, sort_keys=True) for r in b["rows"] if r["kind"] not in NEW]
print("additive", len(a["rows"]), "->", len(b["rows"]))
EOF
```

## Known limits

- The `/metadata` port half is a source declaration, not a wire answer. Closing it means publishing
  `isDeprecated`/`deprecationReason` from the metadata responder, which no row here claims.
- The reference's 8 `/metadata` input fields are compared against `INPUT_TYPES` name sets; the port's
  `IndexFilter` type is absent there, so that one member is a type-absent marker instead of a pair.
- Deprecation on a member the port declares but the reference does not is scored (`portDeprecated` is
  tallied per class in `coverage.<plane>.deprecation.classes`) but produced no row in this run.
