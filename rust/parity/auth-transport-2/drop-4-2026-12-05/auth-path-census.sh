#!/bin/sh
# Auth path-literal census. A .route( call spans several lines in these routers, so
# matching the path literal alone is the only reliable way to inventory what a revision
# registers. Product region only: everything after #[cfg(test)] is pins and fixtures.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
cd "$WT" || exit 1
FILES="routes.rs account_tokens.rs two_factor.rs sso.rs workspace_lifecycle.rs api_keys.rs"
OUT=/tmp/auth-path-census.txt
TMP=/tmp/auth-path-census-lines.txt
: > "$OUT"
for REV in 5bb8eba7 origin/feature/auth-transport-2 HEAD origin/main 882ee302; do
  : > "$TMP"
  for f in $FILES; do
    git show "${REV}:rust/crates/server/src/auth/${f}" 2>/dev/null |
      awk '/^#\[cfg\(test\)\]/{exit} {print NR": "$0}' |
      grep -o '[0-9]*: *"[\/]auth\/[a-z0-9/-]*"' |
      sed "s|^|  ${f}:" >> "$TMP"
  done
  printf '=== rev %s -> %s  count=%s\n' "$REV" "$(git rev-parse --short "$REV" 2>/dev/null)" "$(wc -l < "$TMP" | tr -d ' ')" >> "$OUT"
  sort -u "$TMP" >> "$OUT"
done
cat "$OUT"
