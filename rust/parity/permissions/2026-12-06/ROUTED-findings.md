# Routed out of the permission block, 2026-12-06

Three things this block measured and must not absorb. Each has its two-sided evidence in this directory, so
the receiving lane does not have to re-capture it.

## 1. `cannot be non-input type` - no such rule exists in the port

Owner: validation-order block (same family as PR-14/PR-15).

The reference runs GraphQL's `VariablesAreInputTypes` as a distinct rule. Measured on both planes, with the
same document shape `query Q($x: <T>) { definitelyNotARoot { id } }`:

| name | reference `/graphql` | reference `/metadata` |
| --- | --- | --- |
| `Query` | `Variable "$x" cannot be non-input type "Query".` | same |
| `Mutation` | `Variable "$x" cannot be non-input type "Mutation".` | same |
| `__Type` | `Variable "$x" cannot be non-input type "__Type".` | same |
| `PageInfo` | `Unknown type "PageInfo".` | `Variable "$x" cannot be non-input type "PageInfo".` |
| `WorkspaceMember` | `Unknown type "WorkspaceMember".` | `Variable "$x" cannot be non-input type "WorkspaceMember".` |

`grep -rn 'non-input type' rust/crates` = 0 hits, and `VariablesAreInputTypes` = 0 hits, so the port has
neither the sentence nor the rule. The port's only unknown-type pass cannot express this: a known object type
must produce an error while a name absent from the plane's universe produces a *different* error. Filing it
as a permission row would hide that the fix is a validator rule.

Note the plane asymmetry, since it decides where the rule lives: `PageInfo` and `WorkspaceMember` are declared
by the core schema and reported unknown there, but they are declared and non-input on `/metadata`.

## 2. The metadata plane's `known_type` universe

Owner: meta-converge (`query/entry/selection.rs` is theirs; this block does not edit it).

Measured from `universe2.txt` (port booted on :3112, reference under a freshly minted token, same run):

| scalar | reference `/metadata` | port `/metadata` |
| --- | --- | --- |
| `JSONObject` | accepted | `Unknown type "JSONObject".` |
| `BigInt` | accepted | `Unknown type "BigInt".` |
| `ConnectionCursor` | accepted | `Unknown type "ConnectionCursor".` |
| `Upload` | accepted | `Unknown type "Upload".` |
| `Timestamp`, `Void` | not declared | accepted by the port |

The reference's `/metadata` scalars are `BigInt Boolean ConnectionCursor DateTime Float ID Int JSON
JSONObject String UUID Upload`; the port's are `Boolean DateTime Float ID Int JSON String Timestamp UUID
Void`. Four accepts missing, two extras present. The same file pair also shows the type-count gap that CC-19
.. CC-22 already track (ref 730 types vs port 618 on `/metadata`, ref 664 vs port 670 on `/graphql`).

## 3. `did_you_mean` uses a different distance weight than the reference

Owner: wording, ledger-wide - not this block.

The port's `did_you_mean` (`metadata/api/selection.rs:12506`) thresholds at `len*2/5 + 1`. The reference's
core-plane suggestion legs are:

```
BigFloat  -> Did you mean "Float"?
BigInt    -> Did you mean "Int"?
Person    -> Did you mean "JSON"?
Position  -> Did you mean "Mutation"?
JSONObject, Time, Decimal, PageInfo, PersonFilterInput, WorkspaceMember, WorkspaceNameAndId, WorkspaceUrls -> bare
```

`Person -> "JSON"` needs a threshold of 4 against a Levenshtein distance of 4, and `JSONObject -> (nothing)`
needs a threshold below 4 against the same distance pair, which the port's one-sided `len*2/5 + 1` cannot
produce in either direction. graphql-js's `suggestList` weight (`option.len*0.8 + word.len*0.2`) fits both.
Unverified against the reference's source - recorded as the hypothesis that explains every leg above, because
changing the threshold moves suggestions in every `Unknown type` leg in the ledger, not just this block's.

## Also, for the record: the core-plane universe the permission block now ships

`CORE_VARIABLE_TYPE_NAMES` in `query/entry/graphql.rs` is 11 measured names
(`Boolean DateTime FilterIs Float Int JSON String UUID WorkflowRunStatusEnum __DirectiveLocation __TypeKind`),
derived by posting all 13 scalars + 23 enums + sampled input objects and objects that the reference's own core
`__schema` declares. Two properties worth knowing before touching it: the accepted set is a strict subset of
the declared set (`ID`, `Cursor`, `TSVector`, `Position`, `BigFloat`, `ConnectionCursor` are all declared and
all reported unknown), and a served root on the core plane reports **nothing** for an undeclared type
(`people(filter: $f)` with `$f: DefinitelyNotAType123` returns zero errors on `/graphql`, two on `/metadata`),
which is why the classification check precedes the universe check.
