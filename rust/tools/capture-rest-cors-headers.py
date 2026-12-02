#!/usr/bin/env python3
"""Capture the CORS response headers of the REST legs on both sides.

Usage: python3 rust/tools/capture-rest-cors-headers.py [port-base] [out-json]

Read-only by construction: every request is a GET or an OPTIONS, never a write, so
nothing can land in the reference database. Both legs receive the same Origin header,
the same path list, and the same recorded fields, so the comparison is a pair rather
than two independent readings. The reference base is fixed at 127.0.0.1:3001.

The artifact answers one question: does the port answer a cross-origin request with the
reference's access-control-* set? The port wires no CORS middleware anywhere, so the
expected finding is a header-set difference on every leg rather than a per-route bug.
"""

import json
import os
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request

REFERENCE_BASE = os.environ.get("REFERENCE_BASE", "http://127.0.0.1:3001")
ORIGIN = os.environ.get("CORS_PROBE_ORIGIN", "http://localhost:3000")
TRACKED = ("access-control-allow-origin", "access-control-allow-credentials",
           "access-control-allow-methods", "access-control-allow-headers",
           "access-control-max-age", "vary")
# Credential-less reads plus the preflight the browser sends before a cross-origin POST.
PATHS = ["/client-config", "/.well-known/api-catalog", "/healthz", "/graphql", "/metadata"]


def record(base, path, method):
    request = urllib.request.Request(
        urllib.parse.urljoin(base.rstrip("/") + "/", path.lstrip("/")),
        headers={"Origin": ORIGIN, "Access-Control-Request-Method": "POST"}
        if method == "OPTIONS" else {"Origin": ORIGIN},
        method=method,
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            headers, status = response.headers, response.status
    except urllib.error.HTTPError as error:
        headers, status = error.headers, error.code
    except OSError as error:
        return {"method": method, "path": path, "error": str(error)}
    return {
        "method": method,
        "path": path,
        "status": status,
        "headers": {k.lower(): v for k, v in headers.items() if k.lower() in TRACKED},
    }


def main():
    port_base = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:3023"
    out = sys.argv[2] if len(sys.argv) > 2 else os.path.join(
        os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
        "rust/parity/backend/rest-cors-headers-2026-12-03.json",
    )
    legs = []
    for method in ("GET", "OPTIONS"):
        for path in PATHS:
            port_leg = record(port_base, path, method)
            reference_leg = record(REFERENCE_BASE, path, method)
            port_keys = sorted(port_leg.get("headers", {}))
            reference_keys = sorted(reference_leg.get("headers", {}))
            legs.append({
                "method": method,
                "path": path,
                "port": port_leg,
                "reference": reference_leg,
                "differs": port_keys != reference_keys
                or port_leg.get("headers") != reference_leg.get("headers"),
                "portOnly": sorted(set(port_keys) - set(reference_keys)),
                "referenceOnly": sorted(set(reference_keys) - set(port_keys)),
            })
    differing = [leg for leg in legs if leg["differs"]]
    artifact = {
        "origin": ORIGIN,
        "portBase": port_base,
        "referenceBase": REFERENCE_BASE,
        "tracked": list(TRACKED),
        "legs": len(legs),
        "differingLegs": len(differing),
        "referenceHeaderNames": sorted({k for leg in legs for k in leg["reference"].get("headers", {})}),
        "portHeaderNames": sorted({k for leg in legs for k in leg["port"].get("headers", {})}),
        "rows": differing,
    }
    with open(out, "w", encoding="utf8") as handle:
        json.dump(artifact, handle, indent=1, sort_keys=True)
    print("legs %d differing %d" % (artifact["legs"], artifact["differingLegs"]))
    print("reference emits: %s" % (artifact["referenceHeaderNames"] or "-"))
    print("port emits:      %s" % (artifact["portHeaderNames"] or "-"))
    print("artifact: %s" % out)
    return 0


if __name__ == "__main__":
    sys.exit(main())
