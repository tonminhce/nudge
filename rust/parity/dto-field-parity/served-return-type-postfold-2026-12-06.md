# The served `/metadata` plane now publishes the return types the edges named

Re-probe of DT-9 against the folded binary, 2026-12-06. The question DT-20 left open was whether the
42 `ROOT_TYPE_TEXTS` edges moved only the Rust table the differ parses, or the schema an actual client
sees. They moved both: **the roots whose served return type was `null` went 60 → 8, and the 52 that
were fixed are exactly the 52 roots the differ charges.**

## How it was measured

Nothing was built and no database was dropped. The BM11 gate ended at 08:43:29 (last heartbeat
`gate=0 harness=0 cargo=0 rustc=0`), the gate's own binary was copied out of `rust/target` into the
lane target dir, and it was booted against `nudge_ui_parity` on the lane's own port with
`SKIP_MIGRATIONS=true`:

| input | value |
| --- | --- |
| pre-fold binary | `sha=69f8c4e54427cc46` (built 01:04:44, `main_tip=f579f0e1`) |
| folded binary | `sha=c98c2a4634bb7907` (mtime Dec 6 08:35:11, copied from the canonical `rust/target`) |
| origin | `http://127.0.0.1:3101` (`READY=1`, listener owner matched the spawned PID, stopped by PID) |
| token | `rust/tools/dto-field-parity-token.py`, rc 0, 693 B, `tokenExp=1796523212` |
| capture | `rust/tools/dto-field-parity-capture.py --side port-live` → `dto-port-live-metadata-2026-12-06-postfold.json` (524,848 B) |
| replay | `rust/tools/dto-field-parity-rootleg.py --live-artifact <postfold>` → `root-leg-postfold-live-2026-12-06.json` |

Membership did not move: both halves report `Query 163 / Mutation 309 / Subscription 5`, and the type
census is identical (`ENUM 110, INPUT_OBJECT 225, OBJECT 264, SCALAR 10, UNION 3`). So the delta below
is the return-type edge, not a different set of served roots.

## The verdict

| | pre-fold binary | folded binary |
| --- | --- | --- |
| roots served with no `returnNamedType` | **60** | **8** |
| — Query | 11 | 0 |
| — Mutation | 49 | 8 |
| — Subscription | 0 | 0 |
| newly null | — | **0** |

Root-level witness: `Query/accessGroupPropagationProgress` served
`{"returnType": null, "returnNamedType": null}` before the fold and
`{"returnType": "AccessGroupPropagationProgress!", "returnNamedType": "AccessGroupPropagationProgress"}`
after it.

Cross-checked against the charged set in `root-return-type-leg-2026-12-06.json` (`rows[52]`):

```
CHARGED_ROWS_2026_12_06=52  FIXED=52  FIXED_INTERSECT_CHARGED=52
CHARGED_STILL_NULL=0  FIXED_NOT_CHARGED=0  POST_NULL_NOT_CHARGED=8
```

That is a closed loop: every root the differ billed its whole field list for is now a root the port
names a type for, and nothing outside that set regressed.

Replaying the pairing rule against the new served half:

```
REPLAY richRoots=409 paired=409 unpaired=0 fieldUnits=4562 nameHits=4562 chargedUnits=0
PARSER ops=477 withResolvedName=469 registryKeys=263 liveMembership=on
```

`liveMembership=on` with `unpaired=0` is the point: the **served** membership (not a source-parsed
surrogate) now admits all 409 reference-rich roots and every one pairs. The tool exits 3 only because
that invocation kept the pre-fold cells as its expectation — see
`root-leg-flip-postfold-2026-12-06.txt` for the direction the pin bites in.

## What is left, and why it is not DT-9

The 8 residue roots publish `returnType: null` where the reference publishes a scalar:
`deleteOneRole -> String`, `deleteView -> Boolean`, `deleteViewFilterGroup -> Boolean`,
`deleteViewSort -> Boolean`, `destroyView -> Boolean`, `destroyViewFilterGroup -> Boolean`,
`destroyViewSort -> Boolean`, `updateWorkspaceMemberSettings -> Boolean`. They are the same 8 the
pre-fold census already listed as `uncharged`, and the DTO columns will never see them: the leg skips
a reference type that is not `OBJECT`/`INTERFACE` (`api-surface-diff.py:5255`). So closing DT-9 does
not cover them — they are filed as **DT-21**, a served-schema divergence with no ledger weight.
