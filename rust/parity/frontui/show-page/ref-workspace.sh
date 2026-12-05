#!/bin/sh
# Read-only: name the reference workspaces and pair each with its person count, then stamp which one the
# credential file points at WITHOUT printing the credential value.
set -eu
REPO=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui
# shellcheck source=/dev/null
. "$REPO/rust/tools/pg-shared.sh"

echo "== reference workspaces =="
nudge_psql twenty_ref -At -F'|' -c \
  "select w.id, w.name, (select count(*) from core.workspace_member m where m.\"workspaceId\" = w.id) as members
   from core.workspace w where w.\"isDisabled\" = false order by w.name" 2>/dev/null | head -12

echo "== creds keys (names only) =="
python3 - <<'PY'
import json
d = json.load(open('/tmp/nudge-ref-creds.json'))
print(sorted(d.keys()))
for k in ('workspaceName', 'workspace', 'origin'):
    if k in d:
        print('%s=%s' % (k, d[k]))
PY

echo "== schema person counts for named workspaces =="
nudge_psql twenty_ref -At -F'|' -c \
  "select w.name, w.id from core.workspace w order by w.name" 2>/dev/null | head -12
