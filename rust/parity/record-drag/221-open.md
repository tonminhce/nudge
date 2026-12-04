# #221 record-row drag — visual / behavioural parity: OPEN

No parity is claimed here. The reference is not reachable, so the port side is proven
only at the code + host-test level (see `flip-pins.md`); the visual/interaction layer is
unmeasured against the reference.

## Blocker (measured, not assumed)
`twenty-ref` on `:3001` is down. Re-probed at merge time:
```
curl --max-time 4 http://127.0.0.1:3001/graphql   ->  ref_3001_http=000 rc=7  (connection refused)
```
The Docker VM serving the reference is unresponsive. Until it is back, no reference
capture can be taken, so no A/B parity statement is valid.

## Stale artifacts in this directory
`reference-2026-12-01-*` and `nudge-2026-12-01/03-*` PNGs/JSONs predate batch Y
(`375821ff`) and the row-layer relocation. Treat them as historical only — they are not
evidence for the current build and must be re-captured before any #221 claim.

## What IS proven without the reference
- Decision layer (`record_row_drag_enabled`, `record_row_positions`, `dropped_record_position`,
  `record_row_drop`, `reorder_records`): 18 host pins, each flip-proven RED/GREEN.
- DOM handle marker on the rendered row: `the_record_row_handle_carries_the_sortable_marker`.

## What is NOT proven (the actual gap)
- The pointer wiring `install_row_drag_listeners` (record_index.rs:1252/3762) uses
  `web_sys` events; it only runs in a browser, so host `cargo test` cannot cover it. The
  seam indicator, dragged-row styling, drop reflow, and persisted write still need live DOM
  + pixels against the reference.

## Legs still to measure (exact)
1. L1 drop-seam indicator geometry vs row pitch (33px) at idle / near-seam / over-seam.
2. L2 dragged-row visual during pointermove (transform, shadow, opacity, z-order).
3. L3 drop reflow: DOM order change and any reorder animation on commit.
4. L4 grab cursor state on the handle vs body.
5. L5 keyboard path: Enter/Space pickup → arrow move → drop persists (code exists, DOM unverified).
6. L6 handle focus ring: `.record-header-title[data-dnd-sortable-handle]:focus-visible` (CSS ~5938).
7. L7 persistence round-trip: after drop, a refetch shows the new position (server write in
   `on_commit`) — needs the query plane, not just the DOM.

## Browser-probe checklist (to close #221)
Use the in-app browser tool, not `ui-parity-cdp.mjs` (dead three ways per the app-header note).
- [ ] Bring up `twenty-ref` on `:3001` against a seeded workspace; gate: `curl /graphql` = 200.
- [ ] Build + serve the port on `:3000` (`build-frontend.sh`, then `NUDGE_FRONTEND_DIST` per the
      settings-plane recipe) with the SAME fixtures; confirm the server binary matches the bundle.
- [ ] Open the People view with NO active sorts (row drag is gated off when sorts are active) and 4+ rows.
- [ ] For each state — idle, pointerdown-near-seam, drag-over, after-escape, after-drop,
      keyboard-pickup, keyboard-moved, keyboard-dropped — capture DOM + screenshot on ref AND port.
- [ ] Diff, per leg: seam indicator geometry, dragged-row transform, row pitch, focus ring,
      post-drop order. Record the measured delta number for each; open a follow-up if any ≠ 0.
- [ ] Only after L1–L7 each have a matched ref/port pair may #221 be marked closed.
