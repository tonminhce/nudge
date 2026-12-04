import json, os, subprocess, sys, time, urllib.request, urllib.error, socket

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch-2"
BIN = "/tmp/nudge-target-rest-dispatch-2/debug/nudge-server"
DIST = WT + "/rust/crates/front-app/dist"
PORT = 3062
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
REF = "http://127.0.0.1:3001"
REF_ORIGIN = "http://" + REF_HOST
PORT_ORIGIN = "http://localhost:%d" % PORT
OUT = WT + "/rust/parity/rest-dispatch-2/framing-281-2026-12-04/capture-281-differ-shaped.json"
PT = "/tmp/rd2/port-token-281b.json"
RT = "/tmp/rd2/ref-token-281b.json"
SLOG = "/tmp/rd2/server-281b.log"

env = {}
for line in open("/tmp/nudge-server.env"):
    line = line.strip()
    if "=" in line and not line.startswith("#"):
        k, v = line.split("=", 1)
        env[k] = v
env["NODE_PORT"] = str(PORT)
env["SERVER_URL"] = "http://127.0.0.1:%d" % PORT
env["FRONTEND_URL"] = PORT_ORIGIN
env["NUDGE_FRONTEND_DIST"] = DIST
env["SKIP_MIGRATIONS"] = "true"

proc = subprocess.Popen([BIN], env=env, stdout=open(SLOG, "w"), stderr=subprocess.STDOUT)


def shutdown():
    proc.terminate()
    try:
        proc.wait(timeout=15)
    except Exception:
        proc.kill()
    print("SERVER_STOPPED rc=%s" % proc.returncode, flush=True)


def probe(base, token, method, path, body, origin, host=None, ctype=None):
    """Mirrors api-surface-diff.py framing_headers: Origin + Authorization, and nothing else
    unless ctype is asked for. The differ sends no Content-Type, which changes the reference's
    answer, so both shapes are recorded."""
    headers = {"Origin": origin}
    if token:
        headers["Authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    if ctype:
        headers["Content-Type"] = ctype
    req = urllib.request.Request(base + path, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=45) as r:
            raw, status, msg = r.read(), r.status, r.headers
    except urllib.error.HTTPError as e:
        raw, status, msg = e.read(), e.code, e.headers
    except Exception as e:
        return {"error": str(e)[:200], "names": [], "bodyLen": 0}
    pairs = [(k.lower(), v) for (k, v) in msg.items()]
    return {"status": status, "headers": dict(pairs), "names": sorted({k for (k, _) in pairs}),
            "bodyLen": len(raw), "declaredLength": dict(pairs).get("content-length"),
            "contentType": dict(pairs).get("content-type"),
            "allow": dict(pairs).get("allow"),
            "body": raw[:400].decode("utf-8", "replace")}


try:
    ready = 0
    for _ in range(25):
        try:
            socket.create_connection(("127.0.0.1", PORT), 2).close()
            ready = 1
            break
        except OSError:
            time.sleep(2)
    print("PORT_READY=%d pid=%d" % (ready, proc.pid), flush=True)
    if not ready:
        print("SERVER_LOG_TAIL:", open(SLOG).read()[-400:], flush=True)
        sys.exit(1)

    subprocess.run([sys.executable, WT + "/rust/tools/mint-port-token.py",
                    "http://localhost:%d" % PORT, PT], capture_output=True, text=True)
    port_token = json.load(open(PT))["token"]
    subprocess.run([sys.executable, WT + "/rust/tools/mint-reference-token.py",
                    "/tmp/nudge-ref-creds.json", RT], capture_output=True, text=True)
    ref_token = json.load(open(RT))["token"]

    # (label, method, path, body, content-type) - the first three are the ledger's open rows.
    LEGS = [
        ("framing:GET /graphql", "GET", "/graphql", None, None),
        ("framing:POST /graphql", "POST", "/graphql", b"{}", None),
        ("framing:POST /metadata", "POST", "/metadata", b"{}", None),
        ("ctrl:POST /graphql +json", "POST", "/graphql", b"{}", "application/json"),
        ("ctrl:POST /metadata +json", "POST", "/metadata", b"{}", "application/json"),
        ("ctrl:PUT /graphql", "PUT", "/graphql", b"{}", None),
        ("ctrl:GET /metadata", "GET", "/metadata", None, None),
        ("ctrl:POST /rest/companies", "POST", "/rest/companies", b"{}", None),
    ]

    legs = []
    for label, method, path, body, ctype in LEGS:
        r = probe(REF, ref_token, method, path, body, REF_ORIGIN, REF_HOST, ctype)
        p = probe("http://127.0.0.1:%d" % PORT, port_token, method, path, body, PORT_ORIGIN, None, ctype)
        rn, pn = set(r.get("names", [])), set(p.get("names", []))
        legs.append({"label": label, "method": method, "path": path, "contentType": ctype,
                     "reference": r, "port": p,
                     "statusAgrees": r.get("status") == p.get("status"),
                     "bodyAgrees": r.get("body") == p.get("body"),
                     "allowRef": r.get("allow"), "allowPort": p.get("allow"),
                     "refOnlyHeaders": sorted(rn - pn), "portOnlyHeaders": sorted(pn - rn)})
        print("%-26s ref=%s/%sB allow=%r | port=%s/%sB allow=%r | ref-only=%s" % (
            label, r.get("status"), r.get("bodyLen"), r.get("allow"),
            p.get("status"), p.get("bodyLen"), p.get("allow"), sorted(rn - pn)), flush=True)
        print("   ref body : %s" % str(r.get("body"))[:200], flush=True)
        print("   port body: %s" % str(p.get("body"))[:200], flush=True)

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    json.dump({"legs": legs, "requestShape": "api-surface-diff.py framing_headers: Origin + "
               "Authorization only, no Content-Type/Accept (that is why these bodies differ from a "
               "content-typed probe)",
               "origins": {"reference": REF_ORIGIN, "port": PORT_ORIGIN}, "port": PORT,
               "referenceOrigin": REF, "referenceHost": REF_HOST, "binary": BIN,
               "tokenFiles": [PT, RT],
               "writesIssued": "empty-object POST/PUT plus GET/OPTIONS only - no GraphQL mutation "
                               "and no REST write against the reference"},
              open(OUT, "w"), indent=1)
    print("WROTE=%s legs=%d" % (OUT, len(legs)), flush=True)
finally:
    shutdown()
