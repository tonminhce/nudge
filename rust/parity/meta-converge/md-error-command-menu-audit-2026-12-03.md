# md-error-envelope command-menu audit — 2026-12-03, main `05e0fbce`

Question: which of `feature/md-error-envelope` (`d8af725c`, merge-base `eb1ae633`) command-menu
rows are genuinely absent from main. Method: `git diff eb1ae633 d8af725c -- rust/crates/server/src/metadata/`
(758 diff lines) row-mapped against the rebased tree's working files. No cargo involved.

The branch's metadata delta is +529/−14 over `handlers.rs`, `page_layouts.rs`, `selection.rs`
(plus api.rs tests and 47 parity/tools files, +13,317 insertions). Its `page_layouts.rs` hunks are
the H2 envelope (superseded by the batch O/R merge) and its `selection.rs:3031` triple is the H5
position row — both already on main.

## Command-menu rows — ALL present on main

| branch row (diff) | main carries it at |
| --- | --- |
| `("commandMenuItems", "CommandMenuItem")` ROOT_FIELDS | `selection.rs:105` |
| `("commandMenuItems", "[CommandMenuItem!]!")` ROOT_TYPE_TEXTS | `selection.rs:4649` |
| positive pin `assert!(is_validated_root("commandMenuItems"))` | `selection.rs:12764` |
| bare-root leaf message (query{ commandMenuItems }) | `selection.rs:14759` (leaf-rule table row, extras `&[]`) |
| root-level bogus subfield (`hotKeys bogusZzz`) | `selection.rs:12788` (`a_subfield_the_reference_command_menu_type_lacks_is_rejected_on_the_root`, same message for `bogusZzz`) |
| edges/node legacy-connection rejection | `selection.rs:12796` (`the_command_menu_root_rejects_the_legacy_connection_caller`) — STRICTER: also asserts the paging/filter unknown-args and `totalCount` |
| live FindManyCommandMenuItems document passes | `selection.rs:12768` (`the_live_command_menu_document_passes_the_selection_validator`, same document) |
| payload union validation (unknown type `Nope` → Did you mean "Role"?, `... on CommandMenuItem` → fragment-spread rejection, bogus member field, bare `payload` leaf + inline-fragment hint, `__typename` accepted) | `selection.rs:16016-16071` (`command_menu_item_payload_selections_are_validated_against_the_union_members`) |
| H5 `("PageLayoutWidget", "position", "PageLayoutWidgetPosition")` + bare-position leaf message | `selection.rs:3034` (triple) and `selection.rs:15961` (exact message), full union suite `:15851`-`:15968` |

## Genuinely absent from main (not command-menu validation rows)

1. **`the_command_menu_items_rejections_carry_only_the_code_extension`** (branch selection.rs
   tests, diff :509): asserts command-menu rejection errors carry extension keys == `["code"]`
   exactly, `subCode` null, `userFriendlyMessage` null. No main test asserts the extension-keys
   shape for the validation layer. Adjacent to the #249 envelope family.
2. **`every_metadata_query_the_frontend_emits_meets_the_selection_validator`** + its data file
   `rust/parity/md-error/frontend-metadata-queries.json` (branch diff :586, file absent on main):
   a 50-row frontend inventory harness (asserts `rows.len() == 50`, the expected root set, every
   inventoried document passes `selection_errors == []`, outside-validator == `["getRoles"]`), plus
   `validate-front-queries.py` and its before/after captures. Landing it on current main requires
   REGENERATING the inventory against main's frontend first — the test reads frontend source files
   at runtime and pins their literal pieces; batch N/S frontend lanes may have moved them.
3. **Anonymous-auth table pins** (branch handlers.rs diff :124/:176 and api.rs diff :10): the
   19-root `PUBLIC_AUTH_ROOT_FIELDS` enumeration, the `anonymous_stub_answer` default table, and
   the operation/argument-gate test. Main carries the CODE (`handlers.rs:1393/:1420/:1448`) but no
   test pins the full tables. These are #227-family rows, not command-menu.

## Verdict

Every command-menu validation row the branch carries is already on main, most with strictly
stronger assertions (the legacy-caller rejection, the union-member suite). The branch is closed
for command-menu. Absences 1-3 are envelope/frontend-inventory/auth-table rows; 1 is small and
squarely in this lane's set; 2 needs an inventory regeneration against main's frontend before it
can land; 3 duplicates the #227 evidence differently (its 21/34 battery) — coordinator's call.
