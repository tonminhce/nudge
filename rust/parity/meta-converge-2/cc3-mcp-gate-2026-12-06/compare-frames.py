import json, pathlib

base = pathlib.Path("/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/"
                    "rust/parity/meta-converge-2/cc3-mcp-gate-2026-12-06")
R = json.loads((base / "ref-frames.json").read_text())["frames"]
P = json.loads((base / "port-frames.json").read_text())["frames"]
FIELDS = ["code", "message", "hasSubCodeKey", "userFriendlyMessage", "errorCount", "hasDataKey", "dataValue"]


def f7(f):
    ans = f.get("answer") or {}
    errs = ans.get("errors") or []
    e0 = errs[0] if errs else {}
    ext = e0.get("extensions") or {}
    return {
        "code": ext.get("code"),
        "message": e0.get("message"),
        "hasSubCodeKey": "subCode" in ext,
        "userFriendlyMessage": ext.get("userFriendlyMessage"),
        "errorCount": len(errs),
        "hasDataKey": "data" in ans,
        "dataValue": json.dumps(ans.get("data"), sort_keys=True) if ans.get("data") is not None else None,
    }


bad = 0
for d in sorted(R):
    a, b = f7(R[d]), f7(P[d])
    diff = [k for k in FIELDS if a[k] != b[k]]
    bad += len(diff)
    print("%-22s readme7_diff=%s subCode_ref=%s subCode_port=%s ufm_ref=%r" % (
        d, diff or "-", a["hasSubCodeKey"], b["hasSubCodeKey"], a["userFriendlyMessage"]))
print("README_FIELDSET_TOTAL_DIFFS=%d" % bad)
print("HTTP_KEY_STORED=%s" % ("http" in R[sorted(R)[0]]))
