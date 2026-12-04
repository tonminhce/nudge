#310 metadata half — `RichTextBody` and `IndexFilter` on the port's `metadata` surface (2026-12-04)

## What the ledger rows actually claimed

`rust/parity/backend/api-surface-diff-2026-12-04-e7ec2eb7-seeded.json` carries four
`kind=deprecation-unmeasurable` rows, `case=type-absent:<Type>`:

| case | plane | reference half of the row |
| --- | --- | --- |
| `type-absent:IndexFilter` | metadata | `reference /metadata deprecates IndexFilter.isCustom` |
| `type-absent:RichTextBody` | metadata | `reference /metadata deprecates RichTextBody.blocknote` |
| `type-absent:RichText` | core | `reference core /graphql deprecates RichText.blocknote` |
| `type-absent:RichTextFilterInput` | core | `reference core /graphql deprecates RichTextFilterInput.blocknote` |

The two core rows anchor at `rust/crates/server/src/query/entry/schema.rs:1170` and belong to the
core-introspection lane. This document covers the two metadata rows only.

## How the row is produced, read from the generator

`deprecation_contract_rows` (`rust/tools/api-surface-diff.py:1440`) walks every reference type, and for
each member that either side flags deprecated calls `emit(..., paired)` where
`paired = name in ref_names and name in port_names` (`api-surface-diff.py:1386`). A member that is
deprecated somewhere and not paired lands in `uncovered`
(`api-surface-diff.py:1473`-`1476`); `type-absent:<Type>` is then emitted for an uncovered type that
**no non-deprecation row of the run names** (`api-surface-diff.py:1541`-`1557`). So the row means two
things at once: the port's table lacks that member, and no other leg happens to mention the type. It is
not an instrument ceiling.

The port half of that plane is read from the source registries, not the wire: `has_column` is passed
`True` for metadata (`api-surface-diff.py:4392`-`4394`) and the map comes from `port_meta_types`, whose
`fields`/`inputFields` name sets are built from `TYPE_REGISTRY`/`INPUT_TYPES` and whose
`fieldDeprecation`/`inputFieldDeprecation` come from `FIELD_DEPRECATIONS`/`INPUT_FIELD_DEPRECATIONS`
(`api-surface-diff.py:4351`-`4354`, `:890`-`:898`). Declaring the member plus its deprecation entry is
therefore what closes the row; a `(ref_dep, ref_reason) == (port_dep, port_reason)` pair emits nothing.

## One correction to the brief

The routing note read `RichTextBody = [markdown:String, tiptap:String]` and
`IndexFilter = [and, or, id]`, and stated "no deprecated member surfaced on either type
(`isDeprecated` false on every field)". Both captures are the **default view**. On this server
`inputFields` honours `includeDeprecated` too, even though the October 2021 spec defines the argument
only on `fields` and `enumValues`, and it defaults to hiding deprecated members. Re-probing with
`includeDeprecated: true` (`reference-metadata.txt`) gives:

```
RichTextBody             kind=OBJECT
    field       blocknote    String                    DEPRECATED(Use markdown or tiptap instead. This value is cleared whenever the field is written in another format.)
    field       markdown     String
    field       tiptap       String
IndexFilter              kind=INPUT_OBJECT
    inputField  and          [IndexFilter!]
    inputField  or           [IndexFilter!]
    inputField  id           UUIDFilterComparison
    inputField  isCustom     BooleanFieldComparison    DEPRECATED(Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead.)
```

Two consequences that change the work:

- `IndexFilter.isCustom` is typed **`BooleanFieldComparison`**, not `Boolean`. The object-side
  `Index.isCustom` is `Boolean`; the filter-input member is a comparison input, which is what the row
  names and what the port had to declare to pair it.
- A default-view-only declaration leaves `blocknote`/`isCustom` unpaired, so the same
  `type-absent:*` marker survives the fold. Both members are declared here with the reference's reason.

`reference-metadata-default-view.txt` is the same query without the arguments, which reproduces the
brief's shape exactly; that pair is the evidence that the difference is the view, not the server.

## What the port declares now

`metadata/api/selection.rs` only; `query/entry/**` untouched.

- `TYPE_REGISTRY`: `("RichTextBody", &["blocknote", "markdown", "tiptap"], &[])` — the registry keeps
  object member names in alphabetical order, which for this type is also the reference's declaration
  order.
- `SCALAR_FIELD_TYPES`: three rows giving each member `String` (nullable), the same way
  `RecordIdentifier.imageIdentifier` is carried.
- `FIELD_DEPRECATIONS`: `("RichTextBody", "blocknote", <reason above>)`.
- `INPUT_TYPES`: `IndexFilter` gains `isCustom` as `("isCustom", "BooleanFieldComparison", false,
  "I:BooleanFieldComparison")` after `id`, i.e. the reference's order and the same `I:`-prefixed
  convention `FieldFilter.isActive` uses for `BooleanFieldComparison` (`selection.rs:9185`-`9190`).
  `and`/`or` were already `[IndexFilter!]` with `I:IndexFilter`, the self-referencing convention every
  declared `*Filter` input in the table uses.
- `INPUT_FIELD_DEPRECATIONS`: `("IndexFilter", "isCustom", <reason above>)`, the reason string the
  reference gives and the same one `FIELD_DEPRECATIONS` already carries for `Index.isCustom`.

No new abstraction: the type reaches the wire through the existing `resolve_introspected_type`
(ENUM_VALUES → SCALAR_TYPES → ROOT_TYPE_NAMES → UNION_REGISTRY → TYPE_REGISTRY → union members →
INPUT_TYPES) and the existing `type_fields_answer` / `input_fields_answer` / `member_answer`, which
already honour `includeDeprecated` (`selection.rs:12989`-`13056`, the `keep` gates at `:13023` and
`:13040`).

## Pin

`the_type_answer_publishes_the_rich_text_body_and_index_filter_contracts` drives
`introspection_type_answer` through parsed selections rather than reading a table, and asserts:

- `RichTextBody` answers `kind=OBJECT` with its name, and its default `fields` array equals exactly
  `markdown, tiptap` (both `isDeprecated:false`, `deprecationReason:null`);
- the `includeDeprecated: true` array equals exactly `blocknote(deprecated, reference reason),
  markdown, tiptap` — one whole-array equality, so a wrong order, a wrong flag, or a paraphrased
  reason all fail;
- each of the three members resolves to `String` through `scalar_field_type`;
- `IndexFilter` answers `kind=INPUT_OBJECT` and its default `inputFields` equals `and, or, id`;
- the `includeDeprecated: true` array equals `and, or, id, isCustom(deprecated, reference reason)`;
- the ordered `name:type_ref` projection of `input_fields("IndexFilter")` equals
  `and:[IndexFilter!]`, `or:[IndexFilter!]`, `id:UUIDFilterComparison`,
  `isCustom:BooleanFieldComparison`;
- `__type(name:"RichText")` answers `Value::Null` on this plane, so the fix cannot be satisfied by
  creating one shared name for both planes.

The pre-existing `every_deprecation_entry_names_a_member_the_port_declares`
(`selection.rs:16852`) additionally fails if either new deprecation entry names a member no registry
declares, so the pair cannot be written one-sidedly.

## One existing literal moved: `paired` 48 → 50

`the_deprecation_registries_carry_the_reference_capture_verbatim`
(`selection.rs:16900`) counts, from the tracked reference capture, how many reference-deprecated
members the port also declares. That count went up by two because the capture already listed both
members and only the port was missing them:

- `reference-live-2026-12-03.json:125`-`127` — `RichTextBody.blocknote` with the reason now in
  `FIELD_DEPRECATIONS`;
- `reference-live-2026-12-03.json:227`-`230` — `IndexFilter.isCustom` with the reason now in
  `INPUT_FIELD_DEPRECATIONS`.

The test went red on `assert_eq!(paired, 48)` with `left: 50` while its `mismatched` assertion stayed
green, which is the instrument confirming both reason strings match the capture verbatim. The count
was raised to the measured 50; the sibling assertion that the four registries carry no member the
reference does not deprecate (`selection.rs:16981`-`16988`) still binds and now compares against 50,
so the change is a wider verified surface, not a loosened one. The capture file itself was not
 touched by this task.

## Non-claims

- The port's `/metadata` `__type` answer does not resolve `__Field.type` / `__InputValue.type`:
  `member_answer` handles `name`, `isDeprecated`, `deprecationReason`, `args` and answers `Null` for
  anything else (`selection.rs:13058`-`13088`, the catch-all at `:13081`), and `META_TYPES` declares `("type","__Type")` +
  `("ofType","__Type")` as legal selections that nothing answers. So the wrapped refs are pinned at the
  table the differ reads, not on the wire. Recorded as an open row; the reference answers them
  (see `reference-metadata.txt`).
- `RichTextBody` is declared but no port root field or field returns it, so the type is reachable via
  `__type(name:)` only, not through `__schema.types` reachability. No `field-deprecated` name-set leg
  exists for that plane, so this does not affect the rows.
- The two core-plane rows are untouched: `RichText`/`RichTextFilterInput` were probed on the reference
  `/graphql` only to record the ownership boundary (`reference-core-control.txt`).
- No claim about the ledger totals is made here; they come from
  `sh rust/tools/measure-batch-ledger.sh` and are written into the marker file below.
