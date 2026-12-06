#!/usr/bin/env python3
"""CC-9 cause check: is /settings/communications hidden in the port because of routing code or permission data?

The port gates the Communication settings section on PermissionFlag::ConnectedAccounts
(front-core/src/access_context.rs:313), and that flag list arrives from
`currentUser.currentUserWorkspace.permissionFlags` (front-app/src/settings.rs:39). So before touching any
routing code this prints the live flag arrays from BOTH surfaces for the same account kind and says whether
CONNECTED_ACCOUNTS is present on each side.

Twenty exposes currentUser on two paths, so each side is probed at /metadata then /graphql and the path that
actually answers is stamped. Nothing about tokens or credentials is printed - only flag names.

  python3 perm-flags-compare.py            (needs the port server live on :3093)
"""
import json
import os
import subprocess
import sys
import urllib.request

ROOT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/front-ui"
QUERY = "query { currentUser { currentUserWorkspace { permissionFlags } } }"
CHECK = ["CONNECTED_ACCOUNTS", "AI_SETTINGS", "ROLES", "WORKSPACE_MEMBERS", "DATA_MODEL"]
PATHS = ["/metadata", "/graphql"]


def post(url, token, host=None):
    body = json.dumps({"query": QUERY}).encode()
    headers = {"content-type": "application/json", "authorization": f"Bearer {token}"}
    if host:
        headers["host"] = host
    req = urllib.request.Request(url, data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=20) as resp:
            raw, code = resp.read().decode("utf-8", "replace"), resp.status
    except Exception as exc:  # noqa: BLE001 - reporting the failure frame IS the result
        return {"http": "ERR", "err": type(exc).__name__}
    try:
        data = json.loads(raw)
    except Exception:
        return {"http": code, "unparsed": raw[:120]}
    if data.get("errors"):
        codes = sorted({str((e.get("extensions") or {}).get("code")) for e in data["errors"]})
        return {"http": code, "graphql_errors": codes}
    ws = (((data.get("data") or {}).get("currentUser") or {}).get("currentUserWorkspace") or {})
    flags = ws.get("permissionFlags")
    if flags is None:
        return {"http": code, "null_data": data.get("data") is None}
    return {"http": code, "flag_array": sorted(map(str, flags)), "count": len(flags)}


def flags_for(base, token, host=None):
    for path in PATHS:
        res = post(base + path, token, host)
        if "flag_array" in res:
            return path, res
        print(f"  tried {base}{path} -> http={res.get('http')} {json.dumps({k: v for k, v in res.items() if k != 'http'}, sort_keys=True)}")
    return None, {"failed": True}


def render(label, res):
    if "flag_array" not in res:
        print(f"{label}_FLAGS_UNAVAILABLE={json.dumps(res, sort_keys=True)}")
        return None
    flags = res["flag_array"]
    print(f"{label}_FLAG_COUNT={len(flags)}")
    for name in CHECK:
        print(f"{label}_{name}={'yes' if name in flags else 'no'}")
    print(f"{label}_FLAGS={','.join(flags)}")
    return flags


def main():
    port_file = "/tmp/fui-cc49-port-token.json"
    if not os.path.exists(port_file):
        print("PORT_TOKEN_MISSING=run-cc4-9.sh mints this first")
        sys.exit(3)
    port = json.load(open(port_file))
    base = port["origin"].replace("localhost", "127.0.0.1")
    ppath, p = flags_for(base, port["token"])
    print(f"PORT_PATH={ppath or 'none'}")
    port_flags = render("PORT", p)

    ref_creds = json.load(open("/tmp/nudge-ref-creds.json"))
    host = ref_creds["origin"].split("://", 1)[1]
    out = "/tmp/fui-cc49-ref-token.json"
    rc = subprocess.call(
        ["python3", f"{ROOT}/rust/tools/mint-reference-token.py", "/tmp/nudge-ref-creds.json", out],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    print(f"REF_MINT_RC={rc}")
    if rc != 0 or not os.path.exists(out):
        print("REF_FLAGS_SKIPPED=mint failed, the reference half is unknown")
        sys.exit(0)
    ref = json.load(open(out))
    token = ref.get("token") or ref.get("accessToken") or ""
    rpath, r = flags_for("http://127.0.0.1:3001", token, host=host)
    print(f"REF_PATH={rpath or 'none'} (host header {host})")
    ref_flags = render("REF", r)

    if port_flags is not None and ref_flags is not None:
        print(f"FLAGS_ONLY_IN_REFERENCE={','.join(sorted(set(ref_flags) - set(port_flags))) or 'none'}")
        print(f"FLAGS_ONLY_IN_PORT={','.join(sorted(set(port_flags) - set(ref_flags))) or 'none'}")
        print(f"CC9_IS_PERMISSION_DATA={'yes' if 'CONNECTED_ACCOUNTS' in set(ref_flags) - set(port_flags) else 'no'}")
    else:
        print("CC9_VERDICT=incomplete - one half has no flag array, so the cause is still unknown")


if __name__ == "__main__":
    main()
