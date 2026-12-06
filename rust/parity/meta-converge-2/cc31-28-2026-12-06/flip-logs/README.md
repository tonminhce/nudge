# flip logs - CC-31 union order and CC-28 spec meta

Each `.log` holds the verdict-bearing lines (`test result:`, `panicked at`, `assertion`, `error`) from the
run quoted in `../../CENSUS.md` sections (aa) and (bb). A flip counts only when it reports
`0 passed; 1 failed` with every other test `filtered out`: one test, so no other leg can be the reason
for the red, and the `panicked at` line names which assert decided it.

`panic at` lines are as logged, i.e. on the FLIPPED tree. Where an edit inserts lines above the tests
module (the D leg adds to `union_member_types`, the CC-28 legs edit `META_TYPES`) the same assert sits at a
lower number on the committed tree: `:19532` is the `assert_eq!(served, *declared)` ordering leg,
`:19538` the `assert_ne!(*declared, alphabetical)` expectation leg, `:19370` the registry-order leg.

| file | leg | result |
| --- | --- | --- |
| `cc31-order-base-a.log` | snapshot restored, suite 1 | 2 passed; 0 failed; 2769 filtered out | panic at - |
| `cc31-order-possible-types.log` | swap the first two PageLayoutWidgetPosition member blocks | 0 passed; 1 failed - equality leg, PageLayoutWidgetPosition | panic at 19532:13 |
| `cc31-order-possible-types-2.log` | swap the two CommandMenuItemPayload blocks, read by the answer-side pin | 0 passed; 1 failed - equality leg, CommandMenuItemPayload | panic at 19532:13 |
| `cc31-order-registry-names.log` | same swap, read by the registry-order pin | 0 passed; 1 failed at the registry assert | panic at 19370:9 |
| `cc31-anti-sort-D.log` | names.sort_unstable() added inside union_member_types | 0 passed; 1 failed on the EQUALITY message, not the anti-sort one - see the vacuity note | panic at 19536:13 |
| `cc31-order-base-b.log` | snapshot restored, suite 2 | 2 passed; 0 failed | panic at - |
| `cc31-order-precompile-gate.log` | cargo test --no-run before any flip, so a compile error cannot read as a bite | rc=0 | panic at - |
| `cc31-anti-sort-D-rerun.log` | as D, re-run after the leg was rewritten | 0 passed; 1 failed on the equality message | panic at 19536:13 |
| `cc31-expectation-alphabetized-E.log` | registry block AND expectation alphabetized together, so served == declared holds | 0 passed; 1 failed on `left != right` on the expectation leg only - the leg that decides ordering | panic at 19538:13 |
| `cc28-g1.log` | a spec-meta name removed from the per-type resolution list | 0 passed; 1 failed; 2770 filtered out | panic at 19586:13 |
| `cc28-g2.log` | a field dropped from an authored spec-meta field list | 0 passed; 1 failed; 2770 filtered out | panic at 19598:36 |
| `cc28-g3.log` | an authored spec-meta field list put in a different order | 0 passed; 1 failed; 2770 filtered out | panic at 19598:13 |
| `cc28-base.log` | snapshot restored | 1 passed; 0 failed | panic at - |
| `cc31-module-run.log` | no product edit - module scope run | 123 passed; 0 failed; 2648 filtered out | panic at - |
| `clippy.log` | no product edit - clippy -D warnings over the crate | rc=0, 0 error lines | panic at - |

The point of the set: legs a-d and D all bite the EQUALITY leg, and leg E - registry and expectation
alphabetized together, which makes `served == declared` true again - is the only leg the expectation
inequality can bite. That pairing is what shows the ordering is actually asserted rather than implied, and
it is the shape of the vacuous leg I first wrote (an inequality over the served answer, implied by the
equality two lines above it, which can never fire).

## drivers

- `suite-1-order-flips.sh` - the three order swaps (legs a-c) plus the in-function sort (D).
- `suite-2-anti-sort-and-expectation.sh` - D re-run and the registry+expectation alphabetization (E), behind a `PRECOMPILE|rc=0` gate.

Each driver snapshots `selection.rs`, applies one edit, runs the filtered `cargo test`, and restores with
`restored_same=$(cmp -s ...)` - `same=yes` in the census text means the restore byte-matched the snapshot.
Only suite 2 carries the `PRECOMPILE|rc=0` gate and the `ran=<n>` marker; suite 1 predates them, which is
why its legs are read from the `test result:` line alone.
