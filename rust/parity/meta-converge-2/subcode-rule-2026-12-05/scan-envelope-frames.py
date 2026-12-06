import json, os, re

root = "rust/parity"
REFNAME = re.compile(r"ref(erence)?", re.I)
PORTNAME = re.compile(r"port", re.I)

stats = {"ref": {}, "port": {}}
bad = []


def note(side, code, has_sub, where):
    key = (code, has_sub)
    stats[side][key] = stats[side].get(key, 0) + 1
    if side == "ref" and code == "INTERNAL_SERVER_ERROR" and has_sub:
        bad.append(where)


def walk(obj, side, where):
    if isinstance(obj, dict):
        ext = obj.get("extensions")
        if isinstance(ext, dict) and "code" in ext:
            note(side, ext["code"], "subCode" in ext, where)
        for k, v in obj.items():
            walk(v, side, where)
    elif isinstance(obj, list):
        for v in obj:
            walk(v, side, where)


for dirpath, dirnames, filenames in os.walk(root):
    for fn in filenames:
        p = os.path.join(dirpath, fn)
        if PORTNAME.search(fn) or PORTNAME.search(os.path.dirname(p)):
            side = "port"
        elif REFNAME.search(fn):
            side = "ref"
        else:
            continue
        if fn.endswith(".json"):
            try:
                data = json.load(open(p, errors="ignore"))
            except Exception:
                continue
            walk(data, side, p)
        else:
            try:
                lines = open(p, errors="ignore").readlines()
            except Exception:
                continue
            for i, ln in enumerate(lines):
                codes = re.findall(r"code\\?\"?\s*[:=]\s*\\?\"([A-Z][A-Z_]{3,})", ln)
                subs = re.findall(r"subCode\\?\"?\s*[:=]\s*\\?\"([A-Z][A-Z_]{3,})", ln)
                for c in codes:
                    note(side, c, bool(subs), "%s:%d" % (p, i + 1))

for side in ("ref", "port"):
    internal = {k: v for k, v in stats[side].items() if k[0] == "INTERNAL_SERVER_ERROR"}
    guard = {k: v for k, v in stats[side].items() if k[0] != "INTERNAL_SERVER_ERROR"}
    print("--- %s frames (extensions.code seen): %d" % (side, sum(stats[side].values())))
    print("    INTERNAL_SERVER_ERROR  with subCode: %s   without: %s"
          % (internal.get(("INTERNAL_SERVER_ERROR", True), 0),
             internal.get(("INTERNAL_SERVER_ERROR", False), 0)))
    guard_sub = sum(v for k, v in guard.items() if k[1])
    guard_nosub = sum(v for k, v in guard.items() if not k[1])
    print("    other codes            with subCode: %d   without: %d" % (guard_sub, guard_nosub))
print("REFERENCE internal+subCode sites:", len(bad))
for b in bad[:10]:
    print("   ", b)
