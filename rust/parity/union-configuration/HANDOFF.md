# HANDOFF — union-aware projection for `PageLayoutWidget.configuration`

Task #207. This patch lives in files owned by the **core-workflows lane**
(session `91b13310`): `metadata/api/service.rs`, `metadata/api/page_layout_position.rs`,
`metadata/api/handlers.rs`. The union-configuration lane does not touch them.

## Why this is needed

The union-configuration lane declared `PageLayoutWidget.configuration` as the
`WidgetConfiguration!` union and taught `selection.rs` to validate a member
selection against it (UNION_REGISTRY entry + OBJECT_FIELD_TYPES row
`("PageLayoutWidget", "configuration", "WidgetConfiguration!")` + tests). That
makes a union-shaped query *pass validation*.

Projection still runs through `service.rs::project()`, which today ignores
`FieldSelection.type_condition`. So for a query like:

```graphql
configuration { __typename ... on BarChartConfiguration { configurationType layout } }
```

the port (a) has no `__typename` to answer, and (b) leaks the sibling keys of
other members as `null` because the handler returns the raw configuration JSONB
object. The reference returns only the named member's requested fields plus
`__typename`. The two changes below close that.

The reference resolves the member name from the `configurationType` enum value
(`WidgetConfigurationTypenameByConfigurationType.ts`). That mapping is already
reproduced in this lane's `selection.rs::widget_configuration_typename`
(`pub`, line ~11457) — this patch imports it rather than re-declaring it.

---

## 1. `page_layout_position.rs` — add `configuration_node`

Mirror of the existing `position_node` (line 3). Inject `__typename` from the
`configurationType` discriminator; leave the node unchanged when there is no
matching member (so non-union shapes and scalars are served verbatim, exactly as
`position_node` does today).

Append to `rust/crates/server/src/metadata/api/page_layout_position.rs`:

```rust
pub fn configuration_node(configuration: &Option<Value>) -> Option<Value> {
    let Some(object) = configuration.as_ref().and_then(Value::as_object) else {
        return configuration.clone();
    };
    let Some(type_name) = object
        .get("configurationType")
        .and_then(Value::as_str)
        .and_then(super::selection::widget_configuration_typename)
    else {
        return configuration.clone();
    };
    let mut resolved = serde_json::Map::new();
    resolved.insert("__typename".to_string(), json!(type_name));
    for (key, value) in object {
        resolved.insert(key.clone(), value.clone());
    }
    Some(Value::Object(resolved))
}
```

Add a test in the same `mod tests` (mirrors `position_node_names_the_union_member_the_layout_mode_selects`):

```rust
#[test]
fn configuration_node_names_the_union_member_the_type_selects() {
    assert_eq!(
        configuration_node(&Some(
            json!({ "configurationType": "BAR_CHART", "layout": "VERTICAL", "url": "https://leaked.invalid" })
        )),
        Some(json!({
            "__typename": "BarChartConfiguration",
            "configurationType": "BAR_CHART",
            "layout": "VERTICAL",
            "url": "https://leaked.invalid"
        })),
        "the node is tagged; sibling pruning happens in project()"
    );
    assert_eq!(
        configuration_node(&Some(json!({ "configurationType": "IFRAME", "url": "x" }))),
        Some(json!({ "__typename": "IframeConfiguration", "configurationType": "IFRAME", "url": "x" }))
    );
    assert_eq!(
        configuration_node(&Some(json!({ "body": "text" }))),
        Some(json!({ "body": "text" })),
        "a configuration with no union discriminator is served unchanged"
    );
    assert_eq!(configuration_node(&None), None);
}
```

The `__typename` here is the value `project()` reads to pick the member; it is
not itself a union member field, so a client that does not request `__typename`
never sees it (change 2 drops it when not selected).

---

## 2. `service.rs:1692` — tag the configuration node in the DTO

Currently:

```rust
        "position": position_node(&widget.position),
        "configuration": widget.configuration,
```

Change the second line to route through the new helper:

```rust
        "position": position_node(&widget.position),
        "configuration": configuration_node(&widget.configuration),
```

Import alongside the existing `position_node` import (page_layout_position is
already pulled into `service.rs`).

---

## 3. `service.rs::project()` (~2189) — honor inline-fragment `type_condition`

`pub fn project(base: &Value, selection: &[FieldSelection]) -> Value` (line 2178).
Inside `for field in selection {` (line 2189), before `let key = ...`
(line 2190), add a discriminator guard:

```rust
    for field in selection {
        if let Some(condition) = field.type_condition.as_deref() {
            if let Some(actual) = base.get("__typename").and_then(Value::as_str) {
                if actual != condition {
                    continue;
                }
            }
        }

        let key = field.response_key().to_string();
        // ... unchanged below
```

Behavior this must produce (verified against the reference at 127.0.0.1:3001,
read-only):

- `configuration { __typename ... on BarChartConfiguration { configurationType layout } }`
  on a BAR_CHART row whose JSONB carries a leaked `"url"` →
  `{"__typename":"BarChartConfiguration","configurationType":"BAR_CHART","layout":"VERTICAL"}`
  (the `url` sibling is dropped because it lives under no selected member).
- The same document against an IFRAME row →
  `{"__typename":"IframeConfiguration"}` only; the `BarChartConfiguration`
  fragment's `configurationType`/`layout` are skipped.
- A field whose `type_condition` is `None` (a leaf, or a plain nested object
  selection) is always kept — unchanged behavior.
- When `base` has **no** `__typename` (non-union node, or the client selected
  neither `__typename` nor a member), the guard is inert and every field is kept
  — this is what preserves existing object-fragment behavior such as
  `position { ... on PageLayoutWidgetGridPosition { row } }`, where
  `position_node` already sets the concrete `__typename`.

`FieldSelection.type_condition` is `Option<String>` (graphql.rs:37), populated
for both inline fragments and named fragments; a flattened member fragment's
child fields carry the member name, matching `__typename` exactly.

Add a projection test in the existing `project` test group:

```rust
#[test]
fn project_skips_member_fragments_the_union_typename_does_not_match() {
    let base = json!({
        "__typename": "BarChartConfiguration",
        "configurationType": "BAR_CHART",
        "layout": "VERTICAL",
        "url": "https://leaked.invalid"
    });
    let selection = vec![/* __typename (type_condition: None),
                            a BarChartConfiguration fragment (configurationType, layout),
                            an IframeConfiguration fragment (url) */];
    assert_eq!(
        project(&base, &selection),
        json!({
            "__typename": "BarChartConfiguration",
            "configurationType": "BAR_CHART",
            "layout": "VERTICAL"
        })
    );
}
```

(Construct the `FieldSelection` vec the way the surrounding project tests do —
each fragment field sets `type_condition: Some("BarChartConfiguration")` /
`Some("IframeConfiguration")`, the `__typename` field leaves it `None`.)

---

## 4. `handlers.rs:5766` — the VIEW-shape assertion now carries `__typename`

A VIEW widget's configuration node is now tagged (change 1). Update:

```rust
            json!({ "configurationType": "VIEW" })
```

to:

```rust
            json!({ "__typename": "ViewConfiguration", "configurationType": "VIEW" })
```

Only if that assertion compares the *projected* node. If it compares the raw
stored row (before `configuration_node`), leave it — the raw JSONB is untouched.
Run `cargo test -p nudge-server --lib` and adjust whichever way it fails.

---

## 5. OPTIONAL — DB hygiene, `page_layouts.rs` `persistable_configuration`

`__typename` inside the stored JSONB column is **invisible on the wire**
(resolveType/`configuration_node` recomputes it from `configurationType`), so a
leaked `__typename` in a persisted row is cosmetic. If you want writes to drop
client-supplied `__typename` before it is stored, strip it at the three
`configuration` bind sites in `page_layouts.rs` (~712, ~987, ~1124) with a small
`persistable_configuration()` that removes a top-level `__typename` from the
object. Not required for parity; skip if you prefer a smaller diff.

---

## After applying

1. `cargo fmt --all`
2. `cargo clippy -p nudge-server --all-targets -D warnings`
3. `cargo test -j 2 -p nudge-server --lib` — the union-configuration lane's
   `configuration_requires_a_member_selection` (selection.rs:15810) already
   passes on the declaration alone; changes 1–3 make the *response* match. The
   reference message strings those tests pin:

   - bare leaf → `Field "configuration" of type "WidgetConfiguration!" must have a selection of subfields. Did you mean "configuration { ... }"?`
   - plain `url` → `Cannot query field "url" on type "WidgetConfiguration". Did you mean to use an inline fragment on "IframeConfiguration"?`
   - `__typename` alone → no error
   - `... on BarChartConfiguration { ... }` → no error
   - unknown member → `Unknown type "NopeConfiguration". Did you mean "NotesConfiguration", "ChatConfiguration", "FilesConfiguration", "ViewConfiguration", or "FieldConfiguration"?`
   - foreign spread → `Fragment cannot be spread here as objects of type "WidgetConfiguration" can never be of type "PageLayoutWidget".`

## State when handed over

- selection.rs (union declaration + validation + `widget_configuration_typename`)
  and dashboard.rs (PAGE_LAYOUT_QUERY rewritten to inline-fragment form) are done
  in the union-configuration lane — no action needed here.
- Changes 1–3 above are the only remaining server work for full wire parity; the
  client query already requests the member fragments, so a BAR_CHART widget that
  leaks `url` will keep leaking it on the wire until change 3 lands.
