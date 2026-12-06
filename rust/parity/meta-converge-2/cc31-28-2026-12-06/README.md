# CC-31 (union order + duplicate registry entry) and CC-28 (GraphQL spec meta OBJECTs)

`ref-probe.json` / `port-probe.json` are one process walking both planes with lane-minted tokens; each is
`{plane, measuredAt, meta, unions, aggregate}`:

- `meta` - the six GraphQL spec-meta OBJECTs (`__Schema`, `__Type`, `__Field`, `__InputValue`,
  `__EnumValue`, `__Directive`): `count`, `kind`, ordered `names`, `errors`. CC-28's claim was that the port
  answers `{"data":{"__type":null}}` for every one of them.
- `unions` - per declared union: `ref`/`port` member lists plus `equal_members_order_and_count` (list equality,
  so count AND order) and the name-set symmetric difference.
- `aggregate` - `__schema{types}` on both planes: `ref_len`/`ref_uniq`, `port_len`/`port_uniq`,
  `dup_free_ref`/`dup_free_port`, which is the CC-31 duplicate-entry claim.

## What is in these two files, and what is not

Both files are stamped **`2026-12-06T13:33:01Z`**, i.e. the walk taken AFTER the `UNION_REGISTRY` reorder.
That is the reading the closure rests on:

| union | ref | port | equal, same order |
| --- | --- | --- | --- |
| `CommandMenuItemPayload` | 2 | 2 | yes |
| `PageLayoutWidgetPosition` | 3 | 3 | yes |
| `WidgetConfiguration` | 29 | 29 | yes |
| spec-meta OBJECTs | 7 / 4 / 6 / 6 / 6 / 11 | 7 / 4 / 6 / 6 / 6 / 11 | yes, order-equal |
| `__schema{types}` | 730 len / 730 uniq | 618 len / 618 uniq | both duplicate-free |

**The pre-reorder walk (stamped `13:22:14Z`) is not in this directory.** The script writes fixed filenames, so
the second run overwrote the first. The "before" figures survive only as numbers in `../CENSUS.md` §(aa)/§(bb)
(port was 620 names / 618 unique with the three unions registered twice; member lists alphabetical, which the
set comparison could not see). Anyone re-running this walk should copy the output aside first, or the baseline
of its own A/B disappears the same way.

## How to re-run

```sh
python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json /tmp/ref-token-mc.json
# boot the lane server on a free port against nudge_ui_parity (never the gate's database, never :3040)
REF_METADATA_URL=http://127.0.0.1:3001/metadata \
PORT_METADATA_URL=http://127.0.0.1:3077/metadata \
WALK_SUFFIX=rerun-$(date +%s) \
  python3 rust/parity/meta-converge-2/cc31-28-2026-12-06/walk-both-planes.py
```

Endpoints come from `REF_METADATA_URL` / `PORT_METADATA_URL` (defaults: reference :3001, lane :3077). The
current script writes `ref-probe-<stamp>.json` / `port-probe-<stamp>.json` - `WALK_SUFFIX=<name>` pins it -
because the version this unit was measured with wrote the fixed names above, and its post-reorder walk
overwrote the pre-reorder baseline. It also refuses to write anything when a plane comes back empty or with
an authentication error (`ABORT_DEAD_OR_EMPTY_HALF=...`, exit 3): a dead token yields a well-formed frame
whose every count is zero, which would overwrite an intact half and then read as parity. Tokens are read from
the paths the mint tool writes and are never embedded in the script or the output.
