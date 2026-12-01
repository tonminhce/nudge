# Icon colour + behavioural-state audit (2026-12-01)

Scope: every icon the port renders, its colour in the DEFAULT state and the
behavioural states the reference applies (hover / active / disabled / focus).
Method: live CDP sweep of the authenticated reference
(`ws-…localhost:3001`, `capture-icon-states.mjs`, mouse + keyboard dispatched so
Chrome applies `:hover` / `:focus-visible`) cross-checked against the upstream
styled source (`twenty-2610` `Button.module.scss`, `IconButton.module.scss`,
`NavigationDrawerItem.tsx`, `_mixins.scss#focus-ring`). The port baseline was
swept live on `:3000` (token seeded into `nudge.token`) before and after
injecting the edited `crates/front-app/assets/icon-states.css`.

## Per-icon table (light scheme)

Icon foreground does not change on hover/active/focus for icon buttons; only the
button background and the focus outline change. Object-hue icons keep their hue.

| Icon (context) | default | hover | active | disabled | focus-visible |
| --- | --- | --- | --- | --- | --- |
| IconButton neutral / ghost (search, sidebar-collapse, bell, theme) | p3 0.4 `--t-font-color-secondary` | bg `--t-background-transparent-light`, colour unchanged | bg `--t-background-transparent-medium` | opacity .5, colour unchanged | outline 2px solid `--t-color-blue`, offset 1px |
| IconButton accent | `--t-color-blue` | bg `--t-accent-tertiary` | bg `--t-accent-secondary` | opacity .5 | 2px `--t-color-blue` |
| IconButton danger | `--t-color-red11` | bg `--t-background-danger` | bg `--t-color-red3` | opacity .5 | 2px `--t-color-blue` |
| IconButton success | `--t-color-green9` | bg `--t-color-green3` | bg `--t-color-green4` | opacity .5 | 2px `--t-color-blue` |
| IconButton solid neutral | `--t-font-color-inverted` | bg `--t-background-primary-inverted-hover` | same | opacity .5 | 2px `--t-color-blue` |
| IconButton solid accent/danger/success | white (upstream `display-p3 1 1 1`; port `--t-font-color-inverted`) | bg `--t-color-blue10/red8/green10` | bg `--t-color-blue12/red10/green12` | opacity .5 | 2px `--t-color-blue` |
| IconButton round + solid + accent (disabled) | `--t-font-color-tertiary` | — | — | bg `--t-background-quaternary`, opacity 1 | — |
| Nav utility drawer icon (`currentColor`) | p3 0.4 secondary → primary on hover | colour `--t-font-color-primary`, bg `--t-background-transparent-light` | primary | — | outline 2px `--t-color-blue`, offset -2px (`StyledItem:has(label:focus-visible)`) |
| Nav object drawer icon (People/Companies…) | object hue `--t-color-<hue>10` | hue unchanged, row bg highlight | hue unchanged | — | UA/auto |
| Record column-header icon | p3 0.6 `--t-font-color-tertiary` | none (not a button) | none | — | UA/auto |
| Record chip / avatar | object hue hash (`object_icon_color`) | none | none | — | n/a |

## Deltas measured on the port and their state after the change

Live focus-ring element count (icon-button elements rendering `outline:2px solid
color(display-p3 .276 .384 .837)` when keyboard-focused): reference 19; port
before 8 (those 8 are the menu-item/tab rules already in `primitives.css`, the
icon buttons were on the UA `1px auto rgb(0,95,204)` ring); port after the edited
`icon-states.css` 16.

The port baseline was re-swept on 2026-12-01 against the rebuilt parity Postgres
(`127.0.0.1:5444/nudge_ui_parity`, workspace `225e7928-…`, fixture row Bob Diaz
seeded via `rust/tools/seed-parity-fixture.py`) after that database was lost and
restored; every probe returned live DOM with `authed=true` and a populated
`/objects/people`, so the counts above are post-fix, not a `500 pool timed out`
empty shell. The reference (`:3001`, a separate Docker Twenty) is independent of
that rebuild and its 19-element focus sweep still holds.

| Rule | Reference / upstream | Port before | Port after |
| --- | --- | --- | --- |
| IconButton `:focus-visible` | 2px solid `--t-color-blue` | UA `1px auto` (none) | 2px solid `--t-color-blue` |
| danger non-solid `:hover` | `--t-background-danger` | `--t-color-red3` | `--t-background-danger` |
| danger non-solid `:active` | `--t-color-red3` | (absent) | `--t-color-red3` |
| success non-solid `:hover/:active` | `--t-color-green3` / `--t-color-green4` | (absent) | added |
| solid accent/danger/success bg | `--t-color-blue/red/green9` + hover/active ramp | bg absent (transparent) | added |
| round solid accent `:disabled` | tertiary + quaternary + opacity 1 | only opacity .5 | added |
| ghost/soft `:hover/:active` bg | transparent-light/medium/strong | matched | matched (soft base added) |

Files owned and changed: `crates/front-app/assets/icon-states.css` (state rules),
`crates/front-ui/src/icons/color.rs` (`FONT_INVERTED` token +
`icon_button_foreground` + `ICON_BUTTON_FOREGROUND` matrix, pinned by
`icon_button_foreground_matches_the_state_matrix` and
`icon_button_states_never_shift_the_glyph_foreground`). The colour map is
render-neutral (tests only), so the WASM output is unchanged; the only
render-affecting edit is `icon-states.css`, which was verified by injecting it
into the live `:3000` app.

## Open tasks (outside this lane's owned files)

- Drawer **utility** nav icons bake the object-hue token
  (`crates/front-app/src/layout.rs:39` `navigation_icon` → `object_icon_color`)
  rather than `currentColor`, so the reference `StyledItem` secondary→primary
  hover cascade (`twenty-2610` `NavigationDrawerItem.tsx` `StyledItem:hover`) is
  not reproduced on non-object items. The `.drawer-item` colour cascade itself is
  correct in `crates/front-app/assets/style.css:316-318`; only the baked icon
  stroke does not inherit it.
- **Coloured solid** IconButton glyph uses `--t-font-color-inverted`, which is
  white in light but `p3 0.09` in dark; upstream forces `color(display-p3 1 1 1)`.
  No coloured-solid icon button renders on the audited routes, so the value was
  recorded rather than faked with a raw literal.
- Upstream gates `:hover` behind `@media (hover: hover)` (`_mixins.scss#hover-capable`);
  `icon-states.css` applies `:hover` unconditionally. No difference with a pointer
  (verified live); only affects touch devices.
- Record-chip / object hue mapping re-checked against `color.rs` (`person → blue
  → --t-color-blue10`, matching the reference People nav icon at
  `var(--t-color-blue10)`); consistent with the `record-chip-hue` lane conclusion
  and left unchanged.

Evidence: `reference-states-2026-12-01.json`, `reference-nav-hover-2026-12-01.json`,
`port-states-before-2026-12-01.json`, `port-states-after-2026-12-01.json` (+ PNGs),
capture tool `crates/front-app/../tools/capture-icon-states.mjs`.
