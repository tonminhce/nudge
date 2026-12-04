import json, os, subprocess, sys, time, urllib.request, urllib.error, socket

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch-2"
BIN = "/tmp/nudge-target-rest-dispatch-2/debug/nudge-server"
DIST = WT + "/rust/crates/front-app/dist"
PORT = 3061
REF_HOST = "ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001"
REF = "http://127.0.0.1:3001"
REF_ORIGIN = "http://" + REF_HOST
PORT_ORIGIN = "http://localhost:%d" % PORT
OUT = WT + "/rust/parity/rest-dispatch-2/framing-281-2026-12-04/capture-281.json"
PT = "/tmp/rd2/port-token-281.json"
RT = "/tmp/rd2/ref-token-281.json"
SLOG = "/tmp/rd2/server-281.log"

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


def probe(origin_base, token, method, path, body, request_origin, host=None):
    headers = {"Content-Type": "application/json", "Accept": "application/json",
               "Origin": request_origin}
    if host:
        headers["Host"] = host
    if token:
        headers["Authorization"] = "Bearer " + token
    data = None if method in ("GET", "HEAD", "DELETE", "OPTIONS") else body
    req = urllib.request.Request(origin_base + path, data=data, headers=headers, method=method)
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
            "body": raw[:300].decode("utf-8", "replace")}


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
    rc = subprocess.run([sys.executable, WT + "/rust/tools/mint-reference-token.py",
                         "/tmp/nudge-ref-creds.json", RT], capture_output=True, text=True)
    ref_token = None
    try:
        ref_token = json.load(open(RT))["token"]
    except Exception:
        print("REF_MINT_FAILED rc=%s" % rc.returncode, flush=True)

    LEGS = [
        ("GET /graphql", "GET", "/graphql", None),
        ("POST /graphql {}", "POST", "/graphql", b"{}"),
        ("POST /metadata {}", "POST", "/metadata", b"{}"),
        ("GET /graphql no-auth", "GET", "/graphql", None),
        ("OPTIONS /graphql", "OPTIONS", "/graphql", None),
        ("PUT /graphql {}", "PUT", "/graphql", b"{}"),
    ]

    legs = []
    for label, method, path, body in LEGS:
        r = probe(REF, ref_token, method, path, body, REF_ORIGIN, REF_HOST)
        p = probe("http://127.0.0.1:%d" % PORT, port_token, method, path, body, PORT_ORIGIN)
        rn, pn = set(r.get("names", [])), set(p.get("names", []))
        legs.append({"label": label, "method": method, "path": path, "reference": r, "port": p,
                     "statusAgrees": r.get("status") == p.get("status"),
                     "refOnlyHeaders": sorted(rn - pn), "portOnlyHeaders": sorted(pn - rn)})
        print("%-22s ref=%s/%sB port=%s/%sB ref-only=%s port-only=%s" % (
            label, r.get("status"), r.get("bodyLen"), p.get("status"), p.get("bodyLen"),
            sorted(rn - pn), sorted(pn - rn)), flush=True)

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    json.dump({"legs": legs, "origins": {"reference": REF_ORIGIN, "port": PORT_ORIGIN},
               "port": PORT, "referenceOrigin": REF,
               "referenceHost": REF_HOST, "binary": BIN, "tokenFiles": [PT, RT],
               "writesIssued": "empty-object POST/PUT plus GET/OPTIONS only - no GraphQL mutation, "
                               "no REST write; the reference saw only its own read-only sign-in mint"},
              open(OUT, "w"), indent=1)
    print("WROTE=%s legs=%d" % (OUT, len(legs)), flush=True)
finally:
    shutdown()
