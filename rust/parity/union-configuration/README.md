# union-configuration parity — task #207

`PageLayoutWidget.configuration` is a **GraphQL union** (`WidgetConfiguration!`)
in the reference, not a scalar JSON blob. This lane makes the port's metadata
plane declare and validate it as a union.

## Scope owned by this lane

- `rust/crates/server/src/metadata/api/selection.rs`
  - `WidgetConfiguration` entry in `UNION_REGISTRY` (~29 members, exact field
    lists per member) + `("PageLayoutWidget", "configuration",
    "WidgetConfiguration!")` in `OBJECT_FIELD_TYPES`.
  - `pub fn widget_configuration_typename` — maps a `configurationType` enum
    value to its union member name (the reference's
    `WidgetConfigurationTypenameByConfigurationType`). Returns `None` when no
    member matches.
  - Tests: `configuration_requires_a_member_selection` (6 reference message
    strings pinned) + `widget_configuration_typename_tracks_the_reference_discriminator`.
- `rust/crates/front-app/src/dashboard.rs`
  - `PAGE_LAYOUT_QUERY` (:53) rewritten to the union inline-fragment form. Once
    `configuration` is a union, a bare `configuration` selection fails
    validation, so the client must name member fragments. Each member now
    requests exactly the fields the dashboard reads.
- This directory + `HANDOFF.md`.

## What is CLOSED by this lane (declaration + validation + client)

- A bare `configuration` leaf is rejected with the reference's leaf message.
- A non-member field (`configuration { url }`) is rejected with the
  inline-fragment hint.
- `__typename`-only and `... on MemberField { ... }` selections pass.
- An unknown member / a foreign-object spread produce the reference's messages.
- The dashboard query is valid against the union.

These are proven in `cargo test -p nudge-server --lib` (the union tests run
without a DB; `messages(...)` validates a parsed document directly).

## OPEN — union-aware projection (NOT in this lane's file ownership)

Full wire parity needs `service.rs::project()` to honor inline-fragment
`type_condition` and the DTO to tag the configuration node with `__typename`.
Those files belong to the **core-workflows lane** (session `91b13310`). The exact
patch (file:line + code + the reference shape it must produce) is written in
[`HANDOFF.md`](./HANDOFF.md):

1. `page_layout_position.rs` — add `configuration_node()` (mirror of `position_node`).
2. `service.rs:1692` — `"configuration": configuration_node(&widget.configuration)`.
3. `service.rs::project()` (~2189) — skip fields whose `type_condition != base.__typename`.
4. `handlers.rs:5766` — VIEW assertion gains `__typename` (if it compares the projected node).
5. optional `page_layouts.rs` — strip client `__typename` on write (DB hygiene, wire-neutral).

Until 1–3 land, the union validates and the client sends member fragments, but a
widget whose stored JSONB carries a sibling key (e.g. a BAR_CHART row with a
leaked `url`) will return that sibling as `null` instead of omitting it, and
`__typename` is absent. That is a measured, recorded gap — not a silent pass.

## Fixtures / tools here

- `seed-union-widgets.py <database>` — seeds a DASHBOARD layout + tab + 9 widgets
  across member types; the BAR_CHART row deliberately carries a leaked `url`
  key so projection can be observed pruning it. DB-only, read reference at
  127.0.0.1:3001 without writing.
- `probe-union-configuration.py` — two-sided read-only probe (reference + port)
  over `/metadata` sending the union document cases, writes captures here.
