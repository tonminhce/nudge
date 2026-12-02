# enum-dep — enum-value deprecation mechanism (task #184)

Tree: `feature/enum-dep` over base `ba78dde8`. Read-only reference `:3001` (authenticated
introspection via a live `/metadata` token), port evidence via source parse.

## Measured reference facts (raw responses in this directory)

- `enum-dep-2026-12-03-ref-arg-introspection-metadata.json` and
  `...-core.json`: `__Type.enumValues` declares exactly one argument,
  `includeDeprecated: Boolean = false`, on both `/metadata` and core `/graphql`.
- `enum-dep-2026-12-03-ref-plm-metadata-depFalse.json`: reference default view of
  `PageLayoutTabLayoutMode` = `GRID`, `VERTICAL_LIST` (no `CANVAS`).
- `enum-dep-2026-12-03-ref-plm-metadata-depTrue.json`: includeDeprecated:true =
  `GRID`, `VERTICAL_LIST`, `CANVAS` where `CANVAS.isDeprecated = true` and
  `CANVAS.deprecationReason = "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior."`
- `enum-dep-2026-12-03-ref-plm-core-depFalse.json` /
  `enum-dep-2026-12-03-ref-plm-core-depTrue.json`: `PageLayoutTabLayoutMode` is `null` on
  core `/graphql` — it is a `/metadata`-only enum.
- `enum-dep-2026-12-03-ref-enum-sweep-metadata.json`: full `/metadata` sweep — 110
  application `ENUM` types (112 incl. the two introspection meta enums `__TypeKind` and
  `__DirectiveLocation`), exactly ONE deprecated value across the whole set:
  `PageLayoutTabLayoutMode.CANVAS`. The deprecation table is therefore one entry, not invented.
- `enum-dep-2026-12-03-ref-enumvalue-meta.json`: `__EnumValue` fields =
  `name`, `description`, `isDeprecated`, `deprecationReason`.
- `enum-dep-2026-12-03-port-metadata-no-introspection.json`: the port returns
  `GraphQL introspection has been disabled ... "__type" ... "enumValues"` on `/metadata`,
  so the port has no live `/metadata` introspection for the deprecated flag to surface
  through (matches the merged unit tests at `selection.rs:15210`+).

## SDL note (requirement 1c)

The reference exposes no print-schema HTTP endpoint; graphql-js renders
`@deprecated(reason:)` in SDL from the same `isDeprecated`/`deprecationReason`
introspection reported above. The port serves no `/metadata` introspection or SDL, so
`@deprecated` is not a two-sided capturable on this plane — it is derivable one way
from the reference introspection only. Recorded as OPEN, not claimed.

## Port change (selection.rs)

- `ENUM_VALUE_DEPRECATIONS` (one entry) added above `ENUM_VALUES`.
- `enum_value_deprecation`, `enum_values_view(include_deprecated)`,
  `enum_value_projection(...)` added beside `enum_values_of`.
- `ENUM_VALUES` and `enum_values_of` are byte-identical, so the differ's name-only enum
  leg cannot regress; the did-you-mean path is unchanged (deprecated values stay valid
  inputs and stay in suggestions).

## Enum-leg numbers (differ algorithm, this tree)

`metadata` `{compared: 110, referenceDeclared: 110, valueOrderMatches: 110,
valueOrderDiffers: 0, rowsEmitted: 0}`; `core` `21/21`. Before and after are identical —
the `enum-value-missing CANVAS` row was already closed by batch G (`986006b0`,
`selection.rs:7807-7810`), not by this lane. The deprecation mechanism this lane adds is
not measured by the name-only enum leg; it is pinned by three unit tests and the
two-sided reference capture above.

## Open / not proven two ways

- No live `/metadata` introspection parity for the deprecated flag (port disables
  introspection there by design) — mechanism is source registry + projection + unit
  tests, plus a one-directional reference capture.
- The core-plane `__EnumValue` projection that filters by `includeDeprecated` lives in
  `query/entry/schema.rs` / `graphql.rs` (lane `feature/enum-select`), outside this
  lane's file set; no core enum carries a deprecated value in the reference sweep.
