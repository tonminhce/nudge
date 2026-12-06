"""CC-31 / CC-28 two-sided live probe.

Walks BOTH planes in one run (reference :3001 with a lane-minted token, port :3077 with a
lane-minted token) and prints one KEY=value line per verdict. It never writes a half unless
the other half answered, because a dead token yields a well-formed frame over an empty read.
"""
import json
import os
import subprocess
import sys
import time
import urllib.request

REF = os.environ.get("REF_METADATA_URL", "http://127.0.0.1:3001/metadata")
PORT = os.environ.get("PORT_METADATA_URL", "http://127.0.0.1:3077/metadata")
REF_HOST = os.environ.get("REF_HOST_LABEL", "tenant-1.localhost:3001")
UNIONS = ["CommandMenuItemPayload", "PageLayoutWidgetPosition", "WidgetConfiguration"]
META = ["__Schema", "__Type", "__Field", "__InputValue", "__EnumValue", "__Directive"]


def gql(url, token, query, host=None):
    headers = {"Content-Type": "application/json", "Authorization": "Bearer %s" % token}
    if host:
        headers["Host"] = host
    body = json.dumps({"query": query}).encode()
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.loads(r.read())
    except Exception as e:  # noqa: BLE001
        return {"exception": "%s %s" % (type(e).__name__, str(e)[:120])}


def read_token(path):
    raw = json.load(open(path))
    return raw.get("token") if isinstance(raw, dict) else raw


def probe_plane(name, url, token, host):
    out = {"plane": name, "measuredAt": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
    # union possibleTypes, one root field per call: the port's parser rejects multi-root queries
    unions = {}
    for u in UNIONS:
        f = gql(url, token, 'query{ __type(name:"%s"){ kind possibleTypes{name} } }' % u, host)
        t = (f.get("data") or {}).get("__type")
        errs = [e.get("message", "")[:80] for e in (f.get("errors") or [])]
        if f.get("exception"):
            unions[u] = {"error": f["exception"]}
        else:
            pt = (t or {}).get("possibleTypes")
            unions[u] = {"kind": (t or {}).get("kind"),
                         "members": [m["name"] for m in (pt or [])] if pt is not None else None,
                         "count": len(pt) if pt is not None else "null",
                         "errors": errs}
    # aggregate type list: length vs unique-name count
    f = gql(url, token, "query{ __schema{ types{name kind} } }")
    types = ((f.get("data") or {}).get("__schema") or {}).get("types")
    agg = {"error": f["exception"]} if f.get("exception") else {
        "length": len(types or []),
        "unique": len({t["name"] for t in (types or [])}),
        "duplicateNames": sorted({t["name"] for t in (types or [])} - {
            n for n, c in __import__("collections").Counter(t["name"] for t in (types or [])).items() if c == 1}),
    }
    # spec meta OBJECTs resolved per name
    metas = {}
    for m in META:
        f = gql(url, token, 'query{ __type(name:"%s"){ name kind fields{name} } }' % m, host)
        t = (f.get("data") or {}).get("__type")
        flds = (t or {}).get("fields")
        metas[m] = {"error": f["exception"]} if f.get("exception") else {
            "kind": (t or {}).get("kind"),
            "names": [x["name"] for x in (flds or [])] if flds is not None else None,
            "count": len(flds) if flds is not None else "null",
            "errors": [e.get("message", "")[:80] for e in (f.get("errors") or [])]}
    out["unions"] = unions
    out["aggregate"] = agg
    out["meta"] = metas
    return out


def main():
    ref_tok = read_token("/tmp/ref-token-mc-cc28.json")
    port_raw = json.load(open("/tmp/nudge-token-mcfo.json"))
    port_tok = port_raw.get("token") if isinstance(port_raw, dict) else port_raw
    print("REF_TOKEN_LEN=%d PORT_TOKEN_LEN=%d" % (len(str(ref_tok)), len(str(port_tok))))
    started = time.time()
    ref = probe_plane("reference", REF, ref_tok, REF_HOST)
    port = probe_plane("port", PORT, port_tok, None)
    print("WINDOW_DELTA_S=%d" % int(time.time() - started))
    outdir = "rust/parity/meta-converge-2/cc31-28-2026-12-06"
    # A dead token answers with a well-formed frame over an empty read, which would then overwrite an
    # intact half and read as parity. Refuse to write anything unless both planes actually answered.
    dead = [n for n, plane in (("reference", ref), ("port", port))
            if not plane["aggregate"].get("length")
            or any("UNAUTHENTICATED" in str(e) or "token" in str(e).lower()
                   for u in plane["unions"].values() for e in (u.get("errors") or []))]
    if dead:
        print("ABORT_DEAD_OR_EMPTY_HALF=%s" % ",".join(dead))
        sys.exit(3)
    subprocess.run(["mkdir", "-p", outdir], check=True)
    stamp = ref["measuredAt"].replace(":", "").replace("-", "").replace("T", "-").rstrip("Z")
    suffix = os.environ.get("WALK_SUFFIX", stamp)
    json.dump(ref, open("%s/ref-probe-%s.json" % (outdir, suffix), "w"), indent=1, sort_keys=True)
    json.dump(port, open("%s/port-probe-%s.json" % (outdir, suffix), "w"), indent=1, sort_keys=True)
    print("REF_AT=%s PORT_AT=%s" % (ref["measuredAt"], port["measuredAt"]))
    # verdicts
    for u in UNIONS:
        r, p = ref["unions"][u], port["unions"][u]
        same = (r.get("count") == p.get("count")) and (r.get("members") == p.get("members"))
        print("CC31_UNION|%s|ref=%s|port=%s|equal_members_order_and_count=%s" % (
            u, r.get("count", r.get("error")), p.get("count", p.get("error")), same))
    print("CC31_AGG|ref_len=%s_ref_uniq=%s|port_len=%s_port_uniq=%s|dup_free_ref=%s|dup_free_port=%s" % (
        ref["aggregate"].get("length"), ref["aggregate"].get("unique"),
        port["aggregate"].get("length"), port["aggregate"].get("unique"),
        not ref["aggregate"].get("duplicateNames"), not port["aggregate"].get("duplicateNames")))
    for m in META:
        r, p = ref["meta"][m], port["meta"][m]
        print("CC28_META|%s|ref_kind=%s_ref_n=%s|port_kind=%s_port_n=%s|order_equal=%s" % (
            m, r.get("kind"), r.get("count"), p.get("kind"), p.get("count"),
            r.get("names") == p.get("names")))
    # the __Field seventh-name gap, spelled out
    print("CC28_FIELD_GAP|ref=%s|port=%s|only_ref=%s" % (
        ref["meta"]["__Field"].get("names"), port["meta"]["__Field"].get("names"),
        sorted(set(ref["meta"]["__Field"].get("names") or []) -
               set(port["meta"]["__Field"].get("names") or []))))


if __name__ == "__main__":
    sys.exit(main())
