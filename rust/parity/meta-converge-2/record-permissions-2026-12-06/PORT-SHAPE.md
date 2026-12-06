# `recordPermissions` on the metadata plane — the shape the port now answers

Measured against the read-only reference on 2026-12-06 (`ref-frames.json` here, captured by
`mc-rp-probe.py`, `mc-rp-probe2.py`, `mc-rp-probe3.py`). Every reference leg used a lane-minted token
that was probed with a countable query first (`objects` returned 10 rows), so no frame below comes from
a dead capture.

## Success frame

`POST /metadata`, `query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets:
$targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }`

```json
{"data":{"recordPermissions":[
  {"objectMetadataId":"<uuid>","recordId":"<uuid>",
   "permissions":{"canRead":false,"canUpdate":false,"canDelete":false,"canSoftDelete":false}}
]}}
```

- one entry per **distinct** target: a repeated `(objectMetadataId, recordId)` pair is answered once;
- entries are grouped by `objectMetadataId` in the order each object first appears, and records keep
  their own first-appearance order inside the group. The reference does not echo document order — the
  interleaved leg `446e/252f, 252f/446e, 446e/8c23, 252f/8c23` came back
  `446e/252f, 446e/8c23, 252f/446e, 252f/8c23`;
- an empty `targets` list answers `[]`;
- the four flags are the record's real permissions: they are **all `true` for a real object/record pair
  read by an admin token** (leg `real-pair`, ids from the reference's own `companies` list), and all
  `false` for a target that resolves to nothing. The earlier brief's "one all-false entry per target,
  including a real seeded pair" holds only for unresolvable targets — the consumer must not treat
  all-false as the fixed answer.

## Refusal frames (http status is part of the contract)

| case | http | body |
| --- | --- | --- |
| `targets` variable holds a bad UUID string | 400 | `{"errors":[{"message":"Invalid UUID: '<raw>'","extensions":{"value":"<raw>","code":"GRAPHQL_VALIDATION_FAILED","http":{"status":400},"userFriendlyMessage":"An error occurred."}}]}` — no `data` key, one error per bad field (`objectMetadataId` before `recordId`), no locations |
| `targets` variable holds a non-string | 400 | same frame with `"message":"UUID must be a string"` and **no** `value` extension |
| an inline literal holds a bad UUID | 200 | `{"errors":[{"message":"Invalid UUID: '<raw>'","extensions":{"code":"INTERNAL_SERVER_ERROR","userFriendlyMessage":"An error occurred."}}],"data":null}` — the scalar raises inside execution, so only the first bad value is reported and there is no `value` and no location |
| more than 100 targets | 200 | `{"errors":[{"message":"Too many permission targets","extensions":{"code":"BAD_USER_INPUT","userFriendlyMessage":"An error occurred."}}],"data":null}` |
| 100 targets | 200 | 100 entries (the cap is `> 100`, not `>= 100`) |
| a bad UUID **and** 101 targets together | 400 | the UUID frame — the variable coercion runs before the cap |
| no bearer token | 200 | `{"errors":[{"message":"Missing authentication token","extensions":{"subCode":"UNAUTHENTICATED","userFriendlyMessage":"You must be authenticated to perform this action.","code":"UNAUTHENTICATED"}}],"data":null}` |

## What the scalar accepts

Only the hyphenated 36-character form with a version nibble of 1–8 and a variant nibble of 8/9/a/b; the
all-zero nil UUID is the one accepted version-0 value. Upper-case hex is accepted. Refused although
they parse as UUIDs: the dashless (simple) form, `urn:uuid:…`, `{…}`, a variant nibble of 0 or f, a
version nibble of 0 outside the nil UUID, and a version nibble of f.

## Port anchors

| behaviour | code | proof |
| --- | --- | --- |
| the root reaches the resolver instead of the stub | `metadata/api/handlers.rs:292` (arm), `:2589` (`record_permissions_root`) | `the_metadata_record_permissions_root_resolves_each_target_the_reference_groups` |
| grouped order, dedupe, empty list, cap, inline refusal, anonymous | `query/entry/graphql.rs:3999` (`record_permissions`), `metadata/api/handlers.rs:2611` | same pin (db-backed, needs `NUDGE_TEST_DATABASE_URL`) |
| variable coercion → 400 | `metadata/api/selection.rs` `uuid_variable_refusal`, registry kind `"UUID"` on `RecordTargetInput` | `a_record_permissions_uuid_target_refuses_before_the_operation_runs` (non-db, always runs) |
| every refusal of this root carries `data:null` | `metadata/api/service.rs` `record_permission_null_data_root` | the inline and anonymous legs of the db pin |

## Measurement boundaries (not claimed, not implemented)

- The strict `UUID` form rule is applied only to the fields of `RecordTargetInput`, because that is the
  input whose legs were captured two-sided. Other roots that carry `UUID!` arguments (`checkUserExists`,
  `getPageLayoutWidget`, …) were never probed for a junk UUID, and the reference's rule is a scalar rule
  that most likely covers them. Extending the registry marker row-by-row as each is measured is the
  cheap way to widen it.
- The port's variable-coercion frames in general lack the `http`/`userFriendlyMessage` extensions that
  the reference attaches (visible in `missing-both`, `null-item`, `unknown-field`, `non-string`), because
  that is a plane-wide shape carried by `push(from_var = true)` and every existing pin quotes it. These
  four legs are written with the reference extensions directly rather than through `push`, so no other
  leg's denominator moved. Widening it is a separate row.
- The inline non-string case is unobservable: an unquoted value in that position is a parse error before
  any scalar runs.
