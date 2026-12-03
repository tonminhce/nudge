# Task #207 — the server half of the `WidgetConfiguration` union projection

Measured 2026-12-03 on `feature/meta-converge-2`. Source of truth: main's two pinned assertions and the
union-types lane's `UNION_REGISTRY` / `widget_configuration_typename`, plus this session's targeted test
leg `/tmp/mc-207-test3.log`.

## What the handoff asked for

The union-types lane landed the registry side (`UNION_REGISTRY`, `widget_configuration_typename`, six
pinned tests, and the inline-fragment `PAGE_LAYOUT_QUERY`) and handed off the **service half**: prune
sibling member fragments inside `project()` for `PageLayoutWidget.configuration`, "keeping its naming".

## What I built first, and what it broke

First attempt (`9c58e48e`): `page_layout_widget_dto` tagged the configuration object through a new
`configuration_node` helper, so the value reaching `project()` carried `__typename`, and the guard read
that key. To make the create-mutation path agree I also changed an existing assertion
(`handlers.rs:5821`, added `"__typename": "ViewConfiguration"` to the expected node).

That second part was wrong — the brief says never change an existing test to get green. The targeted leg
proved it:

```
running 6 tests
metadata::api::service::db_tests::project_skips_member_fragments_the_union_typename_does_not_match ... ok
metadata::api::selection::tests::widget_configuration_typename_tracks_the_reference_discriminator ... ok
metadata::api::page_layout_position::tests::configuration_node_names_the_union_member_the_type_selects ... ok
metadata::api::selection::tests::configuration_requires_a_member_selection ... ok
metadata::api::handlers::tests::page_layout_nodes_returns_typed_layouts_with_nested_tabs_and_widgets ... ok
metadata::api::collections::reference_root_tests::page_layout_create_operations_return_the_reference_nodes ... FAILED

assertion `left == right` failed
  left:  Object {"__typename": String("AggregateChartConfiguration"), "maxDecimalScale": Number(2),
                 "configurationType": String("AGGREGATE_CHART")}
  right: Object {"configurationType": String("AGGREGATE_CHART"), "maxDecimalScale": Number(2)}
TEST_RC=101
```

`collections.rs:1167-1170` is main's own reference-measured assertion: a created widget answers
`configuration` **without** `__typename`. `handlers.rs:5821` (before I touched it) says the same thing
for a seeded `VIEW` widget. Two independent pins, one conclusion: **the node value is the stored JSONB
verbatim.** `position` is the exception — `collections.rs:1163-1167` pins `position` WITH
`__typename`, so the port's two union fields are genuinely asymmetric and I must not unify them.

## Final shape

* `handlers.rs:5821-5822` reverted to main's literal.
* `service.rs:1723` back to `"configuration": widget.configuration`.
* `page_layout_position.rs::configuration_typename(&Value) -> Option<&str>` **derives** the member name
  from `configurationType` through the union-types lane's `widget_configuration_typename` and writes
  nothing.
* `service.rs:2219-2231`, inside `project()`:

```rust
let member_typename = base
    .get("__typename")
    .and_then(Value::as_str)
    .or_else(|| configuration_typename(base));

for field in selection {
    if let Some(condition) = field.type_condition.as_deref() {
        if member_typename.is_some_and(|name| name != condition) {
            continue;
        }
    }
    …
    None if field.name == "__typename" => member_typename.map_or(Value::Null, |name| json!(name)),
```

This gives union semantics without a wire-visible key the reference does not emit: a member fragment
whose condition does not match the discriminator is pruned, and an explicitly selected
`configuration { __typename }` answers `BarChartConfiguration` — which is what graphql-js does through
`resolveType`, since `__typename` on a leaf object is not part of the stored value. A node with no
discriminator (or an unregistered one) stays inert, so the many object-shaped nodes that are not unions
are unaffected.

## Pins

| test | asserts |
| --- | --- |
| `service.rs::project_skips_member_fragments_the_union_typename_does_not_match` | the pruned projection equals `{__typename: "BarChartConfiguration", configurationType: "BAR_CHART", layout: "VERTICAL"}` for an **untagged** base, and a base with no discriminator keeps every selected field |
| `page_layout_position.rs::configuration_typename_names_the_member_without_touching_the_node` | `BAR_CHART`→`BarChartConfiguration`, `VIEW`→`ViewConfiguration`, no `configurationType`→`None`, `NOPE`→`None`, null/number→`None` |
| `collections.rs:1167-1170` (main's, untouched) | the create path emits the raw JSONB |
| `handlers.rs:5821` (main's, restored) | the query path emits the raw JSONB |

## Not proven

- No two-sided capture of a widget `configuration` union selection. The reference's fixture workspace has
  no dashboards (`reference-twenty-live-parity`), so a live page-layout widget row is not reachable
  read-only. The sibling-fragment pruning evidence is the union-types lane's own live `reference.json`
  plus main's pins, not a fresh capture from this lane.
- The legs above have not been re-run since the revert: the canonical batch N harness is in flight and
  the volume is at 98%. **So the `running 6 tests` block above describes the state BEFORE this
  correction.** Treat the corrected code as unverified until the next leg reports.
