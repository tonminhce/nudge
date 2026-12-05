import glob
import hashlib
import os
import re
import subprocess

DB = "postgres://postgres:postgres@127.0.0.1:5432/nudge_ui_parity"
os.environ["PATH"] = "/opt/homebrew/bin:" + os.environ["PATH"]

rows = subprocess.run(
    ["psql", "-tA", DB, "-c",
     "select \"isCurrent\", \"revokedAt\" is not null, split_part(\"privateKey\", ':', 3) "
     "from core.\"signingKey\" order by \"createdAt\" desc limit 8"],
    capture_output=True, text=True)
print("signingKey rows (isCurrent, revoked, stored_envelope_key_id):")
if rows.returncode != 0:
    print("  psql failed:", rows.stderr.strip()[:160])
else:
    printed = 0
    for line in rows.stdout.splitlines():
        if line.strip():
            print("  " + line)
            printed += 1
    if not printed:
        print("  (none)")

want = subprocess.run(
    ["psql", "-tA", DB, "-c",
     "select split_part(\"privateKey\", ':', 3) from core.\"signingKey\" "
     "where \"isCurrent\" = true and \"revokedAt\" is null limit 1"],
    capture_output=True, text=True).stdout.strip()
print("current_key_id=%s" % (want or "NONE"))

cands = {}
for path in sorted(glob.glob("/tmp/*.env")):
    try:
        text = open(path, errors="replace").read()
    except Exception:
        continue
    for key in ("APP_SECRET", "ENCRYPTION_KEY", "FALLBACK_ENCRYPTION_KEY", "NUDGE_APP_SECRET"):
        m = re.search(r"^%s=\"?([^\"\n]+)\"?$" % key, text, re.M)
        if m:
            raw = m.group(1).strip()
            cands["%s:%s" % (os.path.basename(path), key)] = raw

print("candidates (id only, values not printed):")
hit = None
for label, raw in sorted(cands.items()):
    kid = hashlib.sha256(raw.encode()).hexdigest()[:8]
    mark = "  <== MATCHES" if want and kid == want else ""
    if mark:
        hit = label
    print("  %-52s id=%s%s" % (label, kid, mark))

print("MATCH=%s" % hit)
