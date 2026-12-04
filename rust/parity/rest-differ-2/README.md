# rest-differ-2 — the two differ-fidelity rows, measured on the folded tip

Measured on `feature/rest-dispatch` (fold base `babc01ee`, merged to `origin/main` `0b55f5e4`,
differ commit `eb7de569`). Everything here is reproducible without the reference at `:3001`:
each leg is a `python3 rust/tools/api-surface-diff.py --<name>-selftest` that reads the tracked
upstream source, the port's Rust registries and the tracked seeded artifacts. No Rust code, no
ledger row text, and no `rust/UI_PARITY.md` content changed in this work.

Python selftests exit **1** on a failure, not cargo's **101**. Every flip below records the exit
code the instrument actually produced plus the named `FAIL` line, and every battery ends with a
hash-verified byte-exact restore.

## #287 — a route-missing row must not clear on any handler answer

The rule itself was already implemented and already pinned at the function level:

| site | what it decides |
| --- | --- |
| `rust/tools/api-surface-diff.py:4993` | `port_specific_handler` returns `(False, "transport" / "bodyless-no-evidence" / "spa-shell" / "cannot-route" / "record-catch-all")` for anything that is not evidence of a real handler, and `(True, "handler http %s")` otherwise |
| `rust/tools/api-surface-diff.py:5112` | `dispatch_clear_verdict` gates on transport, status class, exact `extensions.code`, answer kind, visible top-level keys, `ref_keys != port_keys`, truncated error heads |
| `rust/tools/api-surface-diff.py:5062` | `DISPATCH_CLEAR_CONTROL = "/rest/companies"` — the neutral control path |
| `rust/tools/api-surface-diff.py:5154` | `dispatch_clear_control` probes that path with the same two-sided arguments |
| `rust/tools/api-surface-diff.py:5166` | `dispatch_clear_outcome` yields `covered` only when the path **and** the control both clear |

The hole was the **call site**, not the rule. Two behaviour mutants passed all six selftests:
one that released the path on any handler answer, one that dropped the served guard. Both are now
pinned inside the leg body (`dispatch_clear_selftest`, pins start at `rust/tools/api-surface-diff.py:3577`):
one `dispatch_clear_verdict(ref_status, ref_body,` call, one `dispatch_clear_outcome(` call, the
release gated on `== "covered"` with its `dispatch_covered.append(record)` + `continue`, the
`"controlUsable"` field on the gap record, and `dispatch_gaps.append(record)` ordered before the
`"missing-route:%s"` row.

Flip evidence on the tip (`logs/flip-tip.log`, `logs/flip-f287.log`):

```
MUTANT_APPLIED_OK SYNTAX_OK (release condition accepts any handler answer)
=== f287 flag=--dispatch-clear-selftest FLIP_RC=1
FAIL dispatch-clear-selftest: the REST leg releases a path from the route-missing count on
something other than a covered verdict, so a bare handler answer clears the row again
f287 RESTORED_HASH=c0fef39eee6d01aa
```

Application site, unchanged by this work except for line drift: `served, why =
port_specific_handler(port_status, port_body)` at `:5283`, `if served or static_dispatch:` at
`:5286`, the covered-only release at `:5295`, the row at `:5312`.

Earlier batteries: `logs/mut-287.log` (8 rule mutants, D1–D8, each RED 1 with a named FAIL),
`logs/mut-287b.log` (5 integration mutants D9–D13; before the leg-body pins D9 and D10 read
GREEN, which is the defect this commit closes).

**Not measured here:** the live two-sided half. `dispatch_clear_control` performs real GETs, so the
selftest pins the control *pair* as a fixture plus the truth table, not the probe. Needs `:3001` →
`reference_unreachable`.

## #253 — stop the differ from harvesting handler-less controller base paths

Harvest rule (`rust/tools/api-surface-diff.py:6503-6517`): `decorator_bases` at
`rust/tools/api-surface-diff.py:6403` reads the `@Controller` paths, `_HTTP_VERB_DEC_RE` finds the
verb decorators at `:6506`, and a route is the join of mount prefix + base + verb path at
`:6513-6514`. So a bare base enters the set only when a verb decorator registers the base itself
(`@Get()` / `@Get("")`), matched by `_EMPTY_ARG_VERB_DEC_RE` at `rust/tools/api-surface-diff.py:6323`.

What this commit adds is a **general pinned census** instead of the single `/file` assertion, in
`route_selftest` at `rust/tools/api-surface-diff.py:2235-2255`:

- `controller-bases-are-harvested-from-the-tree` — denominator control: the glob must find ≥ 20 bases.
- `handler-less-bases-exist-to-be-excluded` — proves there is something to exclude, so an empty
  exclusion set cannot read as agreement.
- `every-harvested-base-registers-the-base-itself` — no base in the route set lacks a base-owning handler.
- `no-handler-less-controller-base-is-harvested` — the direct statement of the row.

Census over the whole 2.61.0 tree, re-measured through the differ's own functions
(`scripts/artifact-253-check2.py` → `logs/artifact-253-check2.out`): the harvest holds **101** routes,
**42** controller bases, **23** of which register their own base and all 23 are in the harvested
route set, **0** handler-less bases appear in it, **19** are excluded — including bare `/webhooks`,
which is **absent** from the route set while `/webhooks/:id` is present. Excluded examples:
`/.well-known`, `/app/billing`, `/application-registration-claim`, `/apps/connections`, `/auth`,
`/auth/apps`, `/emailing`, `/oauth`, `/rest`. The alternate 2.61.0 checkout yields the identical 101
(`logs/census-253b.out`), so the count is not an artifact of which checkout the differ points at.

Artifact check, and it corrects an earlier draft of this file. The four tracked seeded artifacts carry
these `route-missing` cases: `1b2daa0c` → 1 (`missing-route:/file`), `dcaf4d79` → 1
(`missing-route:/file`), `batchU` → 2 (`/file`, `/rest/ai/generate-text`), `batchH` → 39. **None of
them is a handler-less controller base** (`route_missing_that_are_handler_less_bases=[]` in all four).
`/file` itself is not one of the 42 census bases — the current route set contains only
`/file/record-export/{}`, `/file/{}/{}` and `/file-upload/{}` — so the bare `missing-route:/file`
rows in those artifacts come from measures taken before the harvest rule landed, and they stay in the
tracked artifacts until a measure runs with a live reference. That re-measure is `reference_unreachable`
right now, so this file records the census rather than a fresh row count.

Flip evidence on the tip (`logs/flip-tip.log`, `logs/flip-f253.log`):

```
MUTANT_APPLIED_OK SYNTAX_OK (no verb decorator registers its own base)
=== f253 flag=--route-selftest FLIP_RC=1
FAIL every-harvested-base-registers-the-base-itself: got ['/auth/google', '/auth/google-apis',
 '/auth/microsoft', '/auth/microsoft-apis', '/client-config', '/emailing/unsubscribe', '/healthz', ...
FAIL no-handler-less-controller-base-is-harvested: got ['/auth/google', ...]
f253 RESTORED_HASH=c0fef39eee6d01aa
```

Blinding the regex names the base-owning controllers the census would wrongly condemn, so the leg
is reading the tree rather than a constant. `logs/mut-253.log` holds the three earlier mutants
(inflated threshold, every verb counted as a base owner, never-matching regex), each RED 1 with the
check it voids. Disclosed boundaries from the earlier run stand: `M5_RC=0`, and `decorator_bases`'
`where=short` branch has no mutant of its own.

## The ledger crash this found on the way

`render_ledger` handed one argument to two placeholders at the coercion paragraph, so it raised
`TypeError: not enough arguments for format string (got 1)` for **every** artifact, on both branches
of the conditional. Render sites: `rust/tools/api-surface-diff.py:2079` (`--ledger-only`) and
`:4323` (end of a full measure) — i.e. the artifact JSON is written and the ledger markdown is not.
Fixed at `:1876` (`"Variable coercion: %s" % (`).

Measured, not inferred: `--determinism-check` on a tracked seeded artifact read `DETERMINISM_RC=1`
with that TypeError before the fix and `DETERMINISM_RC=0` after (`logs/determinism-probe.log`,
`logs/fs2-determinism-check.log`). The regression pin is four artifact shapes inside
`fidelity_selftest` (`rust/tools/api-surface-diff.py:2664-2723`): absent coercion block, agreeing
controls, diverging control plus a payload mismatch with no baseline, and a never-run framing leg.
Mutants (`logs/mut-render.log`, `logs/mut-render-r3.log`):

| mutant | result |
| --- | --- |
| restore the two-placeholder format string | `RC=1`, four named `render_ledger raised TypeError` failures |
| drop the absent-block branch | `RC=1`, `the absent block artifact shape renders without the clause(s) ['carries no graphqlCoercion block']` |
| render a diverging control as agreement | `RC=1`, `renders without the clause(s) ['DIVERGED (scalar-at-list: status ref=200 port=400)']` |

## Still open, with the reason

| leg | state |
| --- | --- |
| #287 live half (real two-sided `dispatch_clear_control` probes) | `reference_unreachable` — needs `:3001` |
| #253 live re-proof against a fresh reference route list | `reference_unreachable` |
| #251 last-segment identifier | code landed; the wire leg needs a live reference to compare refusal bodies. Current anchors: `validate_core_path` at `rust/crates/server/src/query/entry/rest.rs:1118` (early `batch_prefix` return at `:1129`, candidate at `:1133`, refusal at `:1141-1144`), `is_valid_uuid` at `:1097`, `batch_prefix` at `:1655`, pin test at `:2570` |
| #252 `/file/record-export` envelope | handler and object key landed: `record_export_request` at `rust/crates/server/src/file/mod.rs:368`, `record_export_download` at `:429`, key `record-export/{file_id}.csv` at `:462`, `record_export_error` at `:646` emitting `{"message":…,"error":…,"statusCode":…}` at `:658` through `crate::routes::provider_envelope::json_body`; assertion legs at `:1415`, `:1435`, `:1451`, `:1467`. Remaining leg is the live download body/headers — `reference_unreachable` |
| #254 wire half, #294 live half | `reference_unreachable` (`:3001` down; Docker socket not answering) |

## What this does and does not change in the ledger

The commit adds only selftest pins, one module-level regex constant, and the one-argument fix in the
coercion paragraph. No `add(...)` call, row `kind`, path spelling or note string was touched, so the
emitted **row text** is unchanged and no ledger prose needs a splice for content.

Two honest caveats on that sentence, because the differ computes some of its own anchors at import
time:

- Adding ~132 lines shifts the line numbers inside self-derived anchors such as `REF_SCAN_ANCHOR`
  (`"rust/tools/api-surface-diff.py:%d" % collect_reference_routes.__code__.co_firstlineno`) and the
  `portFileLine` fields that a measure stamps from them. The text template is identical; the number
  moves. The coordinator measured this drift and judged it immaterial: no ledger row is added,
  removed or reworded, so no splice is required.
- The next full measure still has to run with `:3001` up. Until then the tracked seeded artifacts keep
  their stale `missing-route:/file` rows and their pre-drift anchor numbers, and the batch-X ledger row
  stays as spliced.

`scripts/mut-f287.py` and `scripts/mut-f253.py` patch `rust/tools/api-surface-diff.py` **in place** and
print `MUTANT_APPLIED_OK`; restore with `git checkout -- rust/tools/api-surface-diff.py` before
committing anything.

## Reproduce

```sh
cd .worktrees/rest-dispatch
for f in --route-selftest --dispatch-clear-selftest --differ-fidelity-selftest \
         --batch-route-selftest --enum-selftest --deprecation-selftest; do
  python3 rust/tools/api-surface-diff.py "$f"; echo "$f RC=$?"
done
python3 rust/tools/api-surface-diff.py --determinism-check \
  rust/parity/backend/api-surface-diff-2026-12-03-batchU-seeded.json
python3 scripts/mut-f287.py && python3 rust/tools/api-surface-diff.py --dispatch-clear-selftest; echo RC=$?
python3 scripts/mut-f253.py && python3 rust/tools/api-surface-diff.py --route-selftest; echo RC=$?
git checkout -- rust/tools/api-surface-diff.py
```

`scripts/` and `logs/` are the raw capture from the runs described above; `logs/flip-tip.log`
records the `RESTORED_HASH` / `RESTORED_IDENTICAL=1` markers proving the tree went back byte-exact.
