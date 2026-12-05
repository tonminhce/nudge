import json
import re
import subprocess

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
CAP = "437912f1:rust/parity/auth-transport-2/reference-404-frames/reference-404-frames.json"

raw = subprocess.run(["git", "-C", WT, "show", CAP], capture_output=True, text=True).stdout
doc = json.loads(raw)
subject = subprocess.run(
    ["git", "-C", WT, "log", "-1", "--format=%h %s", "437912f1"], capture_output=True, text=True
).stdout.strip()

routes = doc["routes"]
print("capture provenance: %s (read from the object store; NOT an ancestor of origin/main)" % subject)
print("capture: keys=%s  routes=%d  reference=%s" % (list(doc), len(routes), doc["reference"]))
print("note: %s" % doc["note"])
print()

bad_frame = []
cap_paths = {}
for r in routes:
    body = json.loads(r["body_head"]) if r.get("body_head", "").startswith("{") else None
    keys = sorted(body) if isinstance(body, dict) else []
    want_msg = "Cannot %s %s" % (r["method"], r["path"])
    ok = (
        r["status"] == 404
        and keys == ["error", "message", "statusCode"]
        and body.get("message") == want_msg
        and body.get("error") == "Not Found"
        and body.get("statusCode") == 404
        and "extensions" not in body
        and "subCode" not in body
    )
    ctype = r.get("headers", {}).get("Content-Type", "")
    cap_paths.setdefault(r["path"], []).append(r["method"])
    if not ok or ctype != "application/json; charset=utf-8":
        bad_frame.append((r["method"], r["path"], r["status"], keys, ctype))
    print(
        "%-6s %-38s status=%s ct=%-31s keys=%s"
        % (r["method"], r["path"], r["status"], ctype, ",".join(keys))
    )

print()
print("FRAMES_MATCHING_THE_THREE_FIELD_CONTRACT=%d/%d" % (len(routes) - len(bad_frame), len(routes)))
for row in bad_frame:
    print("  DIVERGES %s" % (row,))

src = open(WT + "/rust/crates/server/src/auth/routes.rs", errors="replace").read()
pinned = sorted(set(re.findall(r'assert_cannot_route_frame\(&app, method, "([^"]+)"\)', src)))
print()
print("port-side per-route frame pins (%d):" % len(pinned))
for p in pinned:
    methods = sorted(set(cap_paths.get(p, [])))
    print("  %-38s captured_by_reference=%s" % (p, methods if methods else "NO"))

missing = [p for p in cap_paths if p not in pinned]
print()
print("reference-captured paths with NO port-side per-route pin (%d):" % len(missing))
for p in sorted(missing):
    print("  %-38s methods=%s" % (p, sorted(cap_paths[p])))

extra = [p for p in pinned if p not in cap_paths]
print()
print("port-pinned paths absent from the reference capture (%d): %s" % (len(extra), extra))

print()
print("controls:")
for c in doc["controls"]:
    print(
        "  %-6s %-30s status=%s body_len=%s ct=%s"
        % (
            c.get("method"),
            c.get("path"),
            c.get("status"),
            c.get("body_len"),
            c.get("headers", {}).get("Content-Type", ""),
        )
    )
