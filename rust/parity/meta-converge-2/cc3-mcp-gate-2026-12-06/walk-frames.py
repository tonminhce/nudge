"""CC-3 two-sided re-measure: the mcpServers refusal frame on both planes.

Walks the same documents against the reference (:3001, lane-minted token, workspace host label) and
the port (:3077, lane-minted token) in one run and compares the frames field by field. Prints
KEY=value verdict lines and writes both halves as tracked artifacts.
"""
import json
import subprocess
import sys
import time
import urllib.error
import urllib.request

DOCS = [
    ("mcpServers_query", "query { mcpServers { id name } }", "the field CC-3 diverged on"),
    ("mcpServers_plain", "query { mcpServers { tools { name } } }", "a nested selection through the gated list"),
    ("mcp_server_singular", "query { mcpServer(id: \"11111111-1111-1111-1111-111111111111\") { id } }",
     "the singular root under the same flag"),
    ("control_bogus", "query { getAuthTokensFromLoginToken }", "proves the token is alive and the plane answers"),
]


def post(url, host, token, query):
    headers = {"Content-Type": "application/json", "Authorization": "Bearer %s" % token}
    if host:
        headers["Host"] = host
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:  # noqa: F821
        try:
            return e.code, json.loads(e.read())
        except Exception:
            return e.code, {"exception": str(e)[:120]}
    except Exception as e:  # noqa: BLE001
        return 0, {"exception": "%s %s" % (type(e).__name__, str(e)[:120])}


def frame(status, answer):
    errs = answer.get("errors") or []
    first = errs[0] if errs else {}
    ext = first.get("extensions") or {}
    return {
        "status": status,
        "code": ext.get("code"),
        "message": first.get("message"),
        "subCode": ext.get("subCode"),
        "hasSubCodeKey": "subCode" in ext,
        "userFriendlyMessage": ext.get("userFriendlyMessage"),
        "extensionKeys": sorted(ext.keys()),
        "errorCount": len(errs),
        "hasDataKey": "data" in answer,
        "dataValue": answer.get("data") if "data" in answer else "absent",
        "exception": answer.get("exception"),
    }


def walk(plane, url, host, token):
    out = {"plane": plane, "url": url, "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "frames": {}}
    for key, doc, why in DOCS:
        st, ans = post(url, host, token, doc)
        out["frames"][key] = {"document": doc, "why": why, "answer": ans, "frame": frame(st, ans)}
    return out


def main():
    ref_raw = json.load(open("/tmp/ref-token-mc-cc28.json"))
    port_raw = json.load(open("/tmp/nudge-token-mcfo.json"))
    ref_tok = ref_raw.get("token") if isinstance(ref_raw, dict) else ref_raw
    port_tok = port_raw.get("token") if isinstance(port_raw, dict) else port_raw
    started = time.time()
    ref = walk("reference", "http://127.0.0.1:3001/metadata",
               "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001", ref_tok)
    port = walk("port", "http://127.0.0.1:3077/metadata", None, port_tok)
    print("WINDOW_DELTA_S=%d REF_AT=%s PORT_AT=%s" % (int(time.time() - started),
          ref["measuredAt"], port["measuredAt"]))
    outdir = "rust/parity/meta-converge-2/cc3-mcp-gate-2026-12-06"
    subprocess.run(["mkdir", "-p", outdir], check=True)
    json.dump(ref, open(outdir + "/ref-frames.json", "w"), indent=1, sort_keys=True)
    json.dump(port, open(outdir + "/port-frames.json", "w"), indent=1, sort_keys=True)
    compared = 0
    for key, _, _ in DOCS:
        r, p = ref["frames"][key]["frame"], port["frames"][key]["frame"]
        fields = ("code", "message", "hasSubCodeKey", "userFriendlyMessage", "errorCount",
                  "hasDataKey", "dataValue")
        mismatches = [f for f in fields if r.get(f) != p.get(f)]
        compared += 1
        print("CC3|%s|ref_code=%s|port_code=%s|ref_data=%s|port_data=%s|sub_ref=%s|sub_port=%s|mismatch=%s" % (
            key, r.get("code"), p.get("code"), r.get("dataValue"), p.get("dataValue"),
            r.get("hasSubCodeKey"), p.get("hasSubCodeKey"), mismatches or "none"))
    print("CC3_DOCS_COMPARED=%d" % compared)


if __name__ == "__main__":
    sys.exit(main())
