#!/bin/sh
# Static audit of the three flip scripts against the pins that count things.
# A flip that changes a counted quantity trips a SIBLING pin as a compile error or an unrelated
# assertion, and then the flip's own leg reads red for the wrong reason (E0277 on a fixed-size
# assert_eq! when a const array's length changes). This lists, per flip target, every pin in the
# crate that counts the thing being edited, so the run can be read correctly before it starts.
set -u
cd /Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport || exit 1
D=rust/parity/auth-transport-2/drop-4-2026-12-05

for s in mount-flip-2026-12-05.sh carrier-flip-2026-12-05.sh paths-flip-2026-12-05.sh; do
  echo "== $s"
  grep -nE 'perl |sed -i|EDIT|TARGET=|FILE=|apply|revert' "$D/$s" 2>/dev/null | head -8 | sed 's/^/   /'
done

echo
echo "== pins that COUNT a structural quantity in the auth crate (a flip must not change these)"
git grep -n -E 'matches\("\.route\("\)\.count\(\)|\.count\(\) ==|len\(\) ==|assert_eq!\([^,]*len\(\)' HEAD -- rust/crates/server/src/auth rust/crates/server/src/routes |
  sed 's|^HEAD:rust/crates/server/src/|   |' | head -20

echo
echo "== pins that count dispatcher arms or public-root fields (carrier-flip perturbs these)"
git grep -n -E 'PUBLIC_AUTH_ROOT_FIELDS\.len|is_public_metadata_root_field|=> \{|arm|dispatch' HEAD -- rust/crates/server/src/metadata/api.rs |
  grep -E 'count\(\)|len\(\)|== [0-9]' | sed 's|^HEAD:rust/crates/server/src/|   |' | head -10

echo
echo "== fixed-size array asserts in metadata/api (the E0277 class)"
git grep -n -E '\[&str; [0-9]+\]|\[; [0-9]+\]' HEAD -- rust/crates/server/src/metadata rust/crates/server/src/auth |
  sed 's|^HEAD:rust/crates/server/src/|   |' | head -10
