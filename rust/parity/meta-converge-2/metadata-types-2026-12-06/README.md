# The eleven object types the reference declares and the port did not

Capture: `ref-type-shapes.json`, byte copy of `rust/parity/metadata-missing-types/ref-type-shapes.json`
as it sits in the gate worktree at `f579f0e1`. That path is not on `origin/main` (`7994ad3b`), so the
copy rides here; the reference is `http://127.0.0.1:3001/metadata`, introspected 2026-12-05.

Instrument: `diff-shapes.py` parses the tables the port actually ships out of
`rust/crates/server/src/metadata/api/selection.rs` — `TYPE_REGISTRY` (`:35`), `UNION_REGISTRY` (`:2731`),
`OBJECT_FIELD_TYPES` (`:2936`), `SCALAR_FIELD_TYPES` (`:3317`), `ROOT_FIELDS` (`:4258`),
`ROOT_TYPE_TEXTS` (`:4831`), `ENUM_VALUES` (`:8161`) — and diffs each of the eleven against the capture.
It reads the same literals the validator uses, so it cannot drift from the contract it scores.

Run `python3 diff-shapes.py` (no build, no database). Result on the tip:

    PARSED registry_types=260 enum_types=110 object_type_owners=47 scalar_type_owners=88
    SCOPED=11 SHAPE_DIVERGENT=0 REACHABLE=3 CARRIERLESS=8
    ROOT_REACHABLE=1/11 Webhook

`SHAPE_DIVERGENT=0` means every reference field is present, nothing extra was added, each field's
stored wrapper chain equals the reference's, each relation target is tabled, and every non-scalar type a
reference field names is tabled somewhere. `ROOT_REACHABLE=1/11` is a separate property and the open
half of this work: only `Webhook` is served, because `createWebhook`/`updateWebhook`/`deleteWebhook`
carry it in `ROOT_TYPE_TEXTS`. The other ten are declared with the right shape and no root or reachable
field returns them, so a client walking the schema from a root cannot arrive at them. Two of the ten
parents exist but are themselves unreachable, which is why reachability is computed transitively from
the root set rather than by counting declared relations.

## Open items

- The carrier rows for `EnqueuedJob`, `EventLogPageInfo`, `MetadataEvent`, `ObjectRecordEventWithQueryIds`,
  `PermissionFlag`, `MarketplaceAppRoleFieldPermission`, `MarketplaceAppRoleObjectPermission`,
  `UpsertRowLevelPermissionRulesResult` are absent from `ROOT_TYPE_TEXTS`/`ROOT_FIELDS`. Which root the
  reference reaches each of them through is not measured here; the earlier reference sweep for those
  roots is recorded in `../subcode-rule-2026-12-05/README.md` and needs re-reading with a live token.
- `ref-type-shapes.json` was captured with a token whose liveness was not stamped in the file. Every
  reference frame in it must be re-measured before it is treated as current contract: a frame captured
  after expiry is an `UNAUTHENTICATED` envelope, not an absence of type.

## Proving the instrument is not decorative

`python3 sabotage.py` (set `MC_SELECTION_REAL` to the source path; it mutates copies under `/tmp` and
never touches the tree). Seven legs, each breaking one property:

    S1-field-dropped  S2-nonnull-lost  S3-type-untabled  S4-relation-target-untabled
    S5-enum-deleted   S6-root-carrier-deleted  S7-all-webhook-roots-deleted

S6 and S7 move `ROOT_REACHABLE` while `SHAPE_DIVERGENT` stays 0, which is the measurement that keeps the
two claims apart. Full output in `shape-diff-sabotage.txt`, control run in `shape-diff-control.txt`.

An earlier hand-written version of this file reported `NOT DECLARED` for all eleven because its regex
required the compact one-line tuple form and ignored rustfmt's trailing comma — the failure mode this
instrument exists to avoid, where a read error looks exactly like a clean result.

Added with the carrier fold (sections (j)-(k) of `../../CENSUS.md`):

- `mc-ref-carriers.py`, `shape-diff-ref-carriers.txt`, `ref-carriers.json` — read-only reference
  introspection: which root or parent field carries each of the eleven types, and whether the reference
  reaches it at all (730 types, 419 root-reachable, all eleven yes).
- `mc-ref-parent-shapes.py`, `ref-parent-shapes.txt` — the reference shapes of the four carrier parents.
- `mc-carrier-gap.py`, `carrier-gap-control.txt`, `carrier-gap-after.txt` — the port-vs-reference
  carrier slot diff: 13 missing before the fold, 3 after.
- `shape-diff-after-carriers.txt`, `shape-diff-sabotage-after.txt`, `flip-carrier.log`,
  `legs-after-carriers.log`, `module-pure.log` — post-fold measurements.
