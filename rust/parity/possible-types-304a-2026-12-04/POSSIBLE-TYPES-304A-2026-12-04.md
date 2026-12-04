# #304a — the union member list `__Type.possibleTypes` needs, published from the registry (2026-12-04)

Lane `meta-converge`, branch `feature/meta-converge-2` at `e130a309`, ownership `metadata/api/**` only.
Coordinator split this task after re-measuring the lines on `375821ff`: `#304a` is mine, `#304b`
(replacing the `Value::Null` answer) goes to `core-introspection` once `#304a` is on main, because the
consumer cannot compile before the function exists.

## State of the seam

`possibleTypes` is declared in three places and answered in none:

| site | what it does |
| --- | --- |
| `metadata/api/selection.rs:12677` | the `__Type` row in `const META_TYPES` (`:12656`): `("possibleTypes", "[__Type!]")` — so a selection on it validates today |
| `query/entry/graphql.rs:4297` | `meta_field("possibleTypes", "[__Type!]", &[])` — the schema side advertises it |
| `query/entry/graphql.rs:5617` | `"possibleTypes" => Value::Null` — the answer |

The row at `:12677` reads `:12670` in earlier reports: the eight lines of the function below shifted
everything after `:11550` down by 7 and the pin below by 55.

## What landed here

`pub fn union_member_types` at `metadata/api/selection.rs:11555`, placed between `union_member_fields`
(`:11545`) and `widget_configuration_typename`, resolving off the `UNION_REGISTRY` the selection layer
already validates against (`:2621`):

```rust
pub fn union_member_types(type_name: &str) -> Option<Vec<&'static str>> {
    union_members(type_name).map(|members| members.iter().map(|(name, _)| *name).collect())
}
```

Two departures from the shape proposed in the routing note, both forced by the data layout:

- **It returns `Option<Vec<&'static str>>`, not `Option<&'static [&'static str]>`.** A union entry is
  `(name, &[member])` and a member is `(name, &[field])`, so member names are interleaved with each
  member's field list in memory — there is no contiguous `&'static [&'static str]` of names to borrow.
  The list is collected; the caller never has to know that.
- **`None` means "not a declared union", which is not the same as "empty".** `Some(vec![])` cannot come
  out of this function today, and the flip f4 shows the pin would notice if it ever did.

## Pin

`a_declared_union_answers_its_member_names_and_an_unknown_type_answers_nothing`
(`metadata/api/selection.rs:17648`), five legs:

| assert | line | what it holds |
| --- | --- | --- |
| `CommandMenuItemPayload` | `:17649` | the exact two-member list, in registry order |
| `PageLayoutWidgetPosition` | `:17657` | the exact three-member list |
| `WidgetConfiguration` | `:17667`-`:17674` | resolves, 29 members, first `AggregateChartConfiguration`, last `WorkflowVersionConfiguration` |
| `Person` | `:17676` | `None` — an object type is not a union |
| `BarChartConfiguration` | `:17681` | `None` — a member does not answer as a union of itself |
| registry walk | `:17688`-`:17698` | every union in `UNION_REGISTRY` resolves and answers its own members in order; the total is 34 |

Flip evidence, markers and reading notes: `FLIP-MARKERS.txt` beside this file. In short: `PRE_GREEN_RC=0`,
five legs `FLIP_RED_RC=101` with `RED_LEG_COMPILE_ERRORS=0`, every `RESTORED_DIFF_LINES=0`,
`FINAL_GREEN_RC=0`, `FMT_CHECK_RC=0`, and `cargo clippy -j 2 --workspace --all-targets -- -D warnings`
rc 0 with 0 error and 0 warning lines. `META_RC=0` prints **359** passed where the same module printed
358 before this pin, which is the independent counter that the new test is in the suite and ran.

## #304b — the handoff to `core-introspection`

The arm sits in a `for selection in selections` loop over the type's `spec` map
(`query/entry/graphql.rs:5596`-`:5600`), immediately after `"interfaces" => Value::Array(vec![])`. The
type name is reachable as `spec.get("name")`, and the one-key `{name: …}` object shape the answer needs
is already built a few lines above at `:5590`. So the consuming change is confined to that one arm:

```rust
"possibleTypes" => spec
    .get("name")
    .and_then(Value::as_str)
    .and_then(union_member_types)
    .map(|names| {
        Value::Array(
            names
                .iter()
                .map(|name| {
                    Value::Object(Map::from_iter([(
                        String::from("name"),
                        Value::String((*name).to_string()),
                    )]))
                })
                .collect(),
        )
    })
    .unwrap_or(Value::Null),
```

That is a shape, not a patch — I did not apply it, and this lane has not compiled `query/entry/graphql.rs`
against the function. `union_member_types` is `pub` in `metadata::api::selection`; the import path is
theirs to settle.

## What this lane does NOT claim

- **No wire leg.** Nothing on the port answered `possibleTypes` over `/metadata` as part of this change,
  because the answering arm is not mine to touch. The claim on my side is only: the registry list is
  now published, pinned, and reachable from the introspection path.
- **No reference-side `possibleTypes` capture.** `:3001` reads `http 000` / `curl rc 7` with no listener
  and the docker socket `rc 28`, so what Twenty answers for `__type(name:"WidgetConfiguration")`
  `.possibleTypes` (and whether it answers for the other two unions at all) is unmeasured. The reference's
  core plane is also introspection-disabled in the captures this repo already holds, so the /metadata
  side is the only plausible probe — and it needs the reference up.
- **Interfaces are out of scope.** `possibleTypes` is also how a GraphQL implementation answers for an
  interface's implementors. This port has no interface registry, so the function covers unions only and
  the `None` for everything else is the honest current answer, not a finished contract.
