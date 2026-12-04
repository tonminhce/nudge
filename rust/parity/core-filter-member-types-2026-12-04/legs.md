# Filter-member typing + core cursor legs (measured on `26a7124a`)

Read-only live legs. Nothing here is an outcome claim about the ledger: the numbers are what the
capture scripts printed.

## `capture-filter-members-two-sided.py`

```
sh: python3 capture-filter-members-two-sided.py /tmp/ci314-ref-token.json <port-token> http://localhost:3091 filter-members-two-sided.json
```

Run against a port instance built from this tip (`BUILD_RC=0`, binary mtime 17:39, and the
behavioural freshness test - the default view answers `and:[TaskFilterInput]`, which only exists
after the writer change). Reference token minted with `rust/tools/mint-reference-token.py`
(token_len 668, 1 workspace).

| leg | printed |
| --- | --- |
| filter members, 6 shared objects | `AGREE 0/6 (typing-agree-order-differ 6, differ 0, absent none)` |
| cursor pair | `CURSOR pageinfo=ok edges=6/6` |

`typing-agree-order-differ 6` means: for all six objects the `name:rendered-type` multisets are
equal and only the sequence differs - which is the point of this capture, since the sequences were
never equal before the typing landed. Per object, member-set equality is total:

| object | members (ref/port) | self-references at (ref / port) |
| --- | --- | --- |
| `CompanyFilterInput` | 18 / 18 | 15,16,17 / 0,2,1 |
| `NoteFilterInput` | 13 / 13 | 10,11,12 / 0,2,1 |
| `OpportunityFilterInput` | 21 / 21 | 18,19,20 / 0,2,1 |
| `PersonFilterInput` | 20 / 20 | 17,18,19 / 0,2,1 |
| `TaskFilterInput` | 17 / 17 | 14,15,16 / 0,2,1 |
| `WorkspaceMemberFilterInput` | 25 / 25 | 22,23,24 / 0,2,1 |

Before the typing landed the same leg read `AGREE 0/6 (differ 6)`: every object's member types
diverged (16/18, 11/13, 19/21, 18/20, 15/17, 23/25 typed-equal - the two gaps per object being
`and`/`or`, typed `[XFilterInput!]` against the reference's `[XFilterInput]`, on top of the JSON
members). The artifact keeps both lists per member, so the diff is re-computable.

## The mapping the table encodes

Derived from `reference-member-types.json` (38 reference objects, 655 field rows from the reference
metadata plane joined to each `<Object>FilterInput` on the core plane), not from upstream source:

| field metadata type | reference filter type | measured rows |
| --- | --- | --- |
| `TEXT` | `StringFilter` | 60 |
| `DATE_TIME` | `DateTimeFilter` | 31 |
| `UUID` | `UUIDFilter` | 24 |
| `NUMBER` | `FloatFilter`, or `IntFilter` when `settings.dataType` is `int` | 17 + 1 |
| `BOOLEAN` | `BooleanFilter` | 9 |
| `RAW_JSON` | `RawJsonFilter` | 10 |
| `NUMERIC` | `BigFloatFilter` | 8 |
| `FILES` | `RawJsonFilter` | 4 |
| `LINKS` | `LinksFilterInput` | 3 |
| `CURRENCY` | `CurrencyFilterInput` | 2 |
| `ACTOR` | `ActorFilterInput` | 2 |
| `EMAILS` | `EmailsFilterInput` | 2 |
| `RICH_TEXT` | `RichTextFilterInput` | 2 |
| `ADDRESS` | `AddressFilterInput` | 1 |
| `FULL_NAME` | `FullNameFilterInput` | 1 |
| `PHONES` | `PhonesFilterInput` | 1 |
| `POSITION` | `FloatFilter` | 1 |
| `ARRAY` | `ArrayFilter` | 1 |
| `TS_VECTOR` | `TSVectorFilter` | 1 |
| `SELECT` | `<Object><Field>EnumFilter` | 0 mismatches over every SELECT member |
| `RELATION`, `MORPH_RELATION` | `<Target>FilterInput` (+ join column as `UUIDFilter`) | 5 + 6 |

The `NUMBER` split is not an exception list: every `NUMBER` field whose metadata carries
`settings.dataType = "int"` is `IntFilter` and every other one is `FloatFilter` (18/18 consistent,
printed per field in the transcript of that leg). The port already reads the same setting for the
object field type at `query/entry/graphql.rs:5423`-`:5430`, so the rule is expressible from data the
port has.

`Date`, `MultiSelect` and `Rating` are absent from the table by measurement, not by choice: the
reference answers `__type: null` for `DateFilter`, `MultiSelectFilter` and `RatingFilter`, and its
metadata plane carries no field of type `DATE`, `MULTI_SELECT` or `RATING` (the 655-row census has
22 types, these three are not among them). The seeded port workspace is the same - `DATE`,
`MULTI_SELECT`, `RATING` count 0 in the port's own `fields` census. Those three members keep the
`JSON` fallback and `filter_input_members_take_the_measured_reference_filter_type_per_field` pins
the count at exactly 3.

## `probe-operator-contract.py`

Eight filter shapes, read-only, both sides, before and after the typing change:

| shape | reference | port before | port after |
| --- | --- | --- | --- |
| `is: "nope"` | `BAD_USER_INPUT` `Invalid filter value for "is" operator. Expected "NULL" or "NOT_NULL"` | same code, same message | same |
| `is: null` | same as above | same | same |
| `{matches: …}` | `Operator "matches" is not valid for field "jobTitle" of type TEXT - Allowed operators: …` | identical text | identical |
| `avatarFile: {eq: …}` | `Operator "eq" is not valid for field "avatarFile" of type FILES - Allowed operators: is, like, ilike` | identical text | identical |
| `in: "a"` | `Filter operator "in" requires an array value for field jobTitle` | `Invalid filter value for field jobTitle. Expected non-empty array` (`model.rs:241`) | unchanged |
| `like: 5` | `Filter operator "like" requires a string value for field "jobTitle", got number` | **accepted** | **accepted** |
| `{}` | accepted | accepted | accepted |
| `is: "NULL"` | accepted | accepted | accepted |

`REJECTS port=5/8 reference=6/8`, `AGREE 7/8` in both runs - the typing change moved nothing here,
so the operator contract is enforced by the runtime validator rather than by the declared input
types on either side.

## `probe-include-deprecated.py` - the default introspection view

```
sh: python3 probe-include-deprecated.py /tmp/ci314-ref-token.json /tmp/ci314-port-token.json http://127.0.0.1:3091 --json
```

Artifact `include-deprecated-two-sided.json` (no credential-shaped string in it, checked with a 40+ char
regex before committing). The spec default of `includeDeprecated` is `false`, so a conforming responder
hides deprecated members unless the caller asks for them:

| side | view | type | default | explicit | hidden in default |
| --- | --- | --- | --- | --- | --- |
| reference core | `:3001/graphql` (664 types) | `RichText` | 2 | 3 | `blocknote` |
| reference core | `:3001/graphql` | `RichTextFilterInput` | 2 | 3 | `blocknote` |
| reference metadata | `:3001/metadata` (730 types) | `RichTextBody` | 2 | 3 | `blocknote` |
| reference metadata | `:3001/metadata` | `IndexFilter` | 3 | 4 | `isCustom` |
| port core | `:3091/graphql` (680 types) | `RichText` | 3 | 3 | none |
| port core | `:3091/graphql` | `RichTextFilterInput` | 3 | 3 | none |

The port's `:3091/metadata` answers no `__schema` (`ERR 'data'`), and neither reference view declares
`DateFilter` / `MultiSelectFilter` / `RatingFilter`. Probe trap worth recording: selecting `deprecated`
instead of `isDeprecated` fails validation and every leg then reads `__type: null` on *both* sides - that
false negative is what initially looked like "these types are undeclared".

## Connection `edges` shape

Same token pair, `__type(<Object>Connection).edges` rendered through the `ofType` chain:

```
PersonConnection             ref=[PersonEdge!]!          port=[PersonEdge!]           DIFFER
CompanyConnection            ref=[CompanyEdge!]!         port=[CompanyEdge!]          DIFFER
TaskConnection               ref=[TaskEdge!]!            port=[TaskEdge!]             DIFFER
NoteConnection               ref=[NoteEdge!]!            port=[NoteEdge!]             DIFFER
WorkspaceMemberConnection    ref=[WorkspaceMemberEdge!]! port=[WorkspaceMemberEdge!]  DIFFER
OpportunityConnection        ref=[OpportunityEdge!]!     port=[OpportunityEdge!]      DIFFER
EDGES_AGGREE=0/6
```

`pageInfo` is `PageInfo!` on both sides for all six. The writer is `graphql.rs:5491`; recorded as an open
row (`(a4)` in `rust/UI_PARITY.md`) rather than fixed mid-gate.
