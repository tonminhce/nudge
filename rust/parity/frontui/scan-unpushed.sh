#!/usr/bin/env sh
# Scans every text file in an unpushed range for credential-shaped strings before the push.
# Binaries are listed, not read: a regex over PNG bytes produced hundreds of false email matches.
set -eu
RANGE=${1:-origin/feature/front-ui..HEAD}
REPO=$(cd "$(dirname "$0")/../../.." && pwd)
cd "$REPO"
echo "RANGE=$RANGE"
git diff --name-only "$RANGE" > /tmp/fui-scan-list.txt
while IFS= read -r f; do
  case "$f" in
    *.png|*.jpg|*.gif|*.woff|*.woff2|*.ttf|*.wasm) echo "SKIP_BINARY $f"; continue ;;
  esac
  if git show "HEAD:$f" > /tmp/fui-scan-file 2>/dev/null; then
    hits=$(python3 "$REPO/rust/parity/frontui/scan-secrets.py" /tmp/fui-scan-file)
    [ "$hits" = "clean" ] || echo "HIT $f -> $hits"
  else
    echo "DELETED_IN_RANGE $f"
  fi
done < /tmp/fui-scan-list.txt
echo "SCAN_DONE files=$(wc -l < /tmp/fui-scan-list.txt | tr -d ' ')"
