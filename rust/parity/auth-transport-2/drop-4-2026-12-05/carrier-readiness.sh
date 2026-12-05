#!/bin/sh
# The 19 open rest-route-extra rows, each paired with the carrier root the instrument
# itself names in rust/tools/build-rest-route-artifact.py OPS, then scored against the
# metadata dispatcher at origin/main. A root is ARMED only when the dispatcher references
# it in a match arm; NAME_ONLY means it appears in a constant, a schema block or a comment,
# which is not a carrier. Rows whose carrier is not ARMED cannot be dropped by this lane
# without stranding their script legs, so they are the Block C dependency list.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
REV="${1:-origin/main}"
cd "$WT" || exit 1
HAND=rust/crates/server/src/metadata/api/handlers.rs
git show "${REV}:${HAND}" > /tmp/carrier-hand.rs 2>/dev/null || { echo "NO $HAND at $REV"; exit 1; }
python3 - "$REV" <<'PY' > /tmp/carrier-rows.txt 2>&1
import re, subprocess, sys
rev = sys.argv[1]
src = open("/tmp/carrier-hand.rs").read()
tools = subprocess.run(["git","show","HEAD:rust/tools/build-rest-route-artifact.py"],
                       capture_output=True, text=True, cwd=".").stdout
ops = dict(re.findall(r'"(/auth/[a-z0-9/-]+)": "([A-Za-z]+)"', tools))
rows = subprocess.run(["git","show",f"{rev}:rust/UI_PARITY.md"], capture_output=True,
                      text=True, cwd=".").stdout
anchors = subprocess.run(["git","grep","-n","-E",r'"\/auth\/[a-z0-9/-]+"', rev,
                          "--","rust/crates/server/src/auth"], capture_output=True,
                         text=True, cwd=".").stdout
anchor = {}
for line in anchors.splitlines():
    body = line.split(":", 3)[-1]
    m = re.search(r'"(/auth/[a-z0-9/-]+)"', body)
    if m:
        f = line.split(":", 2)[1].split("/")[-1]
        ln = line.split(":", 2)[2]
        anchor.setdefault(m.group(1), f"{f}:{ln}")
open_rows = []
for line in rows.splitlines():
    if "rest-route-extra" not in line or not line.startswith("|"):
        continue
    m = re.search(r"port registers (/auth/[a-z0-9/-]+)", line)
    if m:
        open_rows.append(m.group(1))
print(f"rev={rev}  open rest-route-extra rows naming /auth/ = {len(open_rows)}")
armed = name_only = absent = 0
for p in open_rows:
    root = ops.get(p)
    if not root:
        print(f"  {p:38s} {anchor.get(p,'?'):40s} carrier=NOT-IN-INSTRUMENT-MAP")
        continue
    a = len(re.findall(rf'"{root}"\s+(if|=>)', src))
    n = src.count(root)
    if a:
        st = "ARMED"; armed += 1
    elif n:
        st = "NAME_ONLY"; name_only += 1
    else:
        st = "ABSENT"; absent += 1
    print(f"  {p:38s} {anchor.get(p,'?'):40s} {root:56s} {st}")
print(f"totals: armed={armed} name_only={name_only} absent={absent} -> rows droppable by this lane today: {armed}")
PY
cat /tmp/carrier-rows.txt
