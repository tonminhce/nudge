#!/usr/bin/env python3
"""Mint an access token against a Nudge port server and store it 0600.

Usage: python3 rust/tools/perf-mint-token.py --origin http://127.0.0.1:3000 \
    --workspace-id <id> --out /tmp/nudge-token-perf.json

Reads the parity credentials from NUDGE_CREDS (default /tmp/nudge-parity-creds.json)
and never prints the token.
"""

import argparse
import json
import os
import urllib.error
import urllib.request


def post(url, payload, host=None):
    headers = {"Content-Type": "application/json"}
    if host:
        headers["Host"] = host
    request = urllib.request.Request(
        url,
        data=json.dumps(payload).encode(),
        headers=headers,
        method="POST",
    )
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.loads(response.read())


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--origin", required=True)
    parser.add_argument("--workspace-id")
    parser.add_argument("--creds", default=os.environ.get("NUDGE_CREDS", "/tmp/nudge-parity-creds.json"))
    parser.add_argument("--out", default="/tmp/nudge-token-perf.json")
    parser.add_argument("--host-header", default=os.environ.get("NUDGE_HOST_HEADER"))
    args = parser.parse_args()

    creds = json.load(open(args.creds))
    body = {"email": creds["email"], "password": creds["password"]}
    if args.workspace_id:
        body["workspaceId"] = args.workspace_id
    try:
        login = post(f"{args.origin}/auth/login-token", body, args.host_header)
        tokens = post(
            f"{args.origin}/auth/tokens",
            {"loginToken": login["loginToken"], "workspaceId": login.get("workspaceId") or args.workspace_id},
            args.host_header,
        )
    except urllib.error.HTTPError as error:
        print("mint failed:", error.code, error.read()[:160].decode("utf8", "replace"))
        return 1

    workspace_id = login.get("workspaceId") or args.workspace_id
    with open(args.out, "w") as handle:
        json.dump(
            {
                "origin": args.origin,
                "token": tokens["accessToken"],
                "refreshToken": tokens.get("refreshToken"),
                "workspaceId": workspace_id,
                "hostHeader": args.host_header,
            },
            handle,
        )
    os.chmod(args.out, 0o600)
    print("minted token for", args.origin, "workspace", workspace_id, "->", args.out)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
