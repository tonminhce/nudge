# #314 member-typing block: flip suite verdicts (2026-12-04, tip `26a7124a`)

Six pins, two drivers. Every leg is a one-line break of the production writer, applied to the working tree,
run as `cargo test -p nudge-server --lib -j 4 -- <the six pins>` in `CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection`,
then byte-exactly restored. Verdicts are read from the `^`-anchored rc markers echoed into the driver logs
(`/tmp/ci314-flips.log`, `/tmp/ci315-flips.log`), never from the wrapper exit code.

Pins under test (module run counts: `query::entry::schema` 21 passed / 0 failed, `query::entry::graphql` 87 passed / 0 failed):

| pin | file:line | asserts |
| --- | --- | --- |
| `the_filter_member_table_matches_the_measured_reference_mapping` | `rust/crates/server/src/query/entry/schema.rs:2164` | the 18-pair `FieldMetadataType -> filter type` table equals the live capture, `len() == 18`, and the 7 deliberately absent types each carry their stated reason |
| `filter_input_members_take_the_measured_reference_filter_type_per_field` | `schema.rs:2237` | 23 typed fixture members take the table's type, the NUMBER/`dataType=int` split, the SELECT name rule, `and`/`or`/`not` shapes, exactly 3 JSON fallbacks, zero `[<Object>FilterInput!]` |
| `the_sdl_surface_types_filter_input_members_as_the_reference_does` | `schema.rs:2316` | the SDL text carries the same 25 member lines and exactly 3 `: JSON` lines |
| `the_reference_cursor_members_publish_the_reference_scalar_types` | `graphql.rs:13461` | specs: `PageInfo.startCursor` -> `ConnectionCursor`, `<Object>Edge.cursor` -> `NON_NULL(Cursor)` |
| `the_sdl_surface_types_the_cursor_members_as_the_reference_scalars` | `graphql.rs:13497` | SDL: `startCursor: ConnectionCursor`, `cursor: Cursor!` |
| `the_specs_surface_types_filter_input_members_as_the_reference_does` | `graphql.rs:13540` | the introspection specs carry the table's types (`NoteFilterInput.attachments`, `TaskFilterInput.title/assigneeId/and`) and publish no `":JSON"` member |

## Legs

| leg | file | break applied | rc | `^error[` | FAILED | failing pins |
| --- | --- | --- | --- | --- | --- | --- |
| BASE | – | none | 0 | 0 | 0 | – |
| F1 | graphql | `field_entry("startCursor", scalar_type("ConnectionCursor"))` -> `String` | 101 | 0 | 1 | cursor specs pin |
| F2 | graphql | `field_entry("cursor", non_null(scalar_type("Cursor")))` -> `String` | 101 | 0 | 1 | cursor specs pin |
| F3 | schema | SDL `startCursor: ConnectionCursor` -> `String` | 101 | 0 | 1 | cursor SDL pin |
| F4 | schema | SDL `cursor: Cursor!` -> `String!` | 101 | 0 | 1 | cursor SDL pin |
| F5 | schema | table `("TEXT", "StringFilter")` -> `("TEXT", "JSON")` | 101 | 0 | 4 | table pin, members pin, SDL pin, specs pin |
| F6 | schema | `Some("int") => "IntFilter"` -> `FloatFilter` | 101 | 0 | 2 | members pin, SDL pin |
| F7 | schema | SELECT name rule `"{}Filter"` -> `"{}"` | 101 | 0 | 2 | members pin, SDL pin |
| F8 | schema | `Some(filter_type) => push(filter_type)` -> `push("JSON")` | 101 | 0 | 3 | members pin, SDL pin, specs pin |
| GREEN | – | restored | 0 | 0 | 0 | – |
| F9 | schema | self-ref initializer `format!("[{type_name}FilterInput]")` -> `...FilterInput!]` | 101 | 0 | 3 | members pin, SDL pin, specs pin |
| F10 | schema | same break on the `or` member | 101 | 0 | 2 | members pin, SDL pin |
| GREEN (ci315) | – | restored | 0 | 0 | 0 | – |

F9/F10 land on the second driver because the `and`/`or` initializer edit is the commit `26a7124a`; F10 failing two pins
while F9 fails three is the `and`-specific literal in the specs pin, not a coverage hole - each leg has at least one
FAILED name and 0 compile errors, and the two legs fail on different member names (`TaskFilterInput.and` vs `.or`,
see the `*_PANIC` lines).

## Restore integrity

`/usr/bin/python3 /tmp/ci314-flip.py restore` and `/tmp/ci315-flip.py restore` compare the restored bytes with the
snapshot taken before the first flip: **16/16** `RESTORE_EXACT … True` in ci314 (2 files x 8 legs) and **4/4** in ci315.
`git diff HEAD -- <graphql.rs> <schema.rs>` is empty after both drivers.

Marker caveat: the drivers print `RESTORES=$(grep -c 'RESTORE_EXACT True' …)` and that literal never matches, because the
lines read `RESTORE_EXACT gql True` / `RESTORE_EXACT sch True`. The `RESTORES=0` lines in both logs are the regex, not a
failed restore; the real counts are the `grep -c 'RESTORE_EXACT .* True'` values above.

## Disk

ci314 start 49,589,364 KiB free, ci314 end 48,380,344 KiB, ci315 end 35,029,908 KiB. No leg reported ENOSPC
(`*_ENOSPC=0` on every leg of both drivers).
