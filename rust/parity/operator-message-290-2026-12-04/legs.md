# Filter operator/field error contract (core plane, measured two-sided)

Captured live: reference `http://127.0.0.1:3001` (read-only), lane server `http://127.0.0.1:3091` on
tip `4e0baf75`. Fifteen legs, every payload invalid by construction, so no row is written on either
side. Raw per-leg shapes in `operator-contract-two-sided.json`; the reference's per-type allowed lists
in `reference-operator-table.json`.

Five legs already answer identically: `two operators`, `composite scalar`, `composite bogus sub`,
`emails bogus sub`, `empty filter`. Ten legs diverge. All the port strings below are produced in
`rust/crates/server/src/query/filter/model.rs`.

## 1. The rejected-operator message has no field path, no field type, no allowed list

| leg | reference | port |
| --- | --- | --- |
| `id: {bogusOp}` | `Operator "bogusOp" is not valid for field "id" of type UUID - Allowed operators: eq, neq, gt, gte, lt, lte, in, is` | `Operator "bogusOp" is not supported` |
| `jobTitle: {bogusOp}` | `… of type TEXT - Allowed operators: eq, neq, gt, gte, lt, lte, in, is, like, ilike, startsWith, endsWith` | same port string |
| `createdAt: {bogusOp}` | `… of type DATE_TIME - Allowed operators: eq, neq, gt, gte, lt, lte, in, is, gtField, gteField, ltField, lteField` | same port string |
| `searchVector: {bogusOp}` | `… of type TS_VECTOR - Allowed operators: eq, neq, is` | same port string |
| `bodyV2.markdown: {contains}` | `… not valid for field "bodyV2.markdown" of type TEXT - Allowed operators: …` (field path is the composite sub-path) | port takes a different arm (see 2) |

The port already has the reference's prefix as a distinct variant, `OperatorNotAllowed`
(`model.rs:196-198` -> `Operator "{operator}" is not valid for field "{field}"`), missing only the
` of type {TYPE} - Allowed operators: {list}` suffix. The four legs above are raised instead by
`UnsupportedOperator` (`model.rs:187-189`), which carries no field at all.

Measured allowed lists (reference): UUID 8, TEXT 12, DATE_TIME 12 including the four `*Field`
operators, TS_VECTOR 3.

## 2. A string operand on a non-array operator is reported as an array problem

| leg | reference | port |
| --- | --- | --- |
| `jobTitle: {contains: "x"}` | the rejected-operator message of type TEXT | `Invalid filter value for field jobTitle. Expected non-empty array` |
| `bodyV2.markdown: {contains: "x"}` | the same message with path `bodyV2.markdown` | `Invalid filter value for field markdown. Expected non-empty array` |

Writer: `EmptyArrayOperator` (`model.rs:190-192`). The operand is not expected to be an array here, so
the message names a constraint the reference does not apply.

## 3. A scalar operand where an object is required

| leg | reference | port |
| --- | --- | --- |
| `id: "x"` | `Filter value for field "id" must be an object` | `Filter for field "id" must have exactly one operator` |
| `jobTitle: "x"` | `Filter value for field "jobTitle" must be an object` | `Filter for field "jobTitle" must have exactly one operator` |

The port reaches `NotOneOperator` (`model.rs:193-195`) for a value that has zero operators nested under
it; the reference distinguishes "not an object" from "not exactly one operator".

## 4. An unknown `is` operand is accepted by the port

| leg | reference | port |
| --- | --- | --- |
| `jobTitle: {is: "nope"}` | `Invalid filter value for "is" operator. Expected "NULL" or "NOT_NULL"` | answers `200` with 0 edges |

`Is::parse` (`model.rs:28-34`) returns `None` for anything but `NULL`/`NOT_NULL`, and the caller drops
that `None` instead of turning it into a filter error. This is a behaviour gap, not a wording gap.

## 5. Unknown field wording

| leg | reference | port |
| --- | --- | --- |
| `nopeNotAField: {eq: "x"}` | `Object person doesn't have any "nopeNotAField" field. Filter keys must be field names or and/or/not, with operators nested under a field: { <fieldName>: { <operator>: <value> } }.` | `Field metadata not found for field: nopeNotAField` |

Writer: `UnknownField` (`model.rs:199-201`). The reference names the object, the offending key, and the
shape a valid filter takes.

## What is not claimed here

No pin was added for these legs yet and no port string was changed to match this note. The existing
pin `filter_tree_walk_reports_the_captured_errors` (`model.rs:1209`) asserts two of the port strings
recorded above (`model.rs:1219` for the unsupported-operator text, `model.rs:1229` for
`Expected non-empty array`), so the message change and that pin land as one component or not at all.
