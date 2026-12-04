# Superseded: the route-addressing pass

Artifacts of the reverted pass that addressed the record side panel with the record route
(`/objects/people/{id}`) instead of the list route plus a `?panel=` query, and that had removed the
add-column roving helpers. They stay here because they are the only measurement that pass has, not
because they describe the product.

`flip-216-focus-and-route.sh` ran three legs against the then-current tree:

| leg | what it mutated | what the log shows |
| --- | --- | --- |
| base | nothing | `the_add_column_popup_moves_the_focus_into_its_option_list ... ok`, `1 passed` |
| U1 | deleted `"ArrowDown" => Some(0),` from the search-field key handler | `... FAILED`, `0 passed; 1 failed`; restore leg `1 passed` |
| U2 | flattened the option `tabindex` to a literal `-1` | `... FAILED`, `0 passed; 1 failed`; restore leg `1 passed` |
| U3 | inserted a `parse_panel_overlay` helper into `impl PanelEntry` | **no `test result:` line** — the log is `error[E0308]` (`Option<&str>` vs `Option<String>`) plus `could not compile nudge-front-app`, so the leg never ran |

Two readings follow from that table, and both are why the suite was rewritten rather than reused:

1. **U3 was never a flip proof.** Its non-zero exit came from a compile error in the patch itself, so
   it says nothing about whether `the_side_panel_is_addressed_by_the_record_route` can detect the
   overlay form. The current instrument's panel legs (`W1`–`W3` in `../flip-216c-roving-and-panel.sh`)
   fail inside a compiled test instead.
2. **U1/U2 anchor literals that no longer exist.** `record_index.rs` now spells the entry step as
   `"ArrowDown" => Some(AddColumnStep::Item(0))` and the option order as
`tabindex=move || if roved.get() == index { "0" } else { "-1" }`, so re-running this
   script stops at `assert src.count(old) == 1` under `set -eu` and measures nothing.

`flip-216-U3-restore.log` is the evidence that the old pin did exist and passed on that build:
`side_panel::tests::the_side_panel_is_addressed_by_the_record_route ... ok`. That pin asserted
`markup.contains("params.get().get(\"id\")")` and that no `parse_panel_overlay` existed — the exact
opposite of the restored rule, so it was replaced by
`the_panel_opens_as_an_overlay_query_on_the_list_route` and
`the_routed_panel_leaves_the_focus_to_the_browser`.
