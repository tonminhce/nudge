#!/bin/sh
set -u
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport || exit 1
BASE=6becd47c
git grep -n -I -e '/auth/me' "$BASE" -- rust/crates rust/tools rust/parity \
  | sed "s|^$BASE:||" > /tmp/me-census/before.txt
grep -rn --include='*.rs' --include='*.py' --include='*.sh' --include='*.ts' --include='*.js' \
     --include='*.mjs' --include='*.html' -I '/auth/me' rust/crates rust/tools rust/parity \
  > /tmp/me-census/after.txt
for side in before after; do
  echo "=== $side ==="
  echo "total_lines=$(grep -c . /tmp/me-census/$side.txt)"
  echo "by_ext:"
  cut -d: -f1 /tmp/me-census/$side.txt | sed 's/.*\.//' | sort | uniq -c | sort -rn
  echo "by_file:"
  cut -d: -f1 /tmp/me-census/$side.txt | sort | uniq -c | sort -rn
  echo "source_only (.rs/.py/.sh/.ts/.js/.mjs/.html — what the differ walk sees):"
  grep -E '\.(rs|py|sh|ts|js|mjs|html):[0-9]+:' /tmp/me-census/$side.txt | wc -l | tr -d ' '
done
echo "=== rust/tools + rust/crates only (real callers) ==="
echo "before:"; grep -E '^rust/(tools|crates)/' /tmp/me-census/before.txt | grep -c .
echo "after:";  grep -E '^rust/(tools|crates)/' /tmp/me-census/after.txt  | grep -c .
grep -E '^rust/(tools|crates)/' /tmp/me-census/after.txt
echo "CENSUS2_DONE"
