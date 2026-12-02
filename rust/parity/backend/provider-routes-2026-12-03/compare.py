#!/usr/bin/env python3
"""Compare reference-leg vs port-leg captures, normalizing config-dependent bases."""

import json
import re
import sys

ref = json.load(open(sys.argv[1]))["rows"]
port = json.load(open(sys.argv[2]))["rows"]
REF_WS = sys.argv[3]
PORT_WS = sys.argv[4]
ORIGIN = re.compile(r"https?://[^/ ]+")


def norm(value, ws):
    if value is None:
        return None
    text = ORIGIN.sub("<ORIGIN>", value)
    if ws:
        text = text.replace(ws, "<WS>")
    return text


def fields(row, ws):
    for leg in ("unauth", "authed"):
        d = row.get(leg)
        if not d:
            continue
    return None


def pick(row, leg, key):
    d = row.get(leg)
    if not d:
        return None
    return d.get(key)


by_case = {r["case"]: r for r in port}
lines = []
diffs = 0
for r in ref:
    case = r["case"]
    p = by_case[case]
    ru, pu = r["unauth"], p["unauth"]
    r_status, p_status = ru.get("status"), pu.get("status")
    r_ct, p_ct = norm(ru.get("content-type"), None), norm(pu.get("content-type"), None)
    r_loc, p_loc = norm(ru.get("location"), None), norm(pu.get("location"), None)
    r_body, p_body = norm(ru.get("body"), REF_WS), norm(pu.get("body"), PORT_WS)
    r_cache, p_cache = norm(ru.get("cache-control"), None), norm(pu.get("cache-control"), None)
    same = (r_status == p_status and r_ct == p_ct and r_loc == p_loc
            and r_body == p_body and r_cache == p_cache)
    authed_same = True
    if r.get("authed") and p.get("authed"):
        au, ap = r["authed"], p["authed"]
        authed_same = (norm(au.get("body"), REF_WS) == norm(ap.get("body"), PORT_WS)
                       and au.get("status") == ap.get("status"))
    verdict = "MATCH" if (same and authed_same) else "DIFF"
    if verdict == "DIFF":
        diffs += 1
    detail = ""
    if verdict == "DIFF":
        detail = ("ref_ct=%s port_ct=%s | rbody=%s pbody=%s | rloc=%s ploc=%s" % (
            r_ct, p_ct, (r_body or "")[:140], (p_body or "")[:140], r_loc, p_loc))
    lines.append((case, r["method"], r["path"] + (r["query"] or ""), str(r_status),
                  str(p_status), verdict, detail))

with open(sys.argv[5], "w") as fh:
    fh.write("case | method | path | ref | port | verdict\n")
    for c, m, pth, rs, ps, v, detail in lines:
        fh.write("%s | %s | %s | %s | %s | %s\n" % (c, m, pth, rs, ps, v))
        if detail:
            fh.write("    " + detail + "\n")
print("diffs:", diffs, "of", len(lines))
