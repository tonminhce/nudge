import json
import subprocess
import urllib.error
import urllib.request

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
CAP = "437912f1:rust/parity/auth-transport-2/reference-404-frames/reference-404-frames.json"
PORT = "http://127.0.0.1:%s" % (__import__("sys").argv[1] if len(__import__("sys").argv) > 1 else "3043")

doc = json.loads(subprocess.run(["git", "-C", WT, "show", CAP], capture_output=True, text=True).stdout)
routes = doc["routes"] + doc["controls"]

MOUNTED = [
    ("POST", "/auth/sign-up"),
    ("POST", "/auth/tokens"),
    ("POST", "/auth/token"),
    ("POST", "/auth/sign-out"),
    ("POST", "/auth/otp/provision"),
    ("POST", "/auth/otp/verify"),
    ("POST", "/auth/otp/backup-codes"),
    ("POST", "/auth/otp/recovery/generate"),
    ("POST", "/auth/workspace"),
    ("POST", "/auth/workspace/activate"),
    ("POST", "/auth/impersonate"),
    ("POST", "/auth/impersonation/tokens"),
    ("POST", "/auth/stop-impersonation"),
    ("GET", "/auth/workspace-invitations"),
    ("POST", "/auth/workspace-invitations"),
    ("POST", "/auth/workspace-invitations/accept"),
]
mounted = set(MOUNTED)


def probe(method, path):
    req = urllib.request.Request(PORT + path, method=method)
    req.add_header("content-type", "application/json")
    try:
        with urllib.request.urlopen(req, data=b"{}" if method == "POST" else None, timeout=15) as resp:
            return resp.status, resp.headers.get("Content-Type", ""), resp.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as err:
        return err.code, err.headers.get("Content-Type", ""), err.read().decode("utf-8", "replace")


def frame(status, ctype, body):
    try:
        parsed = json.loads(body)
    except Exception:
        return "non-json(%d bytes)" % len(body)
    if not isinstance(parsed, dict):
        return "non-object"
    keys = sorted(parsed)
    return "%d ct=%s keys=%s message=%r error=%r statusCode=%r ext=%s subCode=%s" % (
        status,
        ctype,
        ",".join(keys),
        parsed.get("message"),
        parsed.get("error"),
        parsed.get("statusCode"),
        "extensions" in parsed,
        "subCode" in parsed,
    )


print("port=%s   reference capture=437912f1 (%d routes + %d controls)"
      % (PORT, len(doc["routes"]), len(doc["controls"])))
print()
print("== the three routes dropped in this tip ==")
equal = 0
checked = 0
for r in routes:
    key = (r["method"], r["path"])
    if key in mounted or r["path"] == "/metadata":
        continue
    if r["path"] == "/definitely-not-a-route-xyz":
        continue
    got = probe(r["method"], r["path"])
    want = (r["status"], json.loads(r["body_head"])) if r["body_head"].startswith("{") else (r["status"], None)
    port_frame = frame(*got)
    ref_frame = frame(want[0], r["headers"].get("Content-Type", ""), r["body_head"])
    same = got[0] == want[0] and port_frame.split(" keys=")[1] == ref_frame.split(" keys=")[1]
    checked += 1
    equal += 1 if same else 0
    print("%-6s %-34s %s" % (r["method"], r["path"], "EQUAL" if same else "DIFFER"))
    print("   ref  %s" % ref_frame)
    print("   port %s" % port_frame)
print()
print("DROPPED_ROUTE_LEGS=%d EQUAL=%d" % (checked, equal))

print()
print("== the fifteen still-mounted routes (open rows) ==")
for method, path in MOUNTED:
    got = probe(method, path)
    print("%-6s %-38s port: %s" % (method, path, frame(*got)[:150]))
