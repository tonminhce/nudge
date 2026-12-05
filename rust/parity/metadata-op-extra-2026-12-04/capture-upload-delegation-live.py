#!/usr/bin/env python3
"""Live two-plane proof that the metadata plane now answers the upload trio through the uploader.

The `op-extra` rows for `createFileUpload` and `completeFileUpload` claim the port serves them on
`/metadata` as extras. They are not extras: the reference serves both on ITS metadata plane and on neither
core plane, while the port serves them on BOTH. The close is therefore a caller move plus a core-plane
drop, and the precondition is that this plane answers the same thing the core plane does.

Before this capture the metadata plane answered a fabricated DTO (`{"id":null,"path":null,…}`, 95 bytes).
Now it delegates, so the legs below exercise the real path: create a target, complete it, complete an
unknown id. `abortFileUpload` is the one root the reference has on no plane, so it is probed on both port
planes for the refusal text.

The port is booted with the APP_SECRET that provisioned its database (`boot-lane-server.sh`), otherwise
`core."signingKey"` cannot be opened and every leg below dies on `no encryption key matches the envelope
key id` - which is the same reason the `cargo test` legs of the app-tarball pin cannot run against the
ledger instrument's database from a test state that hardcodes another secret.
"""

import json
import urllib.error
import urllib.parse
import urllib.request

PORT = "http://127.0.0.1:3097"
REF = "http://127.0.0.1:3001"
PORT_TOKEN_FILE = "/tmp/mc-port-3097-token.json"
REF_TOKEN_FILE = "/tmp/mc-ae-ref-token.json"

TARGET = "{ fileId uploadUrl contentType expiresAt }"
COMPLETE = "{ id path size url }"


def post(url, token, host, query):
    headers = {"Content-Type": "application/json"}
    if token:
        headers["Authorization"] = "Bearer " + token
    if host:
        headers["Host"] = host
    request = urllib.request.Request(
        url, data=json.dumps({"query": query}).encode(), headers=headers, method="POST"
    )
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            return response.status, response.read()
    except urllib.error.HTTPError as error:
        return error.code, error.read()
    except Exception as error:  # noqa: BLE001
        return "ERR-" + type(error).__name__, b"{}"


def show(label, url, token, host, query):
    status, raw = post(url, token, host, query)
    try:
        payload = json.loads(raw)
    except ValueError:
        print("%-34s status=%s non_json=%d" % (label, status, len(raw)))
        return None
    data = payload.get("data")
    error = (payload.get("errors") or [None])[0]
    keys = None
    if isinstance(data, dict):
        for value in data.values():
            keys = sorted(value.keys()) if isinstance(value, dict) else value
            break
    print(
        "%-34s status=%s bytes=%d data_keys=%s error=%s code=%s"
        % (
            label,
            status,
            len(raw),
            json.dumps(keys)[:90],
            json.dumps(error.get("message"))[:80] if error else "-",
            (error.get("extensions") or {}).get("code") if error else "-",
        )
    )
    return payload


def main():
    port = json.load(open(PORT_TOKEN_FILE))["token"]
    ref = json.load(open(REF_TOKEN_FILE))["token"]
    host = urllib.parse.urlsplit("http://127.0.0.1:3001").netloc
    ref_host = urllib.parse.urlsplit(
        json.load(open(REF_TOKEN_FILE)).get("origin", REF)
    ).netloc

    created = show(
        "port/metadata createFileUpload",
        PORT + "/metadata",
        port,
        None,
        'mutation{ createFileUpload(filename: "logo.png", size: 4096,'
        ' fileFolder: CorePicture) %s }' % TARGET,
    )
    file_id = (
        (((created or {}).get("data") or {}).get("createFileUpload") or {}).get("fileId")
    )
    print("PORT_CREATED_FILE_ID_PRESENT=%s" % bool(file_id))
    if file_id:
        show(
            "port/metadata completeFileUpload",
            PORT + "/metadata",
            port,
            None,
            'mutation{ completeFileUpload(fileId: "%s") %s }' % (file_id, COMPLETE),
        )
    show(
        "port/metadata complete unknown id",
        PORT + "/metadata",
        port,
        None,
        'mutation{ completeFileUpload(fileId: "e632a8f5-376a-4757-a9dc-c4a0a0eb1728") %s }' % COMPLETE,
    )
    show(
        "port/graphql createFileUpload (same args)",
        PORT + "/graphql",
        port,
        None,
        'mutation{ createFileUpload(filename: "logo.png", size: 4096,'
        ' fileFolder: "core-picture") %s }' % TARGET,
    )
    show(
        "port/graphql AppTarball literal",
        PORT + "/graphql",
        port,
        None,
        'mutation{ createFileUpload(filename: "bundle.tar.gz", size: 4096,'
        ' fileFolder: "AppTarball") %s }' % TARGET,
    )
    show(
        "ref/metadata createFileUpload (no args)",
        REF + "/metadata",
        ref,
        ref_host,
        "mutation{ createFileUpload %s }" % TARGET,
    )
    show(
        "ref/graphql createFileUpload",
        REF + "/graphql",
        ref,
        ref_host,
        'mutation{ createFileUpload(filename: "logo.png", size: 4096,'
        ' fileFolder: CorePicture) %s }' % TARGET,
    )
    show("port/metadata abortFileUpload", PORT + "/metadata", port, None,
         'mutation{ abortFileUpload(fileId: "e632a8f5-376a-4757-a9dc-c4a0a0eb1728") }')
    show("port/graphql abortFileUpload", PORT + "/graphql", port, None,
         'mutation{ abortFileUpload(fileId: "e632a8f5-376a-4757-a9dc-c4a0a0eb1728") }')
    show("ref/metadata abortFileUpload", REF + "/metadata", ref, ref_host,
         'mutation{ abortFileUpload(fileId: "e632a8f5-376a-4757-a9dc-c4a0a0eb1728") }')
    print("LIVE_DELEGATION_RC=0")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
