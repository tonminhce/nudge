# Cell-renderer coverage ledger (task #209)

Closes the display-renderer gap for the four FieldMetadataType values that had
no arm in `record_cell_content` (`rust/crates/front-core/src/record_fields.rs`).

Verdict legend:
- CLOSED = two-sided capture (wire + DOM + computed style) proves parity
- DIVERGENT(file:line) = capture proves a difference
- ONE-SIDED(no reference data) = port behavior pinned by tests + upstream source;
  the live reference exposes no row for the type, so no two-sided capture exists

The reference has no visible row for ANY of the four types. Proof:
`ref-fieldtype-census.txt` (read-only GraphQL probe of :3001 metadata over 10
objects) shows NUMERIC=4, POSITION=7, TS_VECTOR=7 fields are all `isSystem=True`
(workflow/attachment/searchVector internals), and RATING=0 fields exist.
System-only fields are hidden from the record table, and RATING is absent, so no
reference cell can be captured for any of the four. Each type is therefore
ONE-SIDED by environment, not by choice.

## NUMERIC — ONE-SIDED (no reference data)
- Reference contract: no FieldDisplay branch matches NUMERIC
  (`ref-contract.md`; isFieldNumber tests NUMBER not NUMERIC). Cell renders empty.
- Port: `record_fields.rs` returns `CellContent::Text(String::new())` for NUMERIC;
  NUMERIC removed from `is_identifier_display_type` so a NUMERIC label identifier
  stays empty too.
- Port evidence: `port-ssr-dump.txt` (numeric → `<div class="record-table-cell-inner"><span> </span>`).
  Tests: `numeric_cells_render_empty_instead_of_the_raw_value`
  (front-core record_fields.rs:1497),
  `position_and_ts_vector_cells_render_an_empty_display_and_no_chip` label case
  (front-app record_index.rs:5512).
- Ceiling: reference DOM was never observed; empty-cell markup copied from the
  port's existing Text-empty path, consistent with the 21 already-closed types.

## RATING — ONE-SIDED (no reference data)
- Reference contract: FieldDisplay.tsx:126-127 → RatingFieldDisplay → RatingInput
  5-star `role="slider"` (full attribute list in `ref-contract.md`).
- Port: `CellContent::Rating` arm + `record_table_rating` renders role="slider",
  aria-label="Rating", valuemin=1, valuemax=5, valuenow=filled, tabindex=0, five
  `.record-table-rating-star` icons (size 16, IconTwentyStarFilled) with
  data-active per star; color via theme tokens in parity-cells.css.
- Port evidence: `port-ssr-dump.txt` (ratingThree valuenow=3 = 3 active + 2 off;
  ratingFive valuenow=5 all active; ratingNull valuenow=0 none active).
  Tests: `rating_cells_render_a_star_slider_from_the_enum_value`
  (front-core record_fields.rs:1473, incl. RATING_9 clamp→5 and ""→0),
  `a_rating_cell_renders_the_star_slider_and_a_numeric_cell_renders_empty`
  (front-app record_index.rs:5447).
- Ceiling: no reference RATING field/row exists, so the star slider was never
  captured live; geometry (icon advance, 32px row) and hover state unproven.

## POSITION — ONE-SIDED (no reference data)
- Reference contract: POSITION only appears on workflow/association internals
  (census: attachment.position, workflowRun.position, etc.), all isSystem, and no
  FieldDisplay branch matches it. Cell renders empty.
- Port: empty `CellContent::Text(String::new())`.
- Evidence: `port-ssr-dump.txt` (position → empty inner);
  `position_and_ts_vector_cells_render_empty` (front-core record_fields.rs:1510);
  DOM case in record_index.rs:5512.

## TS_VECTOR — ONE-SIDED (no reference data)
- Reference contract: TS_VECTOR only appears as `searchVector` on isSystem fields
  (census lists 7). No FieldDisplay branch matches it. Cell renders empty.
- Port: empty `CellContent::Text(String::new())`.
- Evidence: `port-ssr-dump.txt` (tsVector → empty inner);
  `position_and_ts_vector_cells_render_empty` (front-core record_fields.rs:1510);
  DOM case in record_index.rs:5512.

## Gate results (all run in this worktree)
- `cargo fmt --all --check` → 0
- `cargo clippy -j 2 -p nudge-front-core -p nudge-front-app --all-targets -- -D warnings` → 0
- `cargo test -j 2 -p nudge-front-core --lib` → 146 passed, 0 failed
- `cargo test -j 2 -p nudge-front-app --bins cell` → 10 passed, 0 failed, 1 ignored
  (the ignored test is the dump generator; run `dump_cell_renderer -- --include-ignored --nocapture` to regenerate)
- No DB suites required: every test here is a pure renderer/SSR unit test.

## What remains unproven
- Any two-sided (reference-observed) DOM/style for these 4 types — impossible
  against the read-only :3001 because none of the types renders a cell there.
- RATING pixel geometry and hover interaction (needs a writable workspace with a
  real rating field, which the read-only constraint forbids provisioning).
- Whether the reference empty-cell markup is byte-identical (port reuses its own
  established empty-Text path; not compared to a live reference dump).
