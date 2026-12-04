# differ-window — the last #251 row was the instrument, not the port

Measured on `feature/rest-dispatch-2` at tip `5ba9a8d7` (that commit is the merge of `origin/main`
`cdce8697`; `BEHIND=0` and **no `.rs` delta** against main, so both runs below probe the same Rust).
No product code changed here: the edit is inside `rust/tools/api-surface-diff.py` and one line of
`rust/tools/differ-fidelity-run.sh`.

## What was still open, and why it could not close

`be032844` put the record dispatcher's last-segment rule behind the mount (`routes/mod.rs:45` →
`rest_route` → `validate_core_path` at `rust/crates/server/src/query/entry/rest.rs:1118`, refusal at
`:1141-1144`), and the live probe shows the port answers the reference's body:

```
POST /rest/dashboards/00000000-0000-0000-0000-000000000000/duplicate
→ 400, 228 bytes, {"statusCode":400,"error":"BadRequestException","messages":["Cannot POST /rest/dashboards/…"]}
```

…yet the row stayed open. The reason is a window mismatch inside the dispatch leg:

| half | capture function | body window before this commit |
| --- | --- | --- |
| reference | `get()` at `rust/tools/api-surface-diff.py:155` | `body[:200]` |
| port | `http_probe()` at `:205` | `raw[:240]` |

`dispatch_clear_verdict` (`:5169`) refuses to clear a **truncated error head** — that is the #287 rule,
and it is correct. For a body between 200 and 240 bytes the two halves disagree about truncation
(`refPartial=True`, `portPartial=False`), so the verdict was `False` on the port side for a byte range
the port never served differently. No change to `rest.rs` or `routes/mod.rs` could have closed it: the
leg was measuring its own window.

## The change

One shared constant, `PROBE_HEAD_WINDOW = 240`, at `rust/tools/api-surface-diff.py:120`, applied at
all four slice sites (`get()` `:194`, `:198`, `:201`; `http_probe()` `:232`) and named in the two
docstrings that used to quote 200/240 (`envelope_shape` `:455`, `dispatch_clear_verdict` `:5176`).
240 is the larger of the two previous windows, so no leg loses bytes.

Three pins inside `dispatch_clear_selftest` (`:3807` onward) hold it. Each failure message names the
byte counts, the window value, both partiality flags and the axis string, so a future widening of the
window cannot silently re-open the row:

- the reference half and the port half capture the **same** number of bytes, per branch.
- for a body that fits the window, neither branch reports partiality.
- for a body past the window, the verdict `False` is the truncation rule biting, so the leg clears on
  the bytes the ledger actually probes.

Fixtures are the real measured bodies, not synthetic: `DISPATCH_SELFTEST_DASH_BODY` (`:3770`) is the
228-byte dispatcher refusal above; `DISPATCH_SELFTEST_LONG_BODY` (`:3775`) is 264 bytes so it closes
past the window.

A side finding worth recording: `differ-fidelity-run.sh` never invoked `--dispatch-clear-selftest`, so
these pins — and the earlier #287 pins at `:3577` — were invisible to the canonical measure. That flag
is now a third selftest line in the runner (`rust/tools/differ-fidelity-run.sh:63`).

## Two runs, one variable

Both from `sh rust/tools/measure-batch-ledger.sh` (build `-j 2`, `GUARD=depinfo sources=315
newer_than_bin=0`, `BIN_FRESH=1`, seed :3027 → measure :3021). The control run is the **same commit**
with only the window reverted, so the delta is attributable to the instrument.

| run | `RUN_LABEL` | markers | rows | groups | gaps | apiDiv | route-missing | error-envelope | error-contentType | covered | dispatchGapMissing |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| control (window 200/240) | `2026-12-04-5ba9a8d7-seeded` | `BUILD_RC=0 BIN_FRESH=1 SEED_RC=0 MEASURE_RC=0` | 65 | 52 | 4 | 61 | 1 | 2 | 7 | 32 | 0 |
| `PROBE_HEAD_WINDOW = 240` | `2026-12-04-5ba9a8d7-window240-seeded` | `BUILD_RC=0 BIN_FRESH=1 SEED_RC=0 MEASURE_RC=0` | **63** | **49** | **2** | 61 | **0** | **0** | **8** | **33** | 0 |

The control run reproduces main's published batch-AB numbers exactly (65 / 52 / 4 / 61,
`route-missing` 1, `covered` 32), which is what makes the second line a measurement rather than noise.
Artifacts: `rust/parity/backend/api-surface-diff-2026-12-04-5ba9a8d7-seeded.json`,
`…-window240-seeded.json` plus their `.md` siblings. Logs in `logs/`.

### Rows this moved, by name

Closed (3 net across two families):

| kind | case | file:line |
| --- | --- | --- |
| route-missing | `missing-route:/rest/dashboards/{}/duplicate` | `rust/crates/server/src/routes/mod.rs:45` |
| error-envelope | `expired-token:core/unproven` | `rust/crates/server/src/metadata/api/errors.rs:9` |
| error-envelope | `expired-token:metadata/unproven` | `rust/crates/server/src/metadata/api/errors.rs:9` |

Re-opened (1) — **not my file**:

| kind | case | port file:line | ref vs port |
| --- | --- | --- | --- |
| error-contentType | `expired-token:metadata/contentType` | `rust/crates/server/src/metadata/api.rs:991` | `application/json` vs `application/json; charset=utf-8` |

That re-opening is the honest half of this change. On the expired-token request the reference answers
401 with a bare `application/json`; the port adds `; charset=utf-8`. The 200-byte reference window cut
the body before its root closed, so the two halves were never comparable on that case and the old
`surface` pairing scored it as agreement-by-absence. A symmetric window can see it, which means the
content-type asymmetry on that one case is real and belongs to `metadata/api/**`, i.e. the
meta-converge lane. It is handed off, not fixed here. `error-contentType` therefore reads 7 → 8 while
`route-missing` goes 1 → 0 and `error-envelope` 2 → 0.

## Flip evidence (Python selftests exit 1, not cargo's 101)

`logs/flip-differ.log` with per-leg bodies in `logs/flip-differ-red-asymmetric.log`,
`logs/flip-differ-red-both-200.log`, `logs/flip-differ-green.log`:

```
MUTANT_APPLIED=ref_back_to_200
LEG=red-asymmetric RC=1 FIDELITY_RC=0        # 6 named FAILs
RESTORED_IDENTICAL=ref_back_to_200
MUTANT_APPLIED=window_200
LEG=red-both-200 RC=1 FIDELITY_RC=0          # 2 named FAILs
RESTORED_IDENTICAL=window_200
LEG=green RC=0 FIDELITY_RC=0
RESTORED_IDENTICAL=final
FLIP_DONE=2026-12-04T08:11:49Z
```

The first mutant is the pre-fix asymmetry itself (reference `[:200]`, port `[:PROBE_HEAD_WINDOW]`) and
fails on both branches for the 228-byte body — that is the bug being pinned, so the pin is not
vacuous. The second mutant sets the shared constant to 200, i.e. a symmetric-but-too-small window, and
still fails for the 228-byte body while the 264-byte fixture stays legitimately open:

```
FAIL dispatch-clear-selftest: the measured 228-byte dispatcher body on the 2xx branch: the reference
head is 200 bytes while the port head is 228, so the dispatch leg compares two windows and a body
between them can never close on both sides
FAIL dispatch-clear-selftest: the measured 228-byte dispatcher body (228 bytes) through a 200-byte
window: verdict=False axis='error head truncated before the root closed ref=json[error,messages,statusCode]
port=json[error,messages,statusCode]' refPartial=True portPartial=True, so the leg must clear for the
bytes the ledger actually probes
```

## Reproduce

```sh
cd .worktrees/rest-dispatch-2
python3 rust/tools/api-surface-diff.py --dispatch-clear-selftest; echo RC=$?
sh rust/parity/rest-dispatch-2/differ-window-2026-12-04/scripts/flip-differ.sh
sh -c 'SYNC_UI_PARITY=0 RUN_LABEL=2026-12-04-$(git rev-parse --short HEAD)-window240-seeded \
       NUDGE_BIN=$PWD/rust/target/debug/nudge-server sh rust/tools/differ-fidelity-run.sh'
```

`scripts/flip-differ.sh` is the battery that produced `logs/flip-differ.log`; it applies each mutant
in place, runs the flag, then restores and hash-verifies the file. `logs/selftest-legs.txt` records
the three runner-invoked selftests with their rc (`--differ-fidelity-selftest RC=0`,
`--route-selftest RC=0`, `--dispatch-clear-selftest RC=0`) because `--route-selftest` prints nothing
on success — an empty log there is a green leg, not a missing one.

## Two boundaries to read before reusing these artifacts

- `differ-fidelity-run.sh:13` defaults `NUDGE_BIN` to the **main repo's**
  `rust/target/debug/nudge-server`, not the worktree build. My tip carries no `.rs` delta so the two
  binaries are behaviourally identical here (both rebuilt from the same source tree), but a run that
  does carry `.rs` must pass `NUDGE_BIN=$PWD/rust/target/debug/nudge-server` or it measures main.
- Adding ~84 lines shifts the differ's self-derived anchors: `rest.referenceScanAnchor` reads
  `rust/tools/api-surface-diff.py:6810` in the control artifact and `:6888` in the window240 one. Same
  template, different number — the batch-AB ledger prose is unaffected, a row-count comparison across
  those two revisions is not.

## Reference read-only

Both legs are GETs against `127.0.0.1:3001` and the port instance on `:3021`. `referenceOnlyCount`
(33), `referenceDeclared` (101) and `referenceTemplated` (36) are identical between the two runs, i.e.
the same fixed route set was read twice. The companion export capture in
`../export-252-2026-12-04/capture-252.json` stamps `writesIssued: 0`.
