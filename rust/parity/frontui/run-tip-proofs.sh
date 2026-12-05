#!/bin/sh
# Proves the pins this lane cites are green ON THE TIP, not on an earlier commit. Low footprint by design:
# -j 1 and this lane's own CARGO_TARGET_DIR, so a concurrent canonical gate is never disturbed. Every leg
# is stamped with its own rc and the log keeps its own `test result:` lines, because a leg that never
# compiled reports a fake green.
set -u
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
export CARGO_TARGET_DIR=/tmp/nudge-target-front-ui
cd "$REPO/rust"
LOG=/tmp/fui-tip-prove
: > "$LOG.txt"

echo "TIP=$(git rev-parse HEAD)" | tee -a "$LOG.txt"
echo "USABLE_BEFORE=$(vm_stat | awk '/Pages free/{f=$3} /Pages inactive/{i=$3} /Pages speculative/{s=$3} END{gsub(/\./,"",f);gsub(/\./,"",i);gsub(/\./,"",s); printf "%.1f",(f+i+s)*16384/1073741824}')" | tee -a "$LOG.txt"
echo "GATE_LIVE test-workspace=$(pgrep -f 'test-workspac[e].sh' | wc -l) gate-batch=$(pgrep -f 'gate-batc[h].sh' | wc -l) cargo=$(pgrep -x cargo | wc -l) rustc=$(pgrep -x rustc | wc -l)" | tee -a "$LOG.txt"

sh -c 'cargo fmt --all --check' > "$LOG-fmt.log" 2>&1
echo "FMT_RC=$?" | tee -a "$LOG.txt"

for CRATE in front-core front-ui front-app; do
  sh -c "cargo test -j 1 -p nudge-$CRATE --lib" > "$LOG-$CRATE.log" 2>&1
  RC=$?
  RUN=$(grep -c "^running " "$LOG-$CRATE.log")
  RES=$(grep -c "^test result:" "$LOG-$CRATE.log")
  PASS=$(grep "^test result:" "$LOG-$CRATE.log" | grep -oE "[0-9]+ passed" | awk -F' ' '{s+=$1} END{print s+0}')
  FAIL=$(grep -c "FAILED" "$LOG-$CRATE.log")
  echo "TEST[$CRATE] rc=$RC running=$RUN results=$RES passed=$PASS failed_lines=$FAIL" | tee -a "$LOG.txt"
done

echo "PIN_CENSUS" | tee -a "$LOG.txt"
for PIN in \
  "the_command_menu_carries_no_listbox_or_option_roles" \
  "the_caret_draws_in_the_reference_primary_font_colour" \
  "the_toast_layer_carries_the_reference_stack_and_icon_layout" \
  "a_created_by_cell_keeps_a_whitespace_only_actor_name_raw" \
  "a_whitespace_only_actor_name_falls_to_the_dash_like_an_absent_one"
do
  HIT=$(grep -rl "fn $PIN" crates/front-app/src crates/front-ui/src crates/front-core/src 2>/dev/null | head -1)
  RAN=$(grep -c "$PIN" "$LOG-front-app.log" "$LOG-front-ui.log" "$LOG-front-core.log" 2>/dev/null | awk -F: '{s+=$2} END{print s+0}')
  echo "  $PIN decl=${HIT:-NONE} mentioned_in_logs=$RAN" | tee -a "$LOG.txt"
done
echo "ALL_DONE" | tee -a "$LOG.txt"
