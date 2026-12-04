# The 32 core-plane `type-missing` rows — census, implementation, residual wiring

Ledger basis: the `core/types` `type-missing` group in the GENERATED block of
`rust/UI_PARITY.md` (measured run label `2026-12-04-7ac0a7c8-seeded`) carries **32 rows**, all
anchored at `rust/crates/server/src/query/entry/schema.rs:254`, each of the form
`reference declares <KIND> <Name> (N distinc… | not served`.

The leg that emits them is the core-plane type-name diff in `rust/tools/api-surface-diff.py`
(~:4455-4463): it compares the `name` sets of `ref_core["types"]` and `port_core["types"]`, both
from live introspection, with `__`-prefixed names excluded from either side. A row therefore closes
only when the **port's published core schema declares the name** — not when a filter parser happens
to accept it.

## What the 32 names are (measured from the reference)

| family | count | source |
| --- | --- | --- |
| `<X>EnumFilter` | 16 | every reference enum that is reachable as a filter operand |
| `<X>FilterInput` | 7 | `ActorFilterInput`, `AddressFilterInput`, `CurrencyFilterInput`, `EmailsFilterInput`, `FullNameFilterInput`, `LinksFilterInput`, `PhonesFilterInput` |
| `<X>Filter` | 7 | `ArrayFilter`, `BigFloatFilter`, `BooleanFilter`, `FloatFilter`, `IntFilter`, `RawJsonFilter`, `TSVectorFilter` |
| cursor `SCALAR` | 2 | `ConnectionCursor`, `Cursor` |

The 16 enum filters are one shared 10-operator shape over their own enum:
`eq, neq, in:[E], containsAny:[E], is:FilterIs, isEmptyArray:Boolean, gt, gte, lt, lte`.
The numeric filters (`IntFilter`, `FloatFilter`, `BigFloatFilter`) are a different shape:
`eq, gt, gte, in:[X!], lt, lte, neq, is, gtField, gteField, ltField, lteField` — the list operand is
non-null inside and the four `*Field` operators reference a sibling column by name.
`RawJsonFilter{is, like, ilike}`, `ArrayFilter{containsIlike, is, isEmptyArray}`,
`TSVectorFilter{search}`, `BooleanFilter{eq, is}` are each their own shape.

Reference evidence was captured read-only against `http://127.0.0.1:3001` by
`capture-reference-type-shapes.py` in this directory; the raw bodies are in
`reference-type-shapes.json` (`count: 32`). Nothing was written to the reference.

## What was implemented

One table, two surfaces, so they cannot drift:

- `CoreTypeShape` / `CORE_FILTER_SHAPES` (32 entries) and `core_filter_sdl_block()` in
  `query/entry/schema.rs` (~:1012+), with the block pushed into `sdl()` at `schema.rs:268`.
- `core_filter_spec` / `core_filter_member_type_ref` in `query/entry/graphql.rs` (~:4391+), pushed
  into `schema_type_specs()` immediately after the `FilterIs` ENUM spec at `graphql.rs:4886`.

`schema_type_specs()` is the only thing behind `__schema.types` and `__type(name:)`
(`graphql.rs:5613-5657`), so the 32 names are now published to a client that introspects.
`WorkspaceSchema::sdl()` is the contract-text surface; every `.sdl()` caller in the tree is a test,
so the SDL push is documentation-parity rather than a runtime validator change.

SCALAR specs omit `inputFields` entirely — `introspect_type` renders an empty array as `[]` rather
than `null`, which would mis-declare a scalar as an input object shape.

## Residual wiring the ledger does not score today (measured, not assumed)

Declaring the types does not make the port *use* them. Three measured gaps remain:

1. **Composite filter members are typed `JSON`.** `query/entry/schema.rs:675`
   (`_ => fields.push((field.name.clone(), String::from("JSON")))`) is the fallback for every
   non-relation field when building a `<Object>FilterInput` member list, and `schema.rs:937` is a
   second `JSON` fallback. The reference types those same members `StringFilter` / `UUIDFilter` /
   `AddressFilterInput` / `ActorFilterInput` / `RawJsonFilter` / the enum filters. So the reference's
   `PersonFilterInput.name` is `StringFilter` while the port's is `JSON`.
2. **Cursors are `String`.** `graphql.rs:4632-4633` (`PageInfo.startCursor`/`endCursor`),
   `graphql.rs:5079` (`SearchResultPageInfo.endCursor`) and `schema.rs:269`/`:495` declare
   `String`; the reference declares `PageInfo.startCursor: ConnectionCursor`,
   `endCursor: ConnectionCursor` and `<Object>Edge.cursor: Cursor!`.
3. **Neither gap produces a row.** The DTO comparison walks root field → return type pairs and their
   selection expansion (`api-surface-diff.py:4473-4476`); it does not diff the *declared type name*
   of an arbitrary input object field or an object field whose type is a scalar alias. A wrong
   member type inside a filter input is therefore invisible to the current instrument even though a
   client reading `__Type.inputFields.type.name` sees it. Any follow-up that closes (1) or (2)
   needs its own pin plus a two-sided capture — a ledger delta will not appear.

## Pins

See `flip-pins.md` in this directory for the seven pins and their flip verdicts.
