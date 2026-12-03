# Re-check on merged main — the two stale `/metadata` envelope pins

Measured 2026-12-03T09:3xZ. Tree under test: main `89d0dd71` (batch R legs `def539ff`, `b927f61e`,
`89e9332e` merged). Reference: `http://127.0.0.1:3001/metadata`, read-only, token from
`rust/tools/mint-reference-token.py`.

## Why this re-check exists

The batch R canonical harness leg went red on two tests (`/tmp/batchR-harness.log:3303-3327`):

```
collections.rs:1283:13  assert_eq!(data, Value::Null, "{root} must be gone")
                        left: Object {"getPageLayout": Null}   right: Null
roles.rs:1715:9         assert_eq!(data, Value::Null)
                        left: Object {"getPageLayout": Null}   right: Null
```

Both pinned `data == Value::Null` for the root `getPageLayout`, which the merged writer
(`handlers.rs:283`, the `root_declares_nullable_data` arm from `def539ff`) now answers with keyed
partial data. `service.rs:5529` and `selection.rs:15979` already pinned the new contract, so main was
internally inconsistent: three sites measured the same arm two different ways.

## Reference measurement (decides which side is stale)

`main-recheck-reference-notfound.txt` / `main-recheck-reference.json` (`rows`), one request per root,
`{ id: "<fresh uuid>" }` never persisted anywhere (all reads):

| root | reference declared type (from its own leaf-rule message) | `data` on NOT_FOUND |
| --- | --- | --- |
| `getPageLayout` | `PageLayout` | `{"getPageLayout": null}` |
| `getPageLayoutTab` | `PageLayoutTab!` | `null` |
| `getPageLayoutWidget` | `PageLayoutWidget!` | `null` |
| `getView` | `View` | `{"getView": null}` |
| `getViewField` | `ViewField` | `{"getViewField": null}` |

The type texts come from the reference itself — `Field "getPageLayout" of type "PageLayout" must have
a selection of subfields.` — because introspection is disabled on that plane, so the nullability is
read out of an error message rather than guessed. They agree byte-for-byte with the port's
`ROOT_TYPE_TEXTS` (`selection.rs:4607-4611`, `:4622`), which is what
`root_declares_nullable_data` (`selection.rs:12544`) reads.

Conclusion: the merged arm is correct and the two test pins were stale. The assertions were
re-pointed at the measured contract with the same strictness (a whole-`data` literal, not a
`matches!` or an `is_object()`), and the `Value::Null` expectations for the two non-null roots stayed
untouched — a flip of the merged arm still turns the keyed assertion red.

Error bodies also re-confirmed on the reference (`main-recheck-reference-errorbodies.txt`):
status 200, error keys `['message','extensions']`,
`extensions = {"code":"NOT_FOUND","userFriendlyMessage":"An error occurred."}`, no `locations`, no
`subCode`, message echoes the id (`Page layout with ID "<uuid>" not found`).

## The document change in `roles.rs`

`roles.rs:1710` sent `query($id: UUID!) { getPageLayout(id: $id) { id } }`. The reference answers that
document with a validation error, not a not-found — `main-recheck-reference-errorbodies.txt`:

```
http 200, data key absent, message: Variable "$id" of type "UUID!" used in position expecting type "String!".
locations: [{1,7},{1,39}], extensions.code: GRAPHQL_VALIDATION_FAILED
```

The port served it through to `NOT_FOUND` (that is how the `codes` assertion at `roles.rs:1714`
passed on a `UUID!` document). The test now sends `$id: String!`, the type the reference declares and
the type the port's own `ARG_SPECS` declares (`selection.rs:5233`), so the pin measures the envelope
instead of a document the reference would refuse.

## OPEN row this re-check opens (port-side, measured two-sided)

The port accepts a `UUID!` variable in a position its own table declares `String!` for
`getPageLayout`, where the reference rejects it. The code that should catch it exists and is correct —
`validate_arguments` (`selection.rs:12238`) finds `getPageLayout` in `ARG_SPECS`, and
`position_compatible`/`type_compatible` (`selection.rs:11704-11728`) compare bare names with `==`, so
`UUID` vs `String` is incompatible — and the sibling case is pinned by a passing test for
`deleteView` (`selection.rs:12909-12914`). So the variable check is *reached* for some roots and not
for `getPageLayout`; the deciding call site is not yet measured. `is_validated_root`
(`selection.rs:12539`) has no production caller, only the tests at `:12754-12762`.

Adjacent, already recorded and not re-opened here: on a pure validation failure the reference omits
the `data` key (`main-recheck-reference-errorbodies.txt`, `hasDataKey=False`) while
`ResponsePayload::to_json` (`handlers.rs:105`) always inserts `data`, and the reference carries two
`locations` entries the port does not emit — the `error-hasData` rows at `UI_PARITY.md:6409` and the
`locations` task #249.
