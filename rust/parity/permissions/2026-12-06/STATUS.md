# Permission block — takeover status, 2026-12-06T12:55Z

Lane: `.worktrees/permissions-parity`, branch `feature/permissions-parity`.
Backup ref (NOT foldable, unverified code): `origin/feature/permissions-parity-wip` = `58b2b5e8`.
The named branch itself has no remote tip yet — nothing here has been published for a fold.

## Premise corrections, measured

1. **The resolver defect in the brief is stale.** The brief and
   `rust/parity/coordinator/briefs-2026-12-06-b.md` §Brief PR say the port's `recordPermissions` resolver
   "answers ONE EMPTY LIST for every target". That was true of the tracked legs under
   `rust/parity/metadata-op-extra-2026-12-04/` (header `# re-capture 2026-12-06T04:41Z`), which predate
   `9b53137e` ("Route the recordPermissions root past the stub and prove its two refusal frames", 18:15 local).
   Measured 2026-12-06T12:29:43Z, reference token minted in the same run (`REF_PROBE_OBJECTS=38`, port
   `PORT_PROBE_OBJECTS=38`): the port's `/metadata` plane answers `rcount=1, 2, 3, 100` for 1/2/3/100 targets
   with `pkeys=canDelete,canRead,canSoftDelete,canUpdate`, and the refusal legs match the reference envelope
   (400 `BAD_USER_INPUT`, 400 `GRAPHQL_VALIDATION_FAILED`, 200 `data:null`). Captures:
   `rust/parity/permissions/2026-12-06/legs-record-permissions-contract.txt`, `...-raw.txt`.
   Consequence: 10 PR rows moved OPEN→CLOSED from that re-capture alone (PR-2, 4, 8, 10, 12, 14, 24, 26, 32, 34),
   `closed_to_open=0`, and PR-36 moved CEILING→CLOSED. None of these are published yet.

2. **`rust/crates/server/src/query/entry/selection.rs` does not exist.**
   `git ls-files 'rust/crates/server/src/query/entry/selection*'` and `git log -- <path>` both return empty.
   The file being reordered by meta-converge is `rust/crates/server/src/metadata/api/selection.rs`, which this
   lane also had to edit (+26 lines, see below). That is an ownership collision the coordinator has to rule on.

## The defect that is real: one validation error where the reference emits two

Two-sided, same run, both planes (`rust/parity/permissions/2026-12-06/legs-core-validation-breadth.txt`):

| leg | reference | port |
| --- | --- | --- |
| `query RP($targets: [RecordTargetInput!]!) { recordPermissions… }` on `/graphql` | 2 errors: `Unknown type "RecordTargetInput".` (col 21) + `Cannot query field "recordPermissions" on type "Query".` (col 45) | 1 error: the `Cannot query field` half only |
| `query Q($x: DefinitelyNotAType123!) { __typename }` on either plane | 2 errors: `Unknown type "DefinitelyNotAType123".` (col 13) + `Variable "$x" is never used in operation "Q".` | 1 error: the never-used half only |
| `__type(name:"RecordTargetInput")` | core `null`, metadata `present` | core `null`, metadata `present` (universes already agree) |

Root cause: `variable_validation_errors` in `rust/crates/server/src/metadata/api/graphql.rs:468` walks
`document.unresolved_variables` and `operation.variables` for the not-defined and never-used rules and never
looks at `definition.type_ref`. The builder for the message already exists
(`metadata/api/selection.rs:12006 unknown_type_error`) but was reachable only from fragment type conditions.

The port's type universes are already correct per plane — the gap is validation breadth, not a stale
registration. So the fix resolves the type against the plane answering the request:

* metadata plane: `selection.rs::known_type` / `known_type_names` (made `pub(super)`),
* core plane: the same expression that backs the core `__type` lookup at `query/entry/graphql.rs:5580-5583`,
  i.e. `schema_type_specs(schema)` names minus `CORE_HIDDEN_INTROSPECTION_TYPES`. Self-consistent by
  construction: a name the core plane introspects as `null` is a name the core plane refuses as a variable type.

Order is the measured one (`Unknown type` before the unserved root, root before the variable-use checks), and
the type error carries the named token's position, not the `$` position.

## Committed here, NOT YET RUN

* `c93bb917` — the fix. `metadata/api/graphql.rs` (split into `unknown_variable_type_errors` +
  `variable_use_errors`, `VariableDefinition` gained `type_line`/`type_column`, `parse_type` returns the
  named-token offset), `metadata/api/selection.rs` (+26), `query/entry/graphql.rs` (`core_validation_errors`
  takes `schema`, `core_type_names` behind a `OnceCell` so a request with no unknown type never builds the table).
* `58b2b5e8` — formatting only. `c93bb917` was committed rustfmt-DIRTY
  (`rust/crates/server/src/metadata/api/selection.rs:4566`, the `upsertRowLevelPermissionRules` ROOT_FIELDS
  tuple), which on its own turns the gate's `cargo fmt --all --check` leg red. Control measured: the pre-fix
  revision of all three files was clean (0 hunks), so this commit touches only these regions.

Pins added (not yet executed): `query/entry/graphql.rs` —
`the_core_plane_names_the_unknown_variable_type_before_the_unserved_root`,
`the_core_unknown_type_error_points_at_the_type_token_rather_than_the_variable`,
`the_core_type_universe_covers_declared_input_types_not_only_scalars`;
`metadata/api/graphql.rs` — `an_undeclared_variable_type_is_named_before_the_unused_variable`,
`the_metadata_plane_still_declares_the_input_type_its_own_root_takes` (this last one is the guard that keeps
the 6 already-CLOSED metadata legs from re-opening). The existing `$n:Int!` pins are the scalar-acceptance net.

## Blocked: the database plane is down, fleet-wide

Measured 12:47–12:50Z, and this is why nothing above is verified:

* `docker info` exits 1 — `Error response from daemon: Docker Desktop is unable to start`;
* `lsof -nP -iTCP:5432 -sTCP:LISTEN -t` → empty, `:6379` → empty, so `infra-db-1` and `infra-redis-1` are both
  unreachable;
* nothing listens on `:3001`, so the reference app is down and no two-sided capture is possible
  (`mint-reference-token.py` dies with `[Errno 61] Connection refused`, log at `/tmp/pr-lane/ref-token-rls.log`);
* the lane's port 3074 (pid in `/tmp/pr-lane/port.pid`) still listens, but its pool points at a dead host, so
  any reading taken through it now is garbage and was not used.

Re-arming a batch before the daemon answers reproduces BM040's `DB_TRANSITION=down@2026-12-06T12:42:39Z`.
With the daemon itself refusing, every consumer of 5432 loses the database at once — that is consistent with an
environment event and does not by itself single out a lane's db test.

## What is left, in order

1. Wait for Docker + `infra-db-1` + `infra-redis-1` + the reference on `:3001`, then `pgrep -f
   'test-workspac[e].sh'` must print nothing.
2. `CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity cargo build -j 1 -p nudge-server` (never `rust/target`),
   then run ONLY the five new pins plus the neighbouring validation pins by exact name — never the whole
   `cargo test -p nudge-server`, and never while a canonical leg is live.
3. Prove the flip bites (delete the `is_known_type` continue, expect the two core pins red), restore.
4. `bash rust/parity/permissions/2026-12-06/boot-port.sh` (mints its own ref token, probes both sides),
   then `sh rust/parity/permissions/2026-12-06/capture-all.sh`.
5. `python3 rust/parity/permissions/emit-permission-rows.py --live --json rust/parity/permissions/pr-rows.json`
   → this is what recovers the 37 rows an offline pass can only score CEILING (`live|…` root-surface rows, PR-90)
   and what writes `rust/parity/permissions/ledger-rows.md`.
6. Re-run `capture-rls-schema-contract.py --out rust/parity/permissions/rls-schema-contract.json`
   (PR-98..102), and the reflection-eligibility capture (PR-115).
7. `python3 rust/tools/check-ledger-grammar.py rust/parity/permissions/ledger-rows.md rust/UI_PARITY.md`.
8. Push `feature/permissions-parity`, then report the row inventory.

## Rows this lane cannot close by capturing

* PR-99 is emitted as CEILING unconditionally: it needs the reference engine's RLS feature-gate state, which a
  read-only reference never exposes. Reason is named in the row.
* PR-106's suggestion wording: the reference's metadata plane answers `Unknown type "WorkspaceWhereInput". Did
  you mean "WorkspaceNameAndId"?` and `WorkspaceNameAndId` exists in the port only inside
  `routes/rest_app/assets/twenty-client-sdk-metadata.mjs:6388` — it is not in any Rust registry
  (`TYPE_REGISTRY`/`INPUT_TYPES`/`ENUM_VALUES`). So the port can match the envelope and the quoted type name but
  not the suggestion, which is OPEN-WORDING rather than CLOSED. The type-absence half belongs to the
  `type-absent-310-2026-12-04` family, not to this block.

## Added while the environment stayed down (12:54Z)

**The six shape CEILINGS were a wiring bug in my own pass, not a ceiling.** `emit-permission-rows.py:470`
pairs a shape artifact with a SIBLING file named `<stem>-port.txt`; the :3074 pass only ever wrote
`legs-record-permissions-dto.txt` and `legs-record-permissions-typerefs.txt`, so `port_t` was empty and the
row fell to the CEILING branch at :471. `capture-all.sh` now also runs
`rust/parity/coverage-census-2026-12-05/permissions/capture-port-permission-shapes.py` with
`SECTION=dto` → `legs-record-permissions-dto-port.txt`, `SECTION=shape` + `SECTION=planeprobe` →
`legs-record-permissions-typerefs-port.txt`, and `SECTION=leaf` APPENDED to
`legs-record-permissions-leaf-selection.txt` (the leaf legs pair by leg name inside one file, so a sibling
would score as a port-only CEILING instead). The contract and nesting scripts already take both sides —
`capture-record-permissions-contract.py:73` has a `SIDES` tuple, `capture-record-permissions-nesting.py:233`
prints `side=%s plane=metadata` — so they needed nothing.

**Static checks that stand in for a compiler, all clean.** `git log origin/main ^HEAD --` the three edited
`.rs` files is empty (main never touched them since my base, so no lane collision);
`git merge-tree --write-tree origin/main HEAD` rc=0 with 0 CONFLICT; each of `core_type_names`,
`core_validation_errors`, `unknown_variable_type_errors`, `variable_use_errors`, `unknown_type_error_on` has
exactly one `fn` definition in the crate; all five new pin names appear exactly once and none exist on
`origin/main` (0 hits), so the pins are new work rather than a duplicate symbol. `sh -n capture-all.sh` is
clean.

**`/tmp/pr-lane/verify-and-flip.sh`** holds the whole unattended chain for when the ports answer: an abort
if a canonical leg is in play — the `test-workspace.sh` wrapper, a live `gate-batch.sh`, or a test binary
running out of the main tree's `rust/target/debug/deps/nudge_server-*` (the last one catches the orphan case
measured at 20:09: pid 39874, PPID 1, 31:54 elapsed, still appending `... ok` lines to
`/tmp/gate-BM040-harness.log` with nothing listening on 5432/6379/3001. A bare `pgrep -x cargo` condition was
deliberately NOT used: sibling lanes build continuously, so a guard that can never open starves the chain.
The `-j 1` build goes into `/tmp/nudge-target-permissions-parity`, with the five pins by `--exact` full path
(both `mod tests` are at file
top level, so the paths are `metadata::api::graphql::tests::*` and `query::entry::graphql::tests::*`), then
the neighbour legs filtered by the `::tests` module prefixes — deliberately NOT by the loose word
`variable`, which also matches `db_tests` legs and those want the gate's shared database. Two flips follow:
core-side `type_errors` replaced by an empty Vec (both core pins must go 101) and the metadata-side call
wrapped in `if false` (the ordering pin must go 101), each restored with `git checkout HEAD -- <that one
file>` — safe because the fix is committed, so HEAD is the version to return to.

Both guards were exercised rather than assumed, while the environment was still down: running
`verify-and-flip.sh` exits **9** with `LIVE_HARNESS=none GATE_WRAPPER=969 73711 CANONICAL_TEST_BINARY=39874`
and later `GATE_WRAPPER=none CANONICAL_TEST_BINARY=39874` — i.e. it refused on the orphaned binary alone,
which is the case a `test-workspace.sh`-only check misses (the wrappers died at ~20:10 and the log kept
growing). Two stamps in that script were also wrong and are fixed: the `vm_stat` parser dropped every value
because macOS terminates each count with a period (it printed `USABLE_GIB=` empty, then `0.0`), and the real
reading is **4.16 GiB usable** on a 16 GiB box with 5.4 GiB of swap used, computed as
(free 4034 + inactive 252867 + speculative 16248) × 16384. A sibling poller reporting `avail_gib=33` is
reading disk, not RAM — the two must not be confused when deciding whether a cold `-j 1` build is safe.

**Fleet observation, not mine to fix:** two `gate-batch.sh BM040` processes ran concurrently (pid 969 →
harness 27409 at 25:35 elapsed, pid 27390 → harness 34110) while `docker info` returned rc=1 and
nothing listened on 5432/6379/3001. Two legs of the same batch, both with no database — reported to the
coordinator as environment events that must not be published from.

## The rows file's column count is six, not seven (measured)

`AGENTS.md` gives the canonical shape as `| id | state | divergence | reference | port | file:line | rows |`
(seven cells), and that header does exist in `rust/UI_PARITY.md:9958`. But the published `PR-*` rows sit in a
later sub-table headed `| id | state | divergence | reference | port | anchor |` — `UI_PARITY.md:10545`, 7
pipes / 6 cells, with `PR-2` at :10548 confirming it. A seven-cell row in that region disagrees with its own
region width, which is the silent-drop failure the ledger rules are about. So `render-rows-md.py` emits six
cells, refuses to invent a seventh, and prints the state of every row it writes.

Format-tested offline against the 19:30 preview artifact (an OFFLINE pass, so its 40 CEILINGS are the expected
offline reading rather than a verdict): `ROWS=114 PIPE_FIXUPS=6 BAD_STATE=0 WIDTHS=[8]`, and
`check-ledger-grammar.py` on the rendered file returns `rows=114 bad_state=0 bad_cells=0` with
`LEDGER_GRAMMAR_TOTAL|violations=0`. Six notes (PR-110..PR-114, PR-116) carry a literal pipe from their
`file|leg` keys; the renderer replaces it with a middle dot and names each row on stderr rather than
`\|`-escaping, because these files are grepped. `PR-1` is the tier row and is not in `pr-rows.json` (the
emitter's ids start at `PR-2`), so it is written by hand beside the rendered block.

## Merged main at 20:00 — the guard is now in this lane, and its self-test has a sharp edge

`334da0e2` merges `origin/main` (`61f96aca`): `git diff --name-only HEAD^1 HEAD -- '*.rs'` is **0**, so the
verification chain is unaffected, and all my literals survived (re-grepped after the merge:
`unknown_variable_type_errors` 2+2, `core_validation_errors` 6, five pins 1 each). `rust/tools/pg-shared.sh`
now has `nudge_harness_db_name` as a constant plus `nudge_pg_assert_writable`, and
`rust/tools/test-harness-db-guard.sh` landed.

**Do not run that self-test bare while any harness is live.** Cases 4 and 5 do
`: >"$nudge_harness_live_marker"` … `rm -f "$nudge_harness_live_marker"` (test-harness-db-guard.sh:65-79), so
a bare run deletes the marker the live leg relies on — the exact disarmament the AGENTS.md section is about.
The variable is overridable (`pg-shared.sh:19`, `${NUDGE_HARNESS_LIVE_MARKER:-/tmp/nudge-harness-live}`), so
`NUDGE_HARNESS_LIVE_MARKER=/tmp/pr-lane/harness-live-marker bash rust/tools/test-harness-db-guard.sh`
confines the create/remove to a scratch path while still proving all seven cases (case 3 reads the live
harness pid, which the override does not touch). It was not run in this window: two `test-workspace.sh` legs
were live and the marker path did not exist yet because that gate started on the pre-guard tip.

**The peer session published the rows from an OFFLINE pass while I was merging.** `afb70c5d` (19:59:47, this
same worktree) committed `rust/parity/permissions/ledger-rows.md` plus their edits to my renderer and to
`emit-permission-rows.py`. Their renderer version is the one now on disk and it is better — it wraps the rows
in `<!-- BEGIN census-pr-rows -->` markers so the fold can splice them and the checker can see them, and it
prints a tally. Measured against the committed artifact: `regions=1 inside_rows=114 bad_state=0 bad_cells=0`,
`violations=0`, and their `PR-98` anchor `metadata/api/selection.rs:4330` is the CORRECT current line (my
scratch re-render from the 19:30 preview json still said `:4323`, i.e. seven lines stale — the published file
re-derives anchors, so it wins).

What that file is NOT: a verdict. Its `TALLY CEILING=40 CLOSED=52 OPEN=9 OPEN-PLANE=13` is the offline
reading, and the 13 `OPEN-PLANE` rows are exactly the family my `.rs` fix targets. The live pass must
re-render it; `pr-rows.json` was never committed, so the live artifact has to be produced from the
re-captured window rather than reused.

## What actually accounts for the 22 open rows (read off the scored json, not guessed)

Eighteen of them are ONE root cause — the missing `Unknown type "<T>".` diagnostic:

* `PR-103`..`PR-107` state it directly (reference 2 validation errors, port 1, and the missing message is
  named);
* the thirteen `OPEN-PLANE` rows (`PR-3`, `-5`, `-7`, `-9`, `-11`, `-13`, `-15`, `-23`, `-25`, `-27`, `-29`,
  `-31`, `-33`) carry the identical signature on the CORE plane: reference `errors=2` vs port `errors=1`, and
  where the quoted words survived the 420-char slice the extra reference word is exactly `RecordTargetInput`
  (`PR-23`/`PR-25`: ref `words=['Query','RecordTargetInput','recordPermissions']`, port
  `words=['Query','recordPermissions']`). Their note text calls it "the stub-root plane split, not a behaviour
  gap" — that attribution was written while the stub was the suspect and is now wrong: the plane pairing is
  fixed, the residue is the validator.

The other four are a different family and no capture closes them: `PR-98` (a root accepting an undeclared
payload subfield), `PR-100` (66 roots missing from `ROOT_FIELDS`), `PR-101` (`fields: null` on all 272
introspected OBJECT types), `PR-102` (`objectRecordCounts` return type declared by name only). Those need
product work in `metadata/api/selection.rs`, which is not this block's file.

Expected live reading after the fix, stated in advance so it can be falsified rather than narrated: the 13
`OPEN-PLANE` and `PR-103`/`104`/`105`/`107` go CLOSED (17), `PR-106` goes OPEN-WORDING at best — re-verified
on this tip: `grep -rn WorkspaceNameAndId rust/crates --include='*.rs'` is **0 hits**, so the port can match
the envelope and the quoted type name but not the reference's `Did you mean "WorkspaceNameAndId"?` clause. If
the live pass leaves any `OPEN-PLANE` row still at `errors=1`, the fix did not reach that plane and that is a
code verdict, not a capture miss.

Spot-checked the published file's anchors rather than trusting them: `selection.rs:4330` is
`const ROOT_FIELDS: &[(&str, &str)] = &[` and `:13795` is `pub fn is_validated_root(field: &str)` — both
correct on this tip, and no row still cites the stale `:4323`.

## Parked at 13:15Z — the block is tidied, the fix is still unbuilt

The coordinator asked for a pause, so this section records the state rather than starting another measurement.

**What the fix's status actually is.** `stat -f %m` on `/tmp/nudge-target-permissions-parity/debug/nudge-server`
is `19:27:23` local (12:27:23Z) and `c93bb917` is authored `19:45:41` (12:45:41Z): **the binary predates the
fix by 18 minutes, so `c93bb917` has never been compiled.** Every capture in this window — including
`legs-pr-frames.txt` at 12:38:36Z — is a PRE-fix reading, which is what the OPEN rows claim, and the tracked
files are byte-clean against HEAD so nothing post-fix overwrote them. Two servers were still listening on the
lane's own ports running that old binary (`:3074` pid 26340, `:3112` pid 26605), and the detached driver
(pid 70564) was still alive even though its wrapper had reported exit 0 hours earlier; all three stopped by
PID. The lane holds no port and no builder now (`pgrep -x cargo` for this target dir is empty).

**Counted what the four-side artifact settles** (needs no server, so it landed during the outage). The two
properties are now rows in their own right, emitted from `legs-pr-frames.txt` by `frame_plane_legs()` wired
into the emitter's `main()`:

* `PR-117` OPEN — **26 legs across both planes differ from the reference by exactly one validation message,
  the `Unknown type "<X>".` the variable-type rule would emit, and nothing else** (metadata 5, core 21), over
  the named types DefinitelyNotAType123, ObjectRecordFilterInput, RecordTargetInput,
  UpsertRowLevelPermissionRulesInput, WorkspaceWhereInpu, WorkspaceWhereInput. This is the counted version of
  "one rule site accounts for the family", and it is the row that flips CLOSED on the live re-capture.
* `PR-118` OPEN-WORDING — 1 leg (`metadata/unvalidated-views`) where the port answers the same refusal stem
  and drops only the `Did you mean …?` suffix. `roles-root` shows the reference suggesting where the port
  prints no message at all, so it stays inside the validator family rather than this one.

Region now `ROWS=116` (`TALLY CEILING=40 CLOSED=52 OPEN=10 OPEN-PLANE=13 OPEN-WORDING=1`), grammar
`inside_rows=116 bad_state=0 bad_cells=0 dups=0`, `violations=0`.

**Two traps closed in the driver, which is now tracked** at `rust/parity/permissions/2026-12-06/verify-fix.sh`
(was `/tmp/pr-verify-and-capture.sh`, so it died with the scratch dir): a non-zero `BUILD_RC` aborts with rc 5
instead of falling through to `boot-port.sh`, and a new stamp `BINARY_CONTAINS_FIX=` compares the binary epoch
against `c93bb917`'s and aborts when the binary is older. Without those two, a failed build boots the
pre-fix binary and the whole re-capture reads as post-fix — the exact false verdict this section exists to
prevent.

The two earlier drafts of that chain, `verify-and-flip.sh` (build, pins, flips) and `post-recovery.sh` (boot,
capture, live score, render), are deleted by this commit: `verify-fix.sh` is their union plus the window wait
and the two aborts, and three drivers for one sequence is how a later run executes the wrong one. Their
content stays readable in `59e3a22b`. One guard they had and `verify-fix.sh` did not is now moved over: the
window also refuses while a canonical test binary is live (`pgrep -f 'debug/deps/nudge_server'`), which is the
case that caught this lane at ~13:10Z (line 155: `LIVE_HARNESS=none`, an orphan outliving its wrapper). `run-rls.sh` survives because it regenerates a different artifact (`rls-schema-contract.json`);
the refusal quoted at line 155 stays a valid reading of what happened, only the script that produced it is
gone.

**A published anchor pointed outside the repo.** `rust/UI_PARITY.md` and the census `ledger-rows.md` each cite
`rust/parity/permissions/unvalidated-roots.json` while the file existed only in this worktree (untracked). It
is tracked now; before this commit a fold that spliced those rows published an anchor to a path the
repository does not have.

**Environment reading at park time, for the record:** at 13:12:30Z `docker info` still failed
(socket `500`/`EOF`) and `:5432`, `:6379`, `:3001` had no listener; at 13:14:48Z the daemon was back
(`twenty-ref` Up 48s, `infra-db-1` Up 45s health `starting`, `infra-redis-1` Up 43s, all three ports answered
by the docker forwarder pid 81733) and disk read `avail_gib=100` after the coordinator's reclaim. A
`gate-batch.sh BM04` leg started at 13:14:33Z, so the build window was not open when the lane parked.
The 51 minutes between those two probes are also why the first BM04 attempt ran with no database: per
AGENTS.md its harness leg is an environment event, not a code verdict. Ninety seconds after the new leg
started the same probe read `gate=2 harness=2 canonical_binary=1 live_marker=present docker_rc=0` (13:19Z), so
the canonical harness was mid-leg at park time and this lane deliberately holds no port, no builder and no
database write.

**To resume**, in this order, only when `gate-batch`/`test-workspace` are both absent, the live marker file is
gone, and `:5432`/`:3001` answer:

```sh
LANE_PORT=3112 bash rust/parity/permissions/2026-12-06/verify-fix.sh   # build → boot → capture → pins → 2 flips → re-score
```

Expected, stated in advance: `PR-117` CLOSED, the 13 `OPEN-PLANE` rows and `PR-103`/`-104`/`-105`/`-107`
CLOSED, `PR-106`/`PR-118` at OPEN-WORDING, and the pins red under both flips. If any `OPEN-PLANE` row still
reads `errors=1` there, the fix did not reach that plane — a code verdict, not a capture miss.

**Push state:** `feature/permissions-parity` still has no remote ref, deliberately — its tip contains the
unrun `.rs` fix. The tree is backed up forward-only to `origin/feature/permissions-parity-wip` so it survives
session death without becoming foldable.


## Re-captured on the fixed binary (13:29Z) — the block moved, and the shared .rs is contested

`BIN_MTIME=20:28:02` (=13:28:02Z) is **after** the fix commit `c93bb917`, so the earlier line here
("the binary predates the fix by 18 minutes, so `c93bb917` has never been compiled") is superseded:
the fix is built, booted on :3112, and re-measured four-sided.

Narrowing applied on top of `c93bb917`: `core_validation_errors` now returns `variable_use_errors`
alone for any classification that is not `Core`, because the live core plane answers a served
workspace root with **no type diagnostic at all** (`probe-core-universe.py`, three ctrl legs,
`errors=0` on both sides). The old shape applied the *metadata* type map to served core roots and
invented `Unknown type "ObjectRecordFilterInput"`.

Frames battery re-run (52 legs): metadata `shape_equal` 32→44, core 27→50, and the
`unknown_type_only` family is **gone from both planes**. Ledger re-scored offline from these
artifacts: rows=116 CLOSED 52→76, OPEN 10→5, OPEN-PLANE 13→0, CEILING 40→34.

Two flips, both red and both restored by byte snapshot (`run-type-flips.sh`, `AFTER_HASH==BASE_HASH`):
forcing the metadata `known_type` closure to always-known reddens the metadata pins; disabling the
non-`Core` gate reddens `a_served_workspace_root_reports_no_unknown_variable_type`.

New measured divergences, neither of them the unknown-type rule:
- metadata `/metadata`: the reference suggests for a served root field (`Cannot query field
  "findManyPeople" on type "Query". Did you mean "findManyAgents"?`) and for `WorkspaceWhereInput`
  (`Did you mean "WorkspaceNameAndId"?`); the port emits the bare sentence — the root/type candidate
  sets, not the rule (`probe-pin-doc.py`).
- core `/graphql`: the reference's `__type(name:)` answers null for **every** name tested including
  `Workspace`, so the core type universe that decides which variable types it flags is not
  enumerable from the reference; the port matches the reference's verdict on every leg captured, and
  the residual is its `Did you mean` candidate list. That is a CEILING with this reason, not an open row.

Write collision: another session is live in this worktree on
`rust/crates/server/src/query/entry/graphql.rs` and `.../metadata/api/graphql.rs` (file mtimes moved
under me; `HEAD` gained `3199ffb4`/`69cd5453` while I was capturing). It reverted my corrected
expectation in `the_core_type_universe_covers_declared_input_types_not_only_scalars` back to
`["Variable \"$f\" is never used."]`, which is **red** against both the port and the reference frame:
the measured pair is `["Cannot query field \"findManyPeople\" on type \"Query\".", "Variable \"$f\" is never used."]`.
I stopped editing that file rather than race it. The other five pins are green on
`303cf919973e`; on the current tree content the count is 5 passed / 1 failed, and the failure is that
stale expectation alone.

## 13:35Z - the window opened, the chain ran, and the pin's premise was the wrong model

**BM043 closed green**, so the window was real: `harness leg rc=0 passed=3692 failed=0 db_state=reachable
db_loss_lines=0`, `GATE_DONE` at 13:35:03Z. `verify-fix.sh` opened five seconds later and completed:

```
BUILD_RC=0 BINARY_CONTAINS_FIX=yes BOOT_RC=0 CAPTURE_RC=0 DONE_MARKERS=2
SUMMARIZE EQUAL=27 DIFF=2   SHAPES DATAEQUAL=7 DATADIFF=6
BASE RC=101  6 passed / 1 failed (the FAILED=2 reading was the summary line, now anchored)
FLIP_CORE_SUPPRESS / FLIP_CORE_BLIND / FLIP_META_SUPPRESS / FLIP_META_LOCATION: RC=101, sha_match=yes, red_expected=yes
UNCOMMITTED_WORK_INTACT=yes
EMIT rows=116 CLOSED=76 OPEN=5 OPEN-PLANE=0 CEILING=34 | GRAMMAR inside_rows=116 bad_state=0 bad_cells=0 dups=0
```

Every flip bit and the sha guard proved the uncommitted work survived all four. The polarity fix was
necessary: the old `|_: &str| false` leg against `is_known_type` could only ever add errors.

**The remaining red is a wrong assertion, not a product defect.** Probing the live reference
(`probe-universe-scope.py`, queries only, unserved root, both planes, both sides, 37 lines banked in
`universe-scope-probe.txt`):

| declared type | ref `/graphql` | port `/graphql` before the change |
| --- | --- | --- |
| `String`, `Int`, `Float`, `Boolean` | known | known |
| `ID` | **`Unknown type "ID".`** | accepted |
| `JSONObject`, `PageInfo`, `PersonFilterInput`, `FilterIs`, `WorkspaceMember` | **`Unknown type`** | accepted |

Four of the eight legs diverged and the port was the permissive side, because the universe came from
`schema_type_specs(schema)` - every workspace object and filter type. The reference's core path validates
against those four builtin names only, and `ID` is not among them, which is why the list is written out
instead of derived. `core_type_names` is deleted, `CORE_VARIABLE_TYPE_NAMES` replaces it, the parameter it
fed is `_schema`, and `cargo check -j 1 -p nudge-server --lib` finished clean in 1m04s with no warnings.
The pin is renamed `the_core_plane_names_a_workspace_input_type_as_unknown` and a second pin
`the_core_variable_universe_is_the_measured_builtin_names_and_not_id` carries both directions - `String`
silent, `ID` named - because it is the only leg a blind (`nothing is known`) flip can bite.

## Three divergences this block measured but does not own (route, do not absorb)

1. **The port declares neither `WorkspaceNameAndId` nor `WorkspaceUrls` on the metadata plane.** The reference
   answers `Variable "$x" cannot be non-input type "WorkspaceNameAndId".` (it knows the type); the port answers
   `Unknown type "WorkspaceNameAndId". Did you mean "WorkspaceMember", "WorkspaceAiStats", ...`. Those names
   exist in this repo only inside `routes/rest_app/assets/twenty-client-sdk-metadata.mjs` (6316/6388/6395) and
   in `UI_PARITY.md` prose - zero declarations in `rust/crates/**/*.rs`. So `PR-106` changes direction: the
   port is missing types, and the suggestion suffix is only the symptom. This is the CC-19..CC-22
   missing-object-type cluster (meta-converge), not a wording row.
2. **The port has no `VariablesAreInputTypes` rule at all.** `grep -rn 'cannot be non-input' rust/crates`
   returns nothing, yet the reference emits that message on both planes for every non-input variable type it
   knows - which is why those frames read 3 errors against the port's 2 (`487` vs `324`, `490` vs `570`,
   `485` vs `324`). A whole missing rule, larger than this block.
3. **Filter shape on a served core root.** For
   `query Q($x: String) { people(filter: {name: {eq: "z"}}) { edges { node { id } } } }` the reference refuses
   with `Sub field "eq" not found for composite type: FULL_NAME. Available sub fields: firstName, lastName.`,
   while the port accepts the filter and reports only the unused variable. Belongs to the filter tier.

## Instrument and concurrency notes

- `legs-pr-frames.txt` prints `side=ref/metadata` with a slash where every other artifact prints `side=ref-core`.
  Anything pairing on the `ref-`/`port-` prefix reads those 8 frames as absent - my first parse reported
  `ref=0 port=0` for that file for exactly that reason.
- A peer session is live in this worktree: `metadata/api/graphql.rs` was written at 20:27 and again at 20:38,
  and `query/entry/graphql.rs` changed under my first edit, leaving calls to the function I had just deleted
  (a non-compiling tree). I completed my own edit instead of reverting theirs, snapshotted both files to
  `/tmp/pr-lane/peer-{core,metadata}.snap`, and `cargo check` proves the result compiles. Single ownership of
  `query/entry/graphql.rs` still needs the coordinator's ruling.

# 13:55Z - the core-plane universe, measured in both directions

## What the reference's core path actually accepts

Every name its own `__schema` declares was posted on `/graphql` as
`query Q($x: <T>) { definitelyNotARoot { id } }` (non-routable root, so nothing can be written):
13 scalars, 23 enums, 6 input objects, 6 objects, plus the roots and `__Type` - 45 names, artifacts
`ref-builtin-universe.txt`, `ref-declared-types-universe.txt`, `enum-probe` output below.

| verdict on the reference core path | names |
| --- | --- |
| accepted (no unknown-type error) | `Boolean` `DateTime` `FilterIs` `Float` `Int` `JSON` `String` `UUID` `WorkflowRunStatusEnum` `__DirectiveLocation` `__TypeKind` |
| `Unknown type "<T>".` | `ID` `BigFloat` `BigInt` `Cursor` `ConnectionCursor` `Position` `TSVector` `Upload` `Time` `Decimal` `JSONObject` `Person` `PersonFilterInput` `CompanyFilterInput` `PersonCreateInput` `PageInfo` `WorkspaceMember` `Actor` `Address` `ActorContextInput` `ActorCreateInput` `ActorFilterInput` `OrderByDirection` `ActorSourceEnum` `TaskStatusEnum` + 14 more declared enums |
| `Variable "$x" cannot be non-input type "<T>".` | `Query` `Mutation` `__Type` |

The accepted set is **not** the declared set and **not** the builtin four: the core path declares an `ID`
scalar and a `Cursor` scalar and reports both unknown, while `FilterIs`, `WorkflowRunStatusEnum`, `UUID`,
`JSON` and `DateTime` pass. So the two earlier models of this rule were both wrong:

- `schema_type_specs` (~2,000 metadata names) accepts everything the reference rejects - measured as HTTP
  legs for `ID`, `PageInfo`, `PersonFilterInput`, `WorkspaceMember` in `universe-scope-probe.txt`;
- the four-builtin const rejects everything the reference accepts beyond the builtins - measured below.

## The four-builtin const was a regression, and one of my own pins green-locked it

`probe-universe-both-sides.py` (58 legs, both planes, both sides, port on :3112 running the const build,
`universe2.txt`): **44 AGREE / 14 DIVERGE**. On the core plane the const produced 8 divergences in the new
direction - `UUID`, `JSON`, `DateTime`, `FilterIs`, `WorkflowRunStatusEnum` reported `Unknown type` where the
reference accepts them, and `Query`, `Mutation`, `__Type` reported unknown where the reference reports the
non-input rule. Worse, `the_core_plane_names_a_workspace_input_type_as_unknown` asserted
`Unknown type "FilterIs".` - the port's own behaviour, not the reference's - so it passed while encoding the
bug. That is the failure mode this block keeps hitting: a green pin whose expectation was written from the
port rather than from a two-sided artifact.

## The fix as it now stands

`CORE_VARIABLE_TYPE_NAMES` is the 11 measured accepted names, and the pins assert **both directions** so the
list cannot drift wide or narrow again: every accepted name must produce no unknown-type error, and 15
measured rejected names must produce `Unknown type "<name>".`. `FilterIs` moved from the reject side to the
accept side, and the workspace-input pin now uses `PersonFilterInput`, which the reference does reject.
The metadata plane is untouched: `super::selection::known_type` is meta-converge's predicate and its
divergences are theirs (below).

Post-fix core-plane expectation is 3 divergences (`Query`/`Mutation`/`__Type`), all one family - the missing
non-input rule. **That is a prediction; `probe-universe-both-sides.py` re-run against the new binary is what
will decide it**, and until it prints, no row in this family reads CLOSED.

## The metadata plane's separate answer (`universe2.txt`, 9 divergences)

- the port's `known_type` rejects four scalars the reference accepts there: `JSONObject`, `BigInt`,
  `ConnectionCursor`, `Upload`; the port declares `Timestamp` and `Void`, which the reference does not. This
  is the CC-19..CC-22 missing-type cluster, routed to meta-converge with the leg list.
- `PageInfo`, `WorkspaceMember`, `__Type` are known-but-non-input on the reference and simply accepted by the
  port; `Query`, `Mutation` are known-non-input there and unknown here. All five are the
  `VariablesAreInputTypes` gap: the sentence `cannot be non-input type` appears 0 times in `rust/crates`, so
  the port has no such rule at all. Routed to the validation-order block (PR-14/PR-15 family).

## Suggestion text is a different algorithm, not a different pool

The reference's core-plane suggestions are `BigFloat -> "Float"`, `BigInt -> "Int"`, `Person -> "JSON"`,
`Position -> "Mutation"`, and bare for `JSONObject`, `Time`, `Decimal`, `PageInfo`, `PersonFilterInput`,
`WorkspaceNameAndId`, `WorkspaceUrls`. The port's `did_you_mean` uses `len*2/5 + 1`; the reference's pattern
fits graphql-js's `suggestList` weight `option.len*0.8 + word.len*0.2`, which explains the two legs the
port's formula gets backwards - `Person`/`JSON` distance 4 vs threshold 4.4 (suggests) and
`JSONObject`/`JSON` distance 4 vs threshold 5.2 measured against the shorter word (no suggestion). That is a
hypothesis consistent with every leg above, not a verified reading of the reference's source, and it is
recorded as OPEN-WORDING rather than absorbed here: a suggestion-formula change alters every `did_you_mean`
leg in the ledger, which is wider than this block's ownership.

## Run #3, before this change (so the numbers above are attributable)

`BASE RC=0 RESULTS=1 FAILED=0 RAN=7` at 13:54:04, then all four flips bit with
`RESTORED sha_match=yes red_expected=yes` - `FLIP_CORE_SUPPRESS` failed the 3 ordering pins,
`FLIP_CORE_BLIND` failed the universe pin, `FLIP_META_SUPPRESS` and `FLIP_META_LOCATION` failed theirs -
`UNCOMMITTED_WORK_INTACT=yes`, `EMIT_RC=0 PR_TALLY rows=116 CLOSED=76 OPEN=5 OPEN-PLANE=0 CEILING=34`,
`GRAMMAR_RC=0 inside_rows=116 bad_state=0 bad_cells=0 dups=0`. Note what that green BASE means now: it was
green against the const this section rejects, so those pin verdicts describe the old list, not the fix. Run
#4 re-measures BASE, the flips and the captures against the 11-name universe.

## 14:10Z - the universe finding is now a counted row family, and the published rows stay un-rendered

`emit-permission-rows.py` gained `universe_legs()` (wired after `rls_reflection_legs`) reading
`2026-12-06/legs-universe.txt`, so the closed name list is re-measured by the instrument instead of only by
pins that assert the port's own output. Three rows, split by CAUSE so one fix cannot silently close another:
`universe|core-accept-set` (PR-119, what `CORE_VARIABLE_TYPE_NAMES` decides), `universe|noninput-rule`
(PR-120, the missing `VariablesAreInputTypes` rule, both planes), `universe|metadata-accept-set` (PR-121, the
metadata name universe). Aggregated rather than one row per name for the reason `frame_plane_legs` gives: 29
names x 2 planes would score two root causes 58 times.

Measured on the pre-fix two-sided pass, which is the artifact now tracked (header-stamped PRE-FIX):
`PR-119 OPEN 5 of 26` - the reference core path accepts `DateTime FilterIs JSON UUID WorkflowRunStatusEnum`
and the port reports them unknown; `PR-120 OPEN 8 legs` - core `Mutation Query __Type` plus metadata
`Mutation Query` answer unknown where the reference says non-input, and metadata `PageInfo WorkspaceMember
__Type` are accepted where the reference refuses; `PR-121 OPEN 4 of 24` - metadata `BigInt ConnectionCursor
JSONObject Upload`. Grammar on that render: `inside_rows=119 bad_state=0 bad_cells=0 dups=0`,
`WIDTHS=[8]` (six cells), `LEDGER_GRAMMAR_TOTAL violations=0` against `rust/UI_PARITY.md`.

What is deliberately NOT done: `ledger-rows.md` was not re-rendered from this pass. This run is offline, and
an offline pass scores the 31 live-only legs CEILING - publishing it would drop the tier's honest CLOSED count
to win three rows, the same mistake recorded for the earlier offline preview. The tracked `ledger-rows.md`
keeps the live reading (114 rows) until a booted port re-measures it; ids PR-119..121 are allocated now so the
keys stay stable across that pass.

Attribution check, because this worktree has been shared before: `/tmp/flip-*.txt` and `/tmp/fo-retire-flip.py`
written minutes ago belong to the FO retirement lane (`selection.rs`), not here. `pgrep -x cargo` shows one
process (5890, the gate's own `cargo test --workspace`, parent 4878) and no `rustc`, no foreign flip driver.
Both modified `.rs` files are this lane's: the `metadata/api/graphql.rs` hunk changes an `assert_eq!` against
`error_locations`, which returns `Value` (graphql.rs:2076), so the previous `vec![(1, N)]` form could not
compile - it is a compile fix from the `FLIP_META_LOCATION` work, not a peer edit.

Hazard recorded for whoever runs next: `verify-fix.sh` flips and byte-restores
`rust/crates/server/src/metadata/api/graphql.rs` (lines 173, 179). Any session editing that file while run #5
is in its flip legs has its edit reverted by the restore; `UNCOMMITTED_WORK_INTACT` prints NO afterwards,
which reports the damage rather than preventing it.

Run #5 (pid 5557) is still in its wait predicate at 14:10Z - `HARNESS=4878,5891 GATE=3924,4873`, log 5 lines,
no BASE marker - so batch BM's harness leg is live and this lane is correctly not building against it.

## 14:15Z - the window was unreadable, and run #5 was replaced by run #6

Killed the parked driver (pid 5557, 11 poll lines, no BASE) before editing its script, because bash re-reads a
running file. Three things were wrong in `verify-fix.sh` and are fixed in `89ea8077`: the RAM floor measured
`df -k` (DISK - it printed 85 on a machine whose usable memory is ~4 GiB at 16 KiB pages, so the guard could
never fire); the window required `gate=0`, i.e. the whole batch, when only the harness leg owns 3040 and
`nudge_workspace_test`; and the row pass ran `--check` without `--live` in a driver that boots a port, then
rendered that offline reading over the tracked `ledger-rows.md` - the CEILING-inflation path this block is
supposed to avoid. A live pass is now gated on a request to the port (`000` = offline) rather than on `lsof`.

Run #6 (pid 19503) is polling with the corrected predicate: `gate=2 harness=2 canonical_binary=1
live_marker=present usable_gib=4 page_bytes=16384 disk_gib=85` - it will open on the harness leg ending, not
on the batch ending, and it builds `-j 1` while gate legs are live. It also runs
`capture-universe-legs.sh` inside its own window, so `legs-universe.txt` becomes the post-fix artifact and
PR-119 gets a real verdict.

Tree state: `944ab847` (evidence, 0 `.rs`) is pushed to `feature/permissions-parity`; the `.rs` universe fix
is `89895694` and the driver fix `89ea8077`, both pushed only to the neutral
`feature/permissions-parity-wip` ref until run #6 prints a green BASE and four biting flips.

## 14:26Z - run #6 verdicts, and why the enforcement family lost its readings

Run #6 (`/tmp/pr-verify.log`, window opened 14:18:32Z with `usable_gib=3 page_bytes=16384`, gate legs 0):

```
BUILD_RC=0 JOBS=2 WORK_REV=7a3f2be8 BINARY_CONTAINS_FIX=yes
BOOT_RC=0 CAPTURE_RC=0 DONE_MARKERS=2
UNIVERSE_RC=0 legs=58 agree=46 diverge=12
BASE RC=0 RESULTS=1 FAILED=0 RAN=7
FLIP_CORE_SUPPRESS / FLIP_CORE_BLIND / FLIP_META_SUPPRESS / FLIP_META_LOCATION: all red_expected=yes, sha_match=yes
```

So the core variable-type widening (`89895694`) is proven: seven base pins green on the tree that carries it, and
all four flips turn that green to red with the working tree restored byte-for-byte. The post-fix universe half
moved `44 AGREE / 14 DIVERGE -> 46 / 12`, which is PR-119 CLOSED and the residual PR-120/PR-121 OPEN.

The same run then answered the coordinator's "31 rows lost their readings" question, and the answer is two
different mechanism, neither of them the reference token:

1. **The batch's 31-CEILING block is the measure's own earlier OFFLINE pass.** `/tmp/measure-ledger-bm042.log`
   prints `PR_TALLY ... live=0` with 31 `PR_CEILINGED` lines at lines 22-58 (before the seed/boot), then a live
   pass at 146-161 with `PR_LIVE ... answered=yes`. What published is the live reading: `origin/main`
   `census-pr-rows` holds 114 rows scoring `CEILING=4 CLOSED=75 OPEN=32 OPEN-PLANE=3`. The 31 never reached the
   ledger - they were superseded inside the same run.
2. **The three genuine losses (PR-86/87/88 CLOSED -> OPEN) are a broken leg, not a broken engine.** The live pass
   printed `PR_RLS ... denied=200(-) control=3 narrow=3/3 rule_sql=0 pred_sql=0 echo=None`. Read only through the
   record censuses that looks like "the port stopped enforcing". The SQL counts say otherwise: the leg's own
   `upsertRowLevelPermissionRules` persisted nothing, so no enforcement state existed to be enforced. The reason
   was invisible because the leg captured the mutation's error text into `res["allow_leg"]["err"]` and never
   printed it.

### The leg, fixed and re-measured (14:25Z, `/tmp/pr-recheck.log`)

`add_rule()` asked for `rules{ id canReadRecords predicates{ id operand value } }`. The port now refuses the
`predicates` subfield with the reference's own message (`legs-pr-frames.txt`, leg `rls-rule-predicates-sub`:
`ref http=200 codes=[GRAPHQL_VALIDATION_FAILED] "Cannot query field \"predicates\" on type
\"RowLevelPermissionRule\"."` == `port`, byte-for-byte at 184 bytes), so the whole mutation document was rejected
before execution and no rule row was written. The enforcement censuses then described an unrestricted workspace,
which the row templates read as a filter regression.

Three changes, all in the instrument, none in an assertion:

- the write selection drops `predicates{}`; predicate persistence is proven from SQL (`pred_sql`), which is the
  stronger witness anyway - it shows the value reached the row rather than the field echoing itself back;
- the stamp prints its own preconditions: `perm_write=http=… rows=… err=… rule_write=http=… rules=… err=…
  setup_landed=…`;
- when `setup_landed` is false the four enforcement rows score **CEILING naming the refusal** instead of OPEN
  "REGRESSION", and a new always-emitted row `live|rls-behaviour|setup-refused` (PR-122) carries the write-path
  claim itself - CLOSED when both writes land, OPEN with `metadata/api/roles.rs:1343` when they do not. A row that
  only exists while the defect exists is how ids silently leave the ledger, so this one is emitted either way.

Measured before/after in the same lane, same build, one window (`WINDOW gate=0 harness=0 measure=0 canonical=0
marker=absent`, port 3112 against `nudge_ui_parity`, reference probe 38/38):

```
before  rule_sql=0 pred_sql=0 echo=None  verdicts=deny:FAIL control:FAIL narrow:FAIL restore:FAIL -> 4 CEILING + PR-122 OPEN
after   rule_sql=1 pred_sql=1 setup_landed=True perm_write=http=200 rows=1 rule_write=http=200 rules=1
        verdicts=deny:PASS control:PASS narrow:PASS restore:PASS   CEILINGED_COUNT=0
        PR_TALLY rows=120 CLOSED=112 OPEN=5 OPEN-PLANE=0 CEILING=2   GRAMMAR_RC=0 bad_state=0 bad_cells=0 dups=0
```

PR-86/87/88/89 are CLOSED again on their own measurements, PR-90 (`predicate-echo`) is CLOSED because the question
it can now decide is whether the two refusals match - they do - and PR-98 flipped CLOSED from the refreshed
`rls-schema-contract.json`: the port refuses `rules{ notAFieldAtAll }` with the reference's message on this root,
so the payload position is validated (`payloadWalk` still answers data for `webhooks` alone, which is PR-100's
business and unchanged).

### The remaining instrument hazard, for the coordinator

Two emitters write the same region. The batch runs
`rust/tools/measure-batch-ledger.sh:170` -> `rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py`
with that directory's own `permission-row-ids.json`; this lane's copy is
`rust/parity/permissions/emit-permission-rows.py` with a different id map. Both target
`<!-- BEGIN census-pr-rows -->`, so the same claim can be published under two ids and the counted region depends
on which script spliced last. One of them has to be declared the owner; the three fixes above are in the lane copy
and port to the census copy as a one-line patch each (`_frame_err`, the `setup_landed` gate, the shortened
`add_rule` selection).

## 14:30Z - the merge-gate contract is closed on this build; PR-122's id is claimed

`rust/parity/frontui/merge-gate/consumer-contract-2026-12-06.md` asserts "the port answers **0 rows** on every one of
those legs today". That premise is stale: `9b53137e` (already in `origin/main`, 12-06 18:15) routes the
`recordPermissions` root past the stub, and a read-only probe of the contract's exact document on this lane build
(`:3113` against `nudge_ui_parity`, driver `/tmp/pr-rp-probe.sh`) measured:

| leg | requested | answered | shape |
|---|---|---|---|
| one real person row | 1 | 1 | `objectMetadataId` verbatim, `recordId` a string, `canUpdate/canDelete/canSoftDelete/canRead` all `true` |
| mixed (1 real + 5 synthetic uuid4) | 6 | 6 | real `true/true/true`, the five fakes `false/false/false` |
| interleaved (2 objects) | 3 | 3 | each entry carries its own object id |
| one fake | 1 | 1 | `false` **with the row present** - the refusal shape rule 6 asks for |
| empty request | 0 | 0 | - |

Requirements 1-6 therefore hold on the port as it stands, and 7 holds by construction (`canSoftDelete` is its own
field, never folded). The one deviation from the doc's implied contract is **ordering**: `graphql.rs:4091` sorts
`targets_in_order` by object rank, so a `[company, person, company]` request answers `[company, company, person]`.
The consumer keys entries into a map (`record_merge.rs:344-359`), so its gate is order-independent and nothing re-opens.

Residual gaps worth naming: the parity workspace holds **1** person row and **0** company rows, so the real-row legs
are single-record; and a non-UUID `recordId` is refused with HTTP 400 before the resolver runs (the contract's error
frame, unchanged).

`live|rls-behaviour|setup-refused` -> **PR-122** is now written into `permission-row-ids.json` (the live re-measure ran
`--check`, which assigns ids without persisting them: `PR_IDS … persisted=False`). Claiming it here stops the batch's
next live pass handing 122 to a different key - or, given the two-emitter hazard above, to a different lane.

## 15:05Z - the coordinator's "PR-88 is a fail-open bug": the batch's own stamp says otherwise

BM042's live stamp (`/tmp/measure-ledger-bm042.log:150`) reads
`PR_RLS legs=5 live=1/3 marked=2/2 denied=200(-) control=3 narrow=3/3 restore=1/1 rule_sql=0 pred_sql=0 … echo=None
verdicts=deny:FAIL control:FAIL narrow:FAIL restore:PASS`. `rule_sql=0 pred_sql=0` are SQL censuses of
`core."rowLevelPermissionRule"` / `core."rowLevelPermissionPredicate"` for the leg's workspace, taken after both
`add_rule` calls: **no rule and no predicate ever existed**. So `control=3` is not "an unmatched predicate served
everything", it is the unfiltered baseline. The reason is in the same published block one row down (PR-90): the
mutation was refused with `Cannot query field "predicates" on type "RowLevelPermissionRule".`, and that selection is
still what the batch's emitter sends - `measure-batch-ledger.sh:89` sets `ROW_DIR=rust/parity/coverage-census-2026-12-05`
and `:172` runs that copy, whose `add_rule` (main tip `:1506-1507`) asks for `predicates{ id operand value }`. The
lane copy is fixed; the census copy is not, and main now has **0** `| PR-` rows in the census ledger file, so that
emitter is a writer with no region left to write. Full handover:
`rust/parity/permissions/2026-12-06/bm042-pr88-instrument-defect.md`.

### The engine is fail-closed, and the pin proves it with teeth

Read-path doors, all on this lane tip (`origin/main` folded, merged as `9e62292c` + `1a299f98`-era tree):
`rls.rs:361-363` absent permission payload -> no filter (the loader's contract, the only widening door);
`:368-369` operation allowed -> no filter; `:371-373` rules empty -> `unsatisfiable_filter()`; `:457-491` rule ->
`combine_compiled_filters(And, …)`, and `:822-825` an empty vector -> `unsatisfiable_filter()`; `:561-567`,
`:579-581`, `:599-601` hop-disabled / null member value / empty array -> `unsatisfiable_filter()`; `:1282-1290`
`unsatisfiable_filter()` is a literal `FALSE` AND-clause with zero params.

New pin `query::runner::rls::tests::a_row_level_rule_can_only_narrow_never_widen` (three arms, DB-free - the pool is
`connect_lazy`, nothing acquires a connection, so it is safe beside a live harness):
1. an `IS` predicate carrying `PR-LEG-NO-SUCH-VALUE` still renders the `"title"` comparison and binds that value -
   the predicate is not dropped;
2. a rule with an empty predicate list renders exactly `(FALSE)` with zero params - absence denies;
3. a predicate naming an unknown field returns `RunnerError::Code { code: "RECORD_PERMISSION_QUERY_INVALID", …
   "Field metadata not found…" }` rather than serving rows.

Verdicts (`/tmp/pr88-pin.log`, `/tmp/pr88-flip.log`, `/tmp/pr88-restore.log`; flip log tracked as
`rls-narrow-flip.log`): base `test result: ok. 1 passed; 0 failed`; with `compile_rule`'s empty case rewritten to a
trivially-true `1 = 1`, `FLIP_RC=101` - `18 passed; 1 failed`, and the single FAILED leg is this pin, panicking at
`rls.rs:2888` (arm 2). So the pin is the exact witness for the alleged defect: if the engine ever did treat an
unmatched/empty predicate as allow-all, this leg goes red, and no sibling leg was disturbed by the flip. Restore
came back `+116/-0` only (the test itself), `1 = 1` count 0.

### Live re-measure on the merged build

Armed as `rust/parity/permissions/2026-12-06/dt-pr88-live-when-clear.sh` (port 3114, heartbeats to
`/tmp/dt-pr88-live.log`, refuses to run while `/tmp/nudge-harness-live` or any `gate-batch`/`test-workspace`/
`measure-batch-ledger`/canonical `nudge_server` process is alive). A canonical leg was live at 22:0x local, so PR-88's
state on today's code is not yet re-measured - this lane's last live reading remains
`setup_landed=True … rule_sql=1 pred_sql=1 verdicts=deny:PASS control:PASS narrow:PASS restore:PASS` with
`served=0 of live=3` on the no-match leg.

## 15:05Z → 21:52Z local - the window cleared, and PR-88 reads CLOSED on the merged build

The waiter fired at `14:46:21 CLEAR polls=9` and the pass ran clean (`pr88-live-merged.log`):
`PR_TALLY rows=120 CLOSED=112 OPEN=5 OPEN-PLANE=0 CEILING=2`, `GRAMMAR_RC=0` with `bad_state=0 bad_cells=0 dups=0`,
`swept_persons=0 swept_perm=0 swept_rules=0` (the leg left the fixture as it found it). The decisive stamps are
`perm_write=http=200 rows=1 rule_write=http=200 rules=1 setup_landed=True rule_sql=1 pred_sql=1` - the writes landed,
which BM042's run could not say - and then `control=0`: a rule pointed at a value no row carries serves nothing.
`verdicts=deny:PASS control:PASS narrow:PASS restore:PASS`, `denied=403(PERMISSION_DENIED)`. PR-86, PR-87, PR-88,
PR-90 and PR-122 all read CLOSED from this one pass, so the batch's
`PR_REGRESSION PR-88: ledger CLOSED -> measured OPEN` is retired as an instrument defect, not a product regression.

### The snapshot-path pin the coordinator's third message asked for

Their citations were accurate - `row_level_rule_filter` (`rls.rs:903`), `row_level_group_filter` (`:938`),
`row_level_predicate_filter` (`:989`) really do return `None` for what cannot be expressed - but `None` is a caller
contract, not a filter: the family has exactly one caller, `events/record.rs:310`, which composes it with
`.is_some_and(...)`, so an unevaluable rule admits nothing, and the `?` at `:915`/`:928` means a partial (weakened)
filter is never returned. `record_read_access` denies on its own at `:344-346` and `:355-357`.

So the change is a pin, not a rewrite: `events::record::tests::a_row_level_rule_that_cannot_be_evaluated_admits_no_record_event`
(three unevaluable shapes + an `IS "Engineer"` control). Green as written (`rls-snapshot-pin.log`,
`test result: ok. 1 passed; 0 failed`), and it bites when given the semantics the coordinator read:
rewriting `0 => None` → `0 => Some(json!({}))` makes `snapshot.rs:156` treat the empty filter as "matches every live
row", `FLIP_RC=101`, one FAILED leg, panic at `events/record.rs:1048` reading `bare received an event`, restore green
(`RESTORE_RC=0`, rls.rs clean in `git status`). `rls-snapshot-flip.log`.

One trap worth recording: the anchor `match filters.len() { 0 => None, 1 => filters.pop(),` appears TWICE on this tip,
so the first flip attempt measured `FLIP_ANCHOR_HITS=2` and refused (`exit 9`) instead of editing both functions.

### The leg can now ask in every run

`live_legs()` no longer trusts the token it is handed: `_ensure_live_token()` probes it with a countable `__schema`
request, mints its own through `rust/tools/mint-port-token.py` when the probe names nothing, re-probes, and prints
`PR_LIVE_TOKEN initial=… minted=… reused=… reask=… why=<precondition>` on every run. The batch's existing marker grep
(`measure-batch-ledger.sh:175`) already collects that prefix, so no tool edit is needed. Branch proof in
`leg-token-proof.log`: alive token reuses (`reused=299/162`), a bad-signature token re-mints and re-asks
(`initial=dead minted=yes reask=299/162`), a missing file mints, and the two cannot-ask branches name the reason
(`workspace id not found`, `Connection refused`) while returning the caller's own path so the rows fall to CEILING.
The port token is NOT `mint-reference-token.py`'s job - that tool signs into the reference; the port's own resolves the
workspace id from the parity database.

### A fmt hazard the pushed pin carried

`cargo fmt -p nudge-server -- --check` on this tip came back `FMT_RC=1` for the `99be5fb2` pin: rustfmt collapses the
`assert!(message.contains("Field metadata not found"), "{message}")` I wrote across four lines. A gate runs
`cargo fmt --all --check` as its first leg, so that commit would have died before any test ran. Fixed in this commit;
the same check now reads `CHECK_RC=0`, and only `events/record.rs` + `rls.rs` moved.

### Still the coordinator's call (one line, in their file)

`measure-batch-ledger.sh:89` sets a single `ROW_DIR=rust/parity/coverage-census-2026-12-05` and every family resolves
under it, including `:172` and the `"PR:permissions:emit-permission-rows.py"` spec at `:193`. Since `9ce8a789` moved
the PR rows into this lane's region, the census copy is an emitter with no region to write - so a batch keeps running
the copy without `setup_landed` and without the token probe. Either point the PR spec at `rust/parity/permissions/`, or
tell me to port the three edits into the census copy and I will.

## 22:05Z local - the tip is on the remote and contains main; the published PR tier reads 8 non-closed

The supervisor reported `origin/feature/permissions-parity - not something we can merge`, which was true of no state
this lane saw: `git ls-remote --heads origin feature/permissions-parity` returned `19cc5d9a` before the merge and
`f2d6f753` after it. `f2d6f753` is `19cc5d9a` plus `git merge origin/main`, and it CONTAINS main (`BEHIND=0`,
`merge-base --is-ancestor origin/main HEAD` = yes, `AHEAD_MAIN=2`), so the fold step can resolve the ref. The merge
brought no `.rs` change against my first parent (`git diff --name-only HEAD^1 HEAD -- '*.rs'` is empty): main's
`4ad57990` rustfmt collapsed the same `assert!` my commit did, so both sides converged on identical text and there
was no region to keep. `merge-tree` vs `origin/main`: rc 0, 0 CONFLICT.

Re-ran the row-level legs on the merged tree: 6 legs matched the `row_level` filter and `MERGED_RC=101`, but the one
FAILED leg is NOT this lane's - `permissions::access_group::db_tests::relation_filters_fold_the_target_objects_row_level_permissions`
panicked at `access_group.rs:3309` with `access group database tests require the isolated workspace test database:
NotPresent`. That leg panics instead of skipping when `NUDGE_TEST_DATABASE_URL` is unset, and this lane unsets it on
purpose (a lane must not touch `nudge_workspace_test` while a canonical leg is live), so the red is an environment
reading, not a code verdict. That panic is deliberate - a db_test that silently skipped without its database would
turn a gate leg into a false green - so this lane leaves it and simply refuses to read an env-stripped filtered
`--lib` run as a verdict on that leg. My legs came back ok: the rls SQL pin, the events snapshot pin, the `webhook::dispatch`
row-level leg, and both `workflow::dispatcher` legs (those two return immediately without the env - `dispatcher.rs:1789`).

What the published ledger says on this tip - measured, not inherited from the brief:

```
rust/UI_PARITY.md  PR_ROWS=120  CLOSED=112 OPEN=5 OPEN-WORDING=1 CEILING=2
rust/UI_PARITY.md  ALL_ROWS=410 CLOSED=259 CEILING=32 open-family=119
census ledger-rows.md PR_ROWS=0   (9ce8a789 moved the region; the census emitter has nothing left to write)
PR-88 row: | PR-88 | CLOSED | a rule matching no row serves nothing, ...
```

So the "39 PR open rows" the coordinator is working against is a pre-fold figure: the PR tier is 120 rows with 8
non-closed, and PR-88's CLOSED is already in the published file. `check-ledger-grammar.py` on the merged tree reports
`violations=0 files=2`, and the lane region reads `inside_rows=120 bad_state=0 bad_cells=0 dups=0`.

## 22:30Z local - BM064's two clippy errors: they were this lane's, and they are already gone

`/tmp/gate-BM064-clippy.log` (mtime 20:54) names `query/entry/graphql.rs:504` (`redundant closure`) and
`metadata/api/graphql.rs:2364-2366` (`E0277: serde_json::Value == Vec<({integer}, usize)>`). Both line numbers exist on
the snapshot the coordinator pushed at 20:40:

```
git grep -c '\.map(|spec| spec_name(spec))' 6d13c201 -- .../query/entry/graphql.rs   = 1
git grep -c 'vec!\[(1, "query Q'           6d13c201 -- .../metadata/api/graphql.rs   = 1
```

and both are removed by this lane's `898956949` (21:10, "Widen the core variable-type universe…"), which touches
exactly those two files and is an ancestor of BOTH `HEAD` and `origin/main`. On the current tip:

- `metadata/api/graphql.rs:2366` reads `json!([{ "line": 1, "column": "query Q($x: ".chars().count() + 1 }])` - the
  same shape as its sibling at `:2088`, so the assertion compares `Value` with `Value`. The expectation was the wrong
  type, never the production code;
- the `.map(|spec| spec_name(spec))` site no longer exists (the function it lived in was deleted by the
  `CORE_VARIABLE_TYPE_NAMES` work). The five remaining `spec_name(spec)` uses are inside comparison closures
  (`== name`, `!= "Query"`), which is not the `redundant_closure` shape.

Gate legs run on this tip with the lane's own target dir (`CLIPPY_RC=0`, 0 error, 0 warning, `Finished dev profile in
1m 45s`; `FMT_RC=0` for `cargo fmt --all --check`). The fold was also checked rather than asserted:
`git merge-tree --write-tree origin/main HEAD` = `1dc860bd`, rc 0, and grepping THAT tree gives
`redundant=0 tuple=0`. `HEAD..origin/main` is empty, so there was nothing to merge and no force-push was possible or
needed: the remote tip is `131d1557` and it contains main.

Attribution worth keeping for the batch: the same two strings still exist on `origin/feature/meta-converge-2`
(`:504`, `:2366`) and `origin/feature/coverage-census`, because those branches are 78 and 66 commits behind main and
neither contains `898956949`. A batch that folds one of THOSE tips without first merging main reproduces both errors
on a tree where they were already fixed.
