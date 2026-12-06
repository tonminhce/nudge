# FO tier flip suite - 2026-12-06 (meta-converge)

Every leg ran `cargo test -j 1 -p nudge-server --lib -- --exact --test-threads=1 <full module path>`
against `CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge` with no `NUDGE_TEST_DATABASE_URL`
(non-db legs only; the canonical harness was not live - `harness=0` stamped at suite start, and
`pgrep -x cargo` was 0 before the first build). One product value is changed per flip; the driver
restores `selection.rs` with `git checkout --` and re-measures the tree as clean between flips.

Drivers: `/tmp/mc-fo-flips4.sh` (legs 1-4), `/tmp/mc-fo-flips5.sh` (the MCP flip, re-run after the
first attempt failed to apply). Flip applier: `/tmp/mc-fo-flip.py`, which asserts the string count and
line count are unchanged so a flip can never delete a name.

| # | flip | what it changes | `…declares_mcp_server_tool…` | `…publishes_object_field_deprecation…` | `…field_lists_in_the_reference_declaration_order` |
| - | ---- | --------------- | ---- | ---- | ---- |
| 0 | base (no flip) | - | `rc=0` `1 passed` | `rc=0` `1 passed` | `rc=0` `1 passed` |
| 1 | `view_pair_swap` | swaps `openRecordIn`/`isCustom` inside the `View` entry of `TYPE_REGISTRY` | `rc=0` `1 passed` (unaffected, as it must be) | **`rc=101`** `1 failed` | **`rc=101`** `1 failed` |
| 2 | `mcpserver_alphabetical` | `McpServerTool` fields back to alphabetical | **`rc=101`** `1 failed` | not run | **`rc=101`** `1 failed` |
| 3 | `cursorpaging_pair_swap` | swaps the `before`/`after` argument lines of `CursorPaging` in `INPUT_TYPES` | - | - | **`rc=101`** `1 failed` |
| 4 | `objectedge_alphabetical` | `ObjectEdge` (written on ONE line) back to alphabetical | - | - | **`rc=101`** `1 failed` |

Each red leg reports `0 passed; 1 failed; … 2768 filtered out`, so exactly one test ran and the failure
is the flip, not a compile error (a compile error prints no `test result:` line at all).

## Two of these flips first reported a no-bite, and both were real gaps

Recording them because a suite that only shows the greens proves nothing:

- **flip 2, `rc=0` on the order pin (suite 3, `FLIPS_PENDING` run).** Not a soft pin - the name was
  simply outside its scope: `McpServerTool` is absent from `ref-field-order.json`, because the port
  registered it after that capture window closed. The pin's guard compares name *multisets*, so an
  unknown name is skipped rather than failed, which is the right behaviour for a capture-driven leg and
  the wrong behaviour for a type whose order is separately measured. Fixed by a second authority in the
  pin: `ref-type-shapes.json` is merged into the universe, and `McpServerTool` gets an explicit
  `SUPPLEMENTAL_ORDER` row citing CC-2. Re-run: `rc=101` (above).
- **flip 3, `APPLY_FAIL` (suite 3).** The driver's pattern assumed a compact one-line `CursorPaging`
  array; the entry is rustfmt-wrapped at `selection.rs:9529-9538`, so zero lines matched and the flip
  never applied. `APPLY_FAIL` is a broken driver, not a green - the suite records it as such. Fixed by
  making the flip block-aware (find the name line, then swap the first two item lines inside that
  entry's own array).
- **flip 2 also first `APPLY_FAIL`ed (suite 4, `AssertionError: 2`).** The four-name array literal
  `&["name", "description", "inputSchema", "annotations"]` appears twice after the pin grew its
  `SUPPLEMENTAL_ORDER` row - once in `TYPE_REGISTRY`, once in the test. The flip now anchors on the
  `"McpServerTool",` name line so it can only hit the table.

## Coverage the suite establishes

- `TYPE_REGISTRY` object lists: witnessed twice (flips 1 and 4 - one wrapped, one one-line), so both
  authored shapes are inside the leg.
- `INPUT_TYPES` argument lists: witnessed by flip 3.
- The legacy view-deprecation pin still witnesses `View` (flip 1, `rc=101`) after its expected pair
  order was retargeted to the reference's declaration order.
- The MCP pin (CC-2's wire frame) witnesses `McpServerTool` (flip 2, `rc=101`).
- Non-interference: flip 1 leaves the MCP pin green, which is what an ordered comparison should do -
  changing one list must not make an unrelated list pass or fail.

## Suite 5 - the six-input leg (drivers `/tmp/mc-fo-flips6.sh`, `/tmp/mc-fo-flip2.py`)

Run after the reorder was committed (`366d3b73`), so `git checkout --` restores the witnessed tree instead
of destroying uncommitted work. Base legs: both pins green in one invocation
(`rc=0`, `2 passed; 0 failed`), `cargo fmt --all --check` `rc=0`, `metadata::api::` `428 passed; 0 failed`.

| flip | what it changes | order pin | `…publishes_input_field_deprecation` |
| ---- | --------------- | --------- | ------------------------------------ |
| `runagent_pair_swap` | swaps the two adjacent NON-deprecated arguments `additionalInstructions` / `responseFormat` of `RunAgentInput` (`selection.rs:10838,10839`) | **`rc=101`** `1 failed`, panic at `:17271` = the projection leg | `rc=0` (relative `prompt`/`messages` order unchanged) |
| `runagent_deprecated_slot_swap` | swaps the deprecated `prompt` against its live neighbour `runAsWorkspaceMemberId` (`:10824,10825`), which leaves the filtered projection **byte-identical** | **`rc=101`** `1 failed`, panic at `:17328` = the full-order leg, message `full argument order, deprecated included` | `rc=0` |

The second row is the one that matters. A flip the OLD pin could not see - the projection is unchanged by
it - now fails a leg by name, so the new capture-backed leg carries its own obligation instead of
restating the projection's. The first row shows the two legs are not redundant in the other direction
either: an ordinary pair swap is caught by the projection leg, which needs no extra artifact.

Both flips restore to clean (`RESTORED clean=0`), each red leg reports `0 passed; 1 failed; … 2768 filtered
out`, so one test ran and the failure is the flip rather than a compile error.

## Suite 6 - the root order (`/tmp/mc-root-flips.sh`, `/tmp/mc-root-flip.py`)

The change lives in `operation_kind.rs`, and it was uncommitted at flip time, so the driver snapshots the
file to `/tmp/mc-root-opkind-snapshot.rs` and restores the SNAPSHOT - `git checkout --` would have thrown
the unit away. Base: `metadata::` as a whole `516 passed; 0 failed`, which is the wider sweep this flip
needed because the root lists surface through introspection frames elsewhere in the module.

| flip | what it changes | order pin |
| ---- | --------------- | --------- |
| `root_query_pair_swap` | swaps `getPageLayoutWidget` / `getPageLayoutTabs` inside the `Query` row of `ROOT_DECLARATION_ORDER` (`operation_kind.rs:245,246`) | **`rc=101`** `1 failed`, panic at `selection.rs:17355`, message `…must publish the reference's root declaration order` |
| (restored) | snapshot copied back, `cmp` confirms identical | `rc=0` `1 passed` |

Two things the panic location establishes. The red is the ROOT leg specifically, not one of the registry
legs the earlier suites already witnessed - so the authored root table is what decides the answer now.
And the same leg carries `assert_ne!(alphabetical, served)`, which is the guard that turns the deleted
`names.sort_unstable()` into a claim rather than a coincidence: if the sort came back, the list would
still be set-equal and only this assertion would notice.


