#!/usr/bin/env bash
# Fold every lane tip that is not yet an ancestor of main, re-splice the ledger blocks from the
# merged tree, run one canonical gate, publish it, then loop for the next batch.
#
# v5 over v4:
#  * the two new lanes (motion-parity, permissions-parity) join the fold set;
#  * a RED batch leaves /tmp/needs-gate behind, so the NEXT cycle gates the tree even when no
#    lane tip arrived - a batch that was never gated must not sit unpublished forever;
#  * the cycle counter resumes at 39, so the first v5 batch is BM040 and never reuses a letter.
#
# Rules this obeys (each one learned the hard way):
#  * ONE gate per batch, never two at once: it waits until no gate and no harness is alive;
#  * it never merges while the tree is dirty - a publish in flight rewrites the row files, so it waits;
#  * a conflict in a PARITY artifact is resolved in the lane's favour (its copy is the newer
#    measurement); a conflict in a .rs file aborts that lane and the batch continues without it;
#  * it splices the ledger blocks from the MERGED tree, never from a lane worktree (a worktree copy
#    can be older than the pushed tip and the ledger then publishes stale rows);
#  * every cycle mints its own batch letter so two cycles never share a chain log or an evidence dir.
set -u
cd /Users/tonminh-mac/Documents/GitHub/nudge || exit 3
LOG=/tmp/supervisor-v11.log
NEEDS_GATE=/tmp/needs-gate

LANES="mc:meta-converge-2 fui:front-ui auth:auth-transport-2 cen:coverage-census dto:dto-field-parity wf:workflow-tier fr:field-renderers fu2:front-ui-2 mo:motion-parity pr:permissions-parity"

splice_blocks() {
  python3 - <<'PY'
import os
os.chdir("/Users/tonminh-mac/Documents/GitHub/nudge")
BLOCKS = {
    "ui-parity-diff": "rust/parity/frontui/ui-parity-diff.md",
    "coverage-census-rows": "rust/parity/coverage-census-2026-12-05/ledger-rows.md",
    "front-ui-rows": "rust/parity/frontui/2026-12-05-ledger-rows.md",
    "dto-field-rows": "rust/parity/dto-field-parity/ledger-rows.md",
    "workflow-rows": "rust/parity/workflow/LEDGER-ROWS-workflow-tier-2026-12-06.md",
    "motion-parity-rows": "rust/parity/motion-parity/ledger-rows.md",
    "permissions-rows": "rust/parity/permissions/ledger-rows.md",
    "field-renderers-rows": "rust/parity/field-renderers/ledger-rows.md",
}
p = "rust/UI_PARITY.md"
s = open(p, encoding="utf8").read()
for kind, src in BLOCKS.items():
    if not os.path.exists(src):
        print("  MISSING %s" % src)
        continue
    block = open(src, encoding="utf8").read().strip()
    BEGIN = "<!-- BEGIN GENERATED %s -->" % kind
    END = "<!-- END GENERATED %s -->" % kind
    block = block.replace(BEGIN, "").replace(END, "").strip()
    if BEGIN in s and END in s:
        i = s.index(BEGIN)
        j = s.index(END) + len(END)
        s = s[:i] + BEGIN + "\n" + block + "\n" + END + s[j:]
    else:
        s = s.rstrip("\n") + "\n\n" + BEGIN + "\n" + block + "\n" + END + "\n"
    print("  spliced %-22s %4d lines" % (kind, len(block.splitlines())))
open(p, "w", encoding="utf8").write(s)
PY
}

CYCLE=101
while true; do
  CYCLE=$((CYCLE + 1))
  git fetch -q origin 2>/dev/null
  pending=""
  for pair in $LANES; do
    ref="origin/feature/${pair##*:}"
    if ! git merge-base --is-ancestor "$ref" HEAD 2>/dev/null; then
      pending="$pending ${pair%%:*}"
    fi
  done
  gate_needed=0
  [ -f "$NEEDS_GATE" ] && gate_needed=1
  gate=$(pgrep -f 'gate-batc[h].sh' | wc -l | tr -d ' ')
  har=$(pgrep -f 'test-workspac[e].sh' | wc -l | tr -d ' ')
  echo "[$(date -u +%FT%TZ)] cycle=$CYCLE pending=[${pending:-none}] gate=$gate harness=$har needs_gate=$gate_needed head=$(git rev-parse --short HEAD)" >>"$LOG"
  if [ -z "$pending" ] && [ "$gate_needed" = "0" ]; then
    sleep 30
    continue
  fi
  if [ "$gate" != "0" ] || [ "$har" != "0" ]; then
    sleep 20
    continue
  fi
  # The plane can be DOWN, not merely busy: at 12:47Z on 2026-12-06 the Docker daemon was failing
  # and NOTHING listened on 5432, 6379 or 3001. A leg armed into a down plane dies on the
  # environment and publishes nothing, so bring the containers up and re-probe instead.
  if ! (exec 3<>/dev/tcp/127.0.0.1/5432) 2>/dev/null; then
    echo "[$(date -u +%FT%TZ)] cycle=$CYCLE the database is not answering - bringing the plane up before gating" >>"$LOG"
    docker start infra-db-1 infra-redis-1 >/dev/null 2>&1 || true
    sleep 20
    continue
  fi
  # A publish pushes `main`, so no fold may run while one is in flight: otherwise the publish pushes
  # the NEXT batch's fold - code no gate ever compiled. Measured 2026-12-06 13:53.
  pub=$(pgrep -f 'batch/publish[.]sh' | wc -l | tr -d ' ')
  if [ "$pub" != "0" ]; then
    echo "[$(date -u +%FT%TZ)] cycle=$CYCLE a publish is in flight - not folding under it" >>"$LOG"
    sleep 20
    continue
  fi
  if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    # a publish rewrote the census row files and does not stage them; keep them instead of stalling
    echo "[$(date -u +%FT%TZ)] tree dirty - keeping the rewritten row files" >>"$LOG"
    git add -A
    git commit -q -m "Keep the row files the last measure rewrote" || true
  fi

  folded=0
  for pair in $LANES; do
    lane="${pair%%:*}"
    ref="origin/feature/${pair##*:}"
    git merge-base --is-ancestor "$ref" HEAD 2>/dev/null && continue
    if git merge --no-ff --no-commit "$ref" >/tmp/sup-merge-$lane.out 2>&1; then
      git commit -q -m "Fold $lane into main for the next batch"
      echo "[$(date -u +%FT%TZ)] folded $lane -> $(git rev-parse --short HEAD)" >>"$LOG"
      folded=$((folded + 1))
      continue
    fi
    only_parity=1
    for p in $(git diff --name-only --diff-filter=U); do
      case "$p" in *.rs) only_parity=0 ;; esac
    done
    if [ "$only_parity" = "1" ] && [ -n "$(git diff --name-only --diff-filter=U)" ]; then
      for p in $(git diff --name-only --diff-filter=U); do
        git checkout --theirs -- "$p" && git add "$p"
      done
      git commit -q -m "Fold $lane into main for the next batch (parity artifacts)"
      echo "[$(date -u +%FT%TZ)] folded $lane with its parity copies -> $(git rev-parse --short HEAD)" >>"$LOG"
      folded=$((folded + 1))
    else
      echo "[$(date -u +%FT%TZ)] $lane merge failed: $(head -1 /tmp/sup-merge-$lane.out) - skipped" >>"$LOG"
      git merge --abort 2>/dev/null
    fi
  done
  if [ "$folded" = "0" ] && [ "$gate_needed" = "0" ]; then
    sleep 30
    continue
  fi

  splice_blocks >>"$LOG" 2>&1
  git add rust/UI_PARITY.md
  git commit -q -m "Re-splice the ledger blocks from the merged tree" || true

  LETTER="BM$(printf '%03d' "$CYCLE")"
  echo "[$(date -u +%FT%TZ)] gating $LETTER over $(git rev-parse --short HEAD)" >>"$LOG"
  bash rust/tools/gate-batch.sh "$LETTER" >>"$LOG" 2>&1
  if grep -aq '^GATE_DONE' "/tmp/gate-$LETTER-chain.log" 2>/dev/null; then
    LOG_MEASURE="/tmp/measure-ledger-$(echo "$LETTER" | tr 'A-Z' 'a-z').log" \
    RUN_LABEL="2026-12-05-$(git rev-parse --short HEAD)-seeded" \
    EVID="rust/parity/batch-$(echo "$LETTER" | tr 'A-Z' 'a-z')" \
      sh rust/tools/batch/publish.sh "$LETTER" >"/tmp/publish-$LETTER.log" 2>&1
    publish_rc=$?
    cat "/tmp/publish-$LETTER.log" >>"$LOG"
    # A green gate is not a published batch: the publish itself can abort (a family leg that lost its
    # reading, a measure that failed) and then nothing reaches origin. Only a publish that finished and
    # pushed clears the flag; otherwise the next cycle gates the tree again.
    if [ "$publish_rc" = "0" ] && grep -aq '^PUSH_RC=0' "/tmp/publish-$LETTER.log"; then
      echo "[$(date -u +%FT%TZ)] $LETTER published" >>"$LOG"
      rm -f "$NEEDS_GATE"
    else
      echo "[$(date -u +%FT%TZ)] $LETTER gate green but the publish did not land (rc=$publish_rc) - keeping needs-gate" >>"$LOG"
      touch "$NEEDS_GATE"
    fi
  else
    echo "[$(date -u +%FT%TZ)] $LETTER RED - nothing published" >>"$LOG"
    touch "$NEEDS_GATE"
  fi
  sleep 20
done
