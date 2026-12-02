#!/usr/bin/env python3
import json, urllib.request, urllib.error

def loopback(origin):
    host = origin.split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        return "http://127.0.0.1" + host.split(".localhost", 1)[-1], host
    return origin, None

def post(url, token, host, query):
    headers = {"Content-Type": "application/json"}
    if host: headers["Host"] = host
    if token: headers["Authorization"] = "Bearer " + token
    req = urllib.request.Request(url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        try: return e.code, json.loads(e.read().decode())
        except Exception: return e.code, {"_raw": "x"}
    except Exception as e:
        return 0, {"_transport": str(e)[:200]}

ref = json.load(open("/tmp/ref-token-creds.json"))
origin, host = loopback(ref["origin"])

for plane, path in (("metadata", "/metadata"), ("core", "/graphql")):
    url = origin + path
    for kind in ("Query", "Mutation", "Subscription"):
        q = '{ __type(name: "%s") { fields { name } } }' % kind
        st, body = post(url, ref["token"], host, q)
        fields = (((body.get("data") or {}).get("__type") or {}).get("fields")) or []
        names = [f["name"] for f in fields]
        print("%-9s %-12s http=%s total=%d" % (plane, kind, st, len(names)))
        ai = [n for n in names if any(k in n.lower() for k in ("agent","chat","ai","tool","inbox","run","generate","thread","usage","credits","model","systemprompt","setupchat"))]
        print("   AI-ish(%d): %s" % (len(ai), ", ".join(sorted(ai))))
