#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
L=/tmp/rd/bx-check.log
: > "$L"
say() { echo "$@" >> "$L"; }

say "=== disk ==="
df -k / | awk 'NR==2{print "avail_KiB=" $4}' >> "$L"
say "=== git (my worktree) ==="
git -C "$WT" rev-parse --short HEAD >> "$L" 2>&1
git -C "$WT" status --porcelain | wc -l >> "$L" 2>&1
say "--- babc01ee present? ---"
git -C "$WT" cat-file -t babc01ee >> "$L" 2>&1
git -C "$WT" log -1 --format='%h %ad %s' --date=iso-strict babc01ee >> "$L" 2>&1
say "--- my tip ancestor of babc01ee? ---"
git -C "$WT" merge-base --is-ancestor 02475407 babc01ee
say "ANCESTOR_RC=$?"
say "--- rev-list babc01ee..HEAD (commits I have that main lacks) ---"
git -C "$WT" rev-list --count babc01ee..HEAD >> "$L" 2>&1
say "--- rev-list HEAD..babc01ee (main-only commits I lack) ---"
git -C "$WT" rev-list --count HEAD..babc01ee >> "$L" 2>&1
git -C "$WT" rev-parse --abbrev-ref HEAD >> "$L" 2>&1
say "=== ls-remote origin ==="
git -C "$WT" ls-remote origin refs/heads/main refs/heads/feature/rest-dispatch >> "$L" 2>&1
say "=== gate pid 12168 ==="
ps -o pid=,lstart=,command= -p 12168 >> "$L" 2>&1
say "=== reference :3001 ==="
say "REF_HTTP=$(curl -s -o /dev/null -w '%{http_code}' --max-time 3 http://127.0.0.1:3001/healthz) curl_rc=$?"
say "=== docker sock ==="
say "DOCKER_PING=$(curl -s -o /dev/null -w '%{http_code}' --max-time 3 --unix-socket /var/run/docker.sock http://localhost/_ping)"
say "=== listeners ==="
for p in 3021 3027 3040 3093; do
  n=$(lsof -nP -iTCP:"$p" -sTCP:LISTEN 2>/dev/null | wc -l | tr -d ' ')
  say "LISTEN_$p=$n"
done
say "=== differ delta between my tip and batch X tip ==="
git -C "$WT" diff --numstat 02475407 babc01ee -- rust/tools/api-surface-diff.py >> "$L" 2>&1
git -C "$WT" diff --numstat 02475407 babc01ee -- rust/crates/server/src/routes/mod.rs rust/crates/server/src/query/entry/rest.rs >> "$L" 2>&1
say "CHECK_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
