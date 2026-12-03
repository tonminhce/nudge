#!/usr/bin/env python3
"""Read-only capture of the deployment premise behind ledger #270.

The disabled contract depends on which logic-function driver the reference
instance selects, and that is decided by two environment values, so both are
recorded here along with the workflow-action feature flags the instance serves.
Nothing in this script writes: two `printenv` reads against the container and
one GET of the public client-config document. No token value is stored.
"""

import json
import os
import re
import subprocess
import urllib.request

REF_ORIGIN = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")
REF_TOKEN_FILE = os.environ.get("REF_TOKEN_FILE", "/tmp/ref-token-creds.json")
CONTAINER = os.environ.get("NUDGE_REF_CONTAINER", "twenty-ref")
OUT = os.path.join(
    os.path.dirname(os.path.abspath(__file__)), "reference-config-270.json"
)

DRIVER_KEYS = ["NODE_ENV", "LOGIC_FUNCTION_TYPE"]
FLAG_MATCH = re.compile(r"mcp|logic|chat_inbox", re.I)


def printenv(key):
    proc = subprocess.run(
        ["docker", "exec", CONTAINER, "printenv", key],
        capture_output=True,
        text=True,
    )
    return {
        "key": key,
        "present": proc.returncode == 0,
        "value": proc.stdout.strip() if proc.returncode == 0 else None,
        "rc": proc.returncode,
    }


def client_config_flags():
    with open(REF_TOKEN_FILE) as handle:
        token = json.load(handle)["token"]
    request = urllib.request.Request(
        f"{REF_ORIGIN}/client-config",
        headers={"Authorization": f"Bearer {token}"},
    )
    with urllib.request.urlopen(request, timeout=30) as response:
        body = json.load(response)

    flags = [
        flag.get("key") if isinstance(flag, dict) else flag
        for flag in body.get("publicFeatureFlags") or []
    ]
    return {
        "endpoint": "/client-config publicFeatureFlags",
        "flagCount": len(flags),
        "flags": sorted(name for name in flags if isinstance(name, str)),
        "matching": sorted(
            name for name in flags if isinstance(name, str) and FLAG_MATCH.search(name)
        ),
        "isMcpServersEnabled": "IS_MCP_SERVERS_ENABLED" in flags,
        "appVersion": body.get("appVersion"),
        "canManageFeatureFlags": body.get("canManageFeatureFlags"),
    }


def main():
    capture = {
        "container": CONTAINER,
        "origin": REF_ORIGIN,
        "readOnly": True,
        "driverEnv": [printenv(key) for key in DRIVER_KEYS],
    }

    try:
        capture["flags"] = client_config_flags()
    except Exception as error:
        capture["flags"] = {"error": type(error).__name__, "detail": str(error)}

    with open(OUT, "w") as handle:
        json.dump(capture, handle, indent=1, sort_keys=True)

    print(f"WROTE={OUT}")
    print(json.dumps(capture["driverEnv"], indent=1))
    print(json.dumps(capture["flags"], indent=1))


if __name__ == "__main__":
    main()
