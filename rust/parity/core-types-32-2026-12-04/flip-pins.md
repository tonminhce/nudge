# Flip proofs for the 32 core filter type declarations

All seven pins live in `rust/crates/server/src/query/entry/graphql.rs` and filter on
`query::entry::graphql::tests` names, run with
`cargo test -p nudge-server <pin> -j 2` against `CARGO_TARGET_DIR=/tmp/nudge-target-core-introspection`.
`flip-driver.sh` in this directory is the driver that produced `flip-suite.log`; `flip.py` applies one
literal edit at a time, refuses a flip whose anchor is not unique (`APPLY_REFUSED`), restores
byte-exact and prints `RESTORE_EXACT <file> True`.

Verdict is read only from the `^`-anchored markers in `flip-suite.log` (the driver echoes `$?` into
the log, so a pipeline's rc cannot masquerade as a leg result):

```
BASE_RC=0            test result: ok. 7 passed; 0 failed
GREEN_RC=0           test result: ok. 7 passed; 0 failed
RC_LEGS=9            1 base + 7 flips + 1 green
RESTORES=14          2 files x 7 flips, each byte-exact
FLIPS_DONE=1
```

| flip | file | literal break | rc | compile errors | failed | which pin caught it |
| --- | --- | --- | --- | --- | --- | --- |
| F1 | `graphql.rs:4886` | push loop → `CORE_FILTER_SHAPES.iter().take(0)` | 101 | 0 | 6 | every pin that reads the published specs: `the_core_plane_declares_every_reference_filter_type_with_the_reference_kind`, `every_declared_core_filter_type_keeps_the_reference_member_order_and_nullability`, `the_enum_filter_family_publishes_the_reference_operator_set_over_its_own_enum`, `the_composite_core_filter_inputs_declare_the_literal_reference_member_types`, `the_numeric_core_filters_keep_the_non_empty_list_operand_and_the_field_reference_operators`, `the_cursor_types_are_declared_as_scalars_without_members` |
| F2 | `graphql.rs:4401` | `ends_with("Enum")` → `ends_with("Enum!")` | 101 | 0 | 2 | `the_enum_filter_family_…` (kind of the operand), `every_declared_core_filter_type_…` |
| F3 | `schema.rs:1108` | `("in", "[BigFloat!]")` → `"[BigFloat]"` | 101 | 0 | 1 | `the_numeric_core_filters_keep_the_non_empty_list_operand_and_the_field_reference_operators` |
| F4 | `schema.rs:1037` | `("containsAny", …)` → `("containsSome", …)` | 101 | 0 | 1 | `the_enum_filter_family_publishes_the_reference_operator_set_over_its_own_enum` |
| F5 | `graphql.rs:4413` | SCALAR branch `"kind": shape.kind` → `"kind": "INPUT_OBJECT"` | 101 | 0 | 2 | `the_core_plane_declares_every_reference_filter_type_with_the_reference_kind`, `the_cursor_types_are_declared_as_scalars_without_members` |
| F6 | `schema.rs:268` | `sdl.push_str(&core_filter_sdl_block())` → `push_str("")` | 101 | 0 | 1 | `the_sdl_surface_declares_the_same_reference_filter_types_as_the_specs` |
| F7 | `graphql.rs:4405` | `return schema_type("INPUT_OBJECT", rendered)` → `scalar_type(rendered)` | 101 | 0 | 2 | `the_composite_core_filter_inputs_…`, `every_declared_core_filter_type_…` |

No flip produced a compile error (`*_COMPILE_ERRORS=0` in every leg), so each 101 is an assertion
that fired, not a broken build. The failing sets are distinct per flip, and every one of the seven
pins is bitten by at least one flip. F1 is the only leg that removes all 32 declarations, and it
leaves `the_sdl_surface_…` green — which is the point of that pin: the two surfaces are independent,
so a spec-side-only or SDL-side-only slip is still caught.

## Two-sided wire agreement

`capture-type-shapes-two-sided.py` re-fetches all 32 names by `__type` introspection from BOTH sides
in one run (reference `http://127.0.0.1:3001` with the workspace `Host:` header, port
`http://127.0.0.1:3091`), so a stale capture cannot be scored as agreement. It compares kind, the
ordered `name:KIND:rendered` member signatures, and that neither side ships a `defaultValue` or a
deprecated member.

Headline from `type-shapes-two-sided.json`: **`AGREE 32/32`**, `readsOnly: true`, kind census
`INPUT_OBJECT/INPUT_OBJECT` x30, `SCALAR/SCALAR` x2, zero names missing on either side. The port
server was started from a binary built at 16:50 from this tip (`BUILD_RC=0`, `Finished in 26.20s`),
after the flip suite had released the sources.

## Module state

Re-run on the restored tree (`VERIFY_START=09:51:49Z`, markers in `verify.log`):
`cargo fmt --all --check` → `FMT_RC=0`; `cargo clippy -j 2 -p nudge-server --all-targets --
-D warnings` → `CLIPPY_RC=0` with `CLIPPY_ERRORS=0`; `cargo test -j 2 -p nudge-server query::entry::`
→ **138 passed / 4 failed**. All four failures are env-gated database tests that panic with
`… requires an isolated workspace test database: NotPresent` before touching any assertion
(`rest.rs:2828`, `rest.rs:2721`, `rest.rs:2963`, `workspace_cache.rs:219` - none of them a file this
lane owns), and every pin added here is listed `ok` in that same run. With the narrower filter
`query::entry::schema:: query::entry::graphql::` the module is **102 passed / 0 failed**. The
canonical harness supplies the workspace database, so those four legs run there.
