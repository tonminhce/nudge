import json

ref = json.load(open("rust/parity/md-error/reference-readonly.json"))
port = json.load(open("rust/parity/md-error/port-after.json"))
FIELDS = ("http", "code", "subCode", "message", "extensionKeys", "userFriendlyMessage", "hasData")
rows = []
for label in sorted(set(ref) | set(port)):
    r = (ref.get(label) or {}).get("envelope") or {}
    p = (port.get(label) or {}).get("envelope") or {}
    same_query = (ref.get(label) or {}).get("query") == (port.get(label) or {}).get("query")
    if not r or not p or not same_query:
        rows.append(
            "MISSING %s ref_env=%s port_env=%s same_query=%s"
            % (label, bool(r), bool(p), same_query)
        )
        continue
    diffs = [f for f in FIELDS if r.get(f) != p.get(f)]
    if diffs:
        rows.append("DELTA %s" % label)
        for f in diffs:
            rows.append("    %s: ref=%r port=%r" % (f, r.get(f), p.get(f)))
    else:
        rows.append("MATCH %s" % label)
open("rust/parity/md-error/_twosided.txt", "w").write("\n".join(rows) + "\n")
print("LABELS=%d DELTAS=%d" % (len(ref), sum(1 for x in rows if x.startswith("DELTA"))))
