import json
import subprocess

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/auth-transport"
raw = subprocess.run(
    ["git", "-C", WT, "show",
     "437912f1:rust/parity/auth-transport-2/reference-404-frames/reference-404-frames.json"],
    capture_output=True, text=True).stdout
doc = json.loads(raw)

rows = doc.get("probes") or doc.get("rows") or doc.get("routes") or []
print("top-level keys: %s" % ", ".join(sorted(doc.keys())))
print("probe rows: %d" % len(rows))
print()
mine = {
    "/auth/sign-up", "/auth/tokens", "/auth/token", "/auth/sign-out", "/auth/sso/exchange-token",
    "/auth/otp/provision", "/auth/otp/verify", "/auth/otp/tokens", "/auth/otp/recovery/tokens",
    "/auth/otp/backup-codes", "/auth/otp/recovery/generate", "/auth/workspace",
    "/auth/workspace/activate", "/auth/impersonate", "/auth/impersonation/tokens",
    "/auth/stop-impersonation", "/auth/workspace-invitations", "/auth/workspace-invitations/accept",
}
seen = {}
for row in rows:
    path = row.get("path") or row.get("route")
    method = (row.get("method") or "").upper()
    if not path:
        continue
    seen.setdefault(path, []).append((method, row))

print("%-38s %-6s %-6s %-9s %s" % ("path", "method", "http", "bodyLen", "body"))
for path in sorted(seen):
    for method, row in sorted(seen[path]):
        body = (row.get("body_head") or "").replace("\n", " ")
        mark = "IN-BLOCK" if path in mine else "other"
        print("%-38s %-6s %-6s %-9s %s  [%s]"
              % (path, method, row.get("status") or row.get("http"),
                 row.get("body_len"), body[:96], mark))

print()
print("controls:")
for row in doc.get("controls", []):
    print("  %-34s http=%-4s ctype=%-32s bodyLen=%s"
          % (row.get("path") or row.get("label"), row.get("status") or row.get("http"),
             (row.get("headers") or {}).get("Content-Type"), row.get("body_len")))
