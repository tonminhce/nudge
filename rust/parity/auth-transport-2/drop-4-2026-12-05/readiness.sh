#!/bin/sh
# Readiness table for the open rest-route-extra rows, scored with the two conditions the
# instrument itself applies at rust/tools/build-rest-route-artifact.py:281 - the carrier must be
# implemented AND no caller site may remain. A registration is a .route( whose first argument is
# the path literal (these routers wrap, so the literal may sit on the next line). Callers are the
# quoted literal in rust/tools, excluding the differ's own OPS map and comment lines. The
# dispatcher arm is the stricter reading of port_op_status: a real match arm.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport
REV="${1:-HEAD}"
cd "$WT" || exit 1
git show "origin/main:rust/UI_PARITY.md" > /tmp/rd-ui.md
git show "origin/main:rust/crates/server/src/metadata/api/handlers.rs" > /tmp/rd-hand.rs
git show "HEAD:rust/tools/build-rest-route-artifact.py" > /tmp/rd-differ.py
git ls-tree -r --name-only "$REV" -- rust/tools rust/crates/server/src > /tmp/rd-files.txt
python3 - "$REV" <<'PY' > /tmp/readiness.txt 2>&1
import re, subprocess, sys
rev = sys.argv[1]
hand = open("/tmp/rd-hand.rs").read()
ops = dict(re.findall(r'"(/auth/[a-z0-9/-]+)": "([A-Za-z]+)"', open("/tmp/rd-differ.py").read()))
rows = sorted({re.search(r"port registers (/auth/[a-z0-9/-]+)", l).group(1)
               for l in open("/tmp/rd-ui.md")
               if l.startswith("|") and "rest-route-extra" in l and "port registers /auth/" in l})
files = [l.strip() for l in open("/tmp/rd-files.txt") if l.strip()]
cache = {}
def text(path):
    if path not in cache:
        cache[path] = subprocess.run(["git", "show", f"{rev}:{path}"],
                                     capture_output=True, text=True).stdout
    return cache[path]
def product(path):
    return text(path).split("#[cfg(test)]")[0]
print(f"rev={rev} open rows at origin/main={len(rows)}")
buckets = {"READY": [], "HAS_CALLERS": [], "NO_ARM": []}
for p in rows:
    root = ops.get(p)
    arm = bool(root) and bool(re.search(rf'"{root}"\s+(if|=>)', hand))
    regs, tools = [], []
    for f in files:
        if f.endswith(".rs"):
            src = product(f)
            m = re.search(rf'\.route\(\s*\n?\s*"{re.escape(p)}"', src)
            if m:
                regs.append(f"{f.split('/')[-1]}:{src[: m.start()].count(chr(10)) + 1}")
        elif f.startswith("rust/tools/") and f.endswith((".sh", ".py")):
            if "build-rest-route-artifact" in f:
                continue
            for i, l in enumerate(product(f).splitlines(), 1):
                if p in l and not l.lstrip().startswith(("#", "//")):
                    tools.append(f"{f.split('/')[-1]}:{i}")
    key = "READY" if arm and not regs and not tools else ("NO_ARM" if not arm else "HAS_CALLERS")
    buckets[key].append(p)
    print(f"  {p:36s} {str(root):52s} arm={'y' if arm else 'n'} regs={len(regs)} tool_legs={len(tools)}  {key}")
    if tools and key != "READY":
        print(f"      legs: {', '.join(tools[:5])}{' ...' if len(tools) > 5 else ''}")
for k, v in buckets.items():
    print(f"{k}={len(v)} {v}")
PY
cat /tmp/readiness.txt
