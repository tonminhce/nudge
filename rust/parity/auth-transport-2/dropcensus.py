#!/usr/bin/env python3
"""Decide which /auth REST registrations can be dropped.

For each ledger path: product-side frontend callers (text before the `#[cfg(test)]` boundary of
each file), test-side mentions, request-shaped harness legs in rust/tools/**, and the metadata
root the tooling artifact maps it to plus that root's real/stub status on this tree.
"""
import re, os, json, pathlib

WT = pathlib.Path("/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport")
RUST = WT / "rust"

paths = [l.strip() for l in open("/tmp/paths35.txt") if l.strip()]

# --- metadata root status on this tree -------------------------------------------------------
svc = (RUST / "crates/server/src/metadata/api/service.rs").read_text()
start = svc.index("pub const STUB_ROOTS")
stub_block = svc[start: svc.index("\n];", start)]
stubs = set(re.findall(r'name:\s*"([A-Za-z]+)"', stub_block))

handlers = (RUST / "crates/server/src/metadata/api/handlers.rs").read_text()
hstart = handlers.index("pub async fn dispatch_public")
hbody = handlers[hstart: handlers.index("\n}\n", hstart)]
arm_consts = set(re.findall(r"([A-Z_]+_FIELD)\s*=>", hbody))
const_vals = dict(re.findall(r'pub const ([A-Z_]+_FIELD): &str = "([A-Za-z]+)";', handlers))
armed = {const_vals[c] for c in arm_consts if c in const_vals}

# --- authoritative route -> root map from the instrument -------------------------------------
art = (RUST / "tools/build-rest-route-artifact.py").read_text()
ops = dict(re.findall(r'"(/auth/[A-Za-z0-9/{}._-]+)":\s*"([A-Za-z]+)"', art))
removed = set(re.findall(r'"(/auth/[A-Za-z0-9/{}._-]+)"', art[art.index("REMOVED"): art.index("REMOVED") + 900]))

FRONT = ["crates/front-app/src", "crates/front-core/src", "crates/front-ui/src"]
TOOLS = ["tools"]


def scan(dirs, path):
    prod, test, files = 0, 0, []
    for d in dirs:
        for root, _, fs in os.walk(RUST / d):
            if "/target" in root:
                continue
            for f in fs:
                if not f.endswith((".rs", ".py", ".sh", ".ts", ".tsx")):
                    continue
                p = pathlib.Path(root) / f
                try:
                    src = p.read_text()
                except Exception:
                    continue
                if path not in src:
                    continue
                cut = src.find("#[cfg(test)]") if f.endswith(".rs") else len(src)
                head, tail = src[:cut], src[cut:]
                a, b = head.count('"%s"' % path) + head.count(path) // 2, tail.count(path)
                if a or b:
                    files.append(str(p.relative_to(RUST)))
                prod += a
                test += b
    return prod, test, files


req_re = re.compile(r"(?:^|[\s\"'(])(?:post|get|put|delete|patch|curl)\b[^\n]*" )
rows = []
for path in paths:
    prod, test, ffiles = scan(FRONT, path)
    legs = 0
    lfiles = []
    for d in TOOLS:
        for root, _, fs in os.walk(RUST / d):
            for f in fs:
                if not f.endswith((".sh", ".py", ".inc.sh")):
                    continue
                p = pathlib.Path(root) / f
                try:
                    lines = p.read_text().split("\n")
                except Exception:
                    continue
                hit = 0
                for ln in lines:
                    if ln.strip().startswith("#"):
                        continue
                    if path in ln and req_re.search(ln):
                        hit += 1
                if hit:
                    legs += hit
                    lfiles.append("%s:%d" % (os.path.relpath(p, RUST), hit))
    root = ops.get(path, "")
    status = "ABSENT_FROM_OPS" if not root else ("REAL" if (root in armed and root not in stubs) else ("STUB" if root in stubs else "NO_ARM"))
    rows.append(dict(path=path, frontend_product=prod, frontend_test=test, tools_legs=legs,
                     root=root, root_status=status,
                     droppable=(prod == 0 and legs == 0),
                     front_files=ffiles[:3], tool_files=lfiles[:4]))

json.dump(rows, open("/tmp/dropcensus.json", "w"), indent=1)
ready = [r for r in rows if r["droppable"]]
print("PATHS=%d  DROPPABLE_NOW=%d" % (len(rows), len(ready)))
print("tools_legs_total=%d  frontend_product_total=%d" % (sum(r["tools_legs"] for r in rows), sum(r["frontend_product"] for r in rows)))
print("root_status tally:", {s: sum(1 for r in rows if r["root_status"] == s) for s in {r["root_status"] for r in rows}})
print()
print("%-42s %-8s %-6s %-6s %-32s %s" % ("PATH", "ROOTST", "FRONT", "LEGS", "ROOT", "TOOL FILES"))
for r in rows:
    print("%-42s %-8s %-6d %-6d %-32s %s" % (r["path"], r["root_status"], r["frontend_product"], r["tools_legs"], r["root"], ",".join(r["tool_files"]) or "-"))
print()
print("DROPPABLE:", [r["path"] for r in ready])
