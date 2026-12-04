#!/bin/sh
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch
L=/tmp/rd/ff.log
: > "$L"
say() { echo "$@" >> "$L"; }

cd "$WT" || exit 3
say "HEAD_BEFORE=$(git rev-parse --short HEAD)"
git rev-parse '02475407:rust/tools/api-surface-diff.py' >> "$L" 2>&1
git rev-parse 'babc01ee:rust/tools/api-surface-diff.py' >> "$L" 2>&1
git merge --ff-only babc01ee >> "$L" 2>&1
say "FF_RC=$?"
say "HEAD_AFTER=$(git rev-parse --short HEAD)"
say "DIRTY_AFTER=$(git status --porcelain | wc -l | tr -d ' ')"
git rev-parse 'HEAD:rust/tools/api-surface-diff.py' >> "$L" 2>&1
say "DIFFER_LINECOUNT=$(wc -l < rust/tools/api-surface-diff.py | tr -d ' ')"
say "GRAPQHQL_RS_LINECOUNT=$(wc -l < rust/crates/server/src/query/entry/graphql.rs | tr -d ' ')"
say "=== coercion anchor literals present on the tip? ==="
grep -c '"first" | "last" | "offset" => value.is_number(),' rust/crates/server/src/query/entry/graphql.rs >> "$L" 2>&1
grep -c 'fn validate_connection_arguments' rust/crates/server/src/query/entry/graphql.rs >> "$L" 2>&1
say "=== #287 anchor literals in the differ ==="
grep -n 'counts as SERVED on the port only when a specific handler answered' rust/tools/api-surface-diff.py >> "$L" 2>&1
grep -n 'A path is only released from the' rust/tools/api-surface-diff.py >> "$L" 2>&1
grep -n 'dispatch answers that did not clear' rust/tools/api-surface-diff.py >> "$L" 2>&1
grep -n 'the route-missing trust bound needs both record' rust/tools/api-surface-diff.py >> "$L" 2>&1
say "FF_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)"
