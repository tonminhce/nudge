#!/bin/bash
# Reclaim build-cache disk without touching a live build.
#
# A lane's build cache is only removed when all three hold:
#   (a) the lane's branch is folded into HEAD (merge-base --is-ancestor)
#   (b) no process holds the directory (lsof +D <dir> is empty)
#   (c) nothing was written into it in the last 180 minutes
#
# `rust/target` belongs to the canonical gate: only its incremental directory is
# pruned, and only when no cargo or rustc process is alive.
#
# Usage: bash rust/tools/reclaim-build-cache.sh [--dry-run] [--worktrees]
set -u
repo_root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$repo_root" || exit 1

dry_run=0
remove_worktrees=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) dry_run=1 ;;
    --worktrees) remove_worktrees=1 ;;
    *) printf 'unknown option %s\n' "$arg" >&2; exit 2 ;;
  esac
done

avail() { df -k /Users | tail -1 | awk '{print $4}'; }
before=$(avail)
printf 'BEFORE_AVAIL_KIB=%s\n' "$before"

git worktree list --porcelain | awk '
  /^worktree / { path = substr($0, 10) }
  /^branch /  { branch = substr($0, 8); print path " " branch }
' | while read -r path branch; do
  [ -n "${branch:-}" ] || continue
  case "$branch" in refs/heads/feature/*) ;; *) continue ;; esac
  lane="${branch#refs/heads/feature/}"
  [ "$lane" = "auth-transport-2" ] && lane="auth-transport"
  dir="/tmp/nudge-target-$lane"
  [ -d "$dir" ] || continue
  git merge-base --is-ancestor "$branch" HEAD 2>/dev/null || { printf 'KEPT %s branch=%s not-folded\n' "$dir" "$lane"; continue; }
  holders=$(lsof +D "$dir" 2>/dev/null | wc -l | tr -d ' ')
  recent=$(find "$dir" -type f -mmin -180 2>/dev/null | wc -l | tr -d ' ')
  if [ "$holders" != "0" ] || [ "$recent" != "0" ]; then
    printf 'KEPT %s branch=%s holders=%s recent=%s\n' "$dir" "$lane" "$holders" "$recent"
    continue
  fi
  size=$(du -sh "$dir" 2>/dev/null | awk '{print $1}')
  if [ "$dry_run" = "1" ]; then
    printf 'WOULD_DELETE %s (%s) branch=%s\n' "$dir" "$size" "$lane"
    continue
  fi
  rm -rf "$dir"
  printf 'DELETED %s (%s) branch=%s\n' "$dir" "$size" "$lane"
  if [ "$remove_worktrees" = "1" ] && [ -d "$path" ]; then
    git worktree remove "$path" 2>/dev/null && printf 'REMOVED_WORKTREE %s\n' "$path"
    git branch -d "$branch" 2>/dev/null && printf 'DELETED_BRANCH %s\n' "$branch"
  fi
done

# A lane that redirects a command's output to a file in /tmp can fill the volume on its own: three
# such scratch files held 28 GiB while the gate had 6 GiB free. A scratch file nobody holds is
# truncated rather than deleted, so a command that still has the path open keeps working.
for scratch in /tmp/*.txt /tmp/*.log /tmp/*.out /tmp/*.csv; do
  [ -f "$scratch" ] || continue
  size_kib=$(du -k "$scratch" 2>/dev/null | cut -f1)
  [ -n "$size_kib" ] || continue
  [ "$size_kib" -gt 524288 ] || continue
  holders=$(lsof "$scratch" 2>/dev/null | wc -l | tr -d ' ')
  [ "$holders" = "0" ] || continue
  : >"$scratch" 2>/dev/null && printf 'TRUNCATED %s (%s KiB) scratch\n' "$scratch" "$size_kib"
done

incremental="$repo_root/rust/target/debug/incremental"
if [ -d "$incremental" ]; then
  alive=$(pgrep -x cargo | wc -l | tr -d ' ')
  alive=$((alive + $(pgrep -x rustc | wc -l | tr -d ' ')))
  if [ "$alive" = "0" ]; then
    size=$(du -sh "$incremental" 2>/dev/null | awk '{print $1}')
    if [ "$dry_run" = "1" ]; then
      printf 'WOULD_PRUNE %s (%s)\n' "$incremental" "$size"
    else
      rm -rf "$incremental"
      printf 'PRUNED %s (%s)\n' "$incremental" "$size"
    fi
  else
    printf 'KEPT %s cargo_alive=%s\n' "$incremental" "$alive"
  fi
fi

after=$(avail)
printf 'AFTER_AVAIL_KIB=%s\n' "$after"
printf 'RECLAIMED_KIB=%s\n' "$((after - before))"
