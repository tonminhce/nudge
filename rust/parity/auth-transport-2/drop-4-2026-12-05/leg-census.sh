#!/bin/sh
# Leg census for the four auth suites, measured at three revisions. The primitives are
# check() at auth-e2e.sh:231 and check_value() at :243, each of which bumps `results`.
# A drop that removed a leg would show a smaller count, so this is the "nothing was
# deleted to make the suite green" measurement.
set -u
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport || exit 1
for f in auth-e2e.sh e2e/account-tokens.inc.sh e2e/two-factor.inc.sh e2e/workspace-lifecycle.inc.sh; do
  printf '  %-32s' "$f"
  for r in 882ee302 db4cd007 5a15a0e9; do
    n=$(git show "${r}:rust/tools/${f}" 2>/dev/null | grep -cE '^ *check(_value)? ')
    o=$(git show "${r}:rust/tools/${f}" 2>/dev/null | grep -cE '127.0.0.1:300[0-9]/auth/')
    g=$(git show "${r}:rust/tools/${f}" 2>/dev/null | grep -cE 'metadata|/graphql')
    printf ' %s: legs=%s rest_auth_calls=%s gql_refs=%s |' "$(git rev-parse --short "$r" 2>/dev/null || echo "$r")" "$n" "$o" "$g"
  done
  echo
done
echo "--- every rust/tools file my branch touches, with its leg delta vs 882ee302"
for f in $(git diff --name-only 882ee302 HEAD -- rust/tools); do
  a=$(git show "882ee302:${f}" 2>/dev/null | grep -cE '^ *check(_value)? ')
  b=$(git show "HEAD:${f}" 2>/dev/null | grep -cE '^ *check(_value)? ')
  printf '  %-46s legs 882ee302=%s HEAD=%s delta=%s\n' "$f" "$a" "$b" "$((b - a))"
done
