#!/usr/bin/env python3
"""Census of declared HTTP routes on the port versus the Twenty reference.

Both legs come from route declarations (axum `.route()` calls on the port,
`@Controller`/`@Get` decorators upstream) so the counts do not depend on which
routes a probe happens to reach. Writes a machine-readable artifact under
rust/parity/backend.
"""

import importlib.util
import json
import os
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
DIFFER = os.path.join(HERE, "api-surface-diff.py")

REFERENCE_ORIGIN = os.environ.get("NUDGE_REF_ORIGIN", "http://127.0.0.1:3001")

CLUSTERS = (
    ("/.well-known", "wellKnown"),
    ("/oauth", "oauthAuthorizationServer"),
    ("/auth/apps", "connectionProvider"),
    ("/apps", "connectionProvider"),
    ("/auth/google-apis", "providerApis"),
    ("/auth/microsoft-apis", "providerApis"),
    ("/auth/oauth-propagator", "providerApis"),
    ("/auth/redirect", "providerApis"),
    ("/emailing", "emailing"),
    ("/webhooks", "webhooks"),
    ("/cloudflare", "webhooks"),
    ("/app/", "billing"),
    ("/rest", "restAliases"),
    ("/open-api", "openApi"),
    ("/client-config", "discovery"),
    ("/mcp", "discovery"),
    ("/application-registration-claim", "discovery"),
)


def cluster(path):
    for prefix, name in CLUSTERS:
        if path.startswith(prefix):
            return name
    return "unclustered"


def load_differ():
    spec = importlib.util.spec_from_file_location("api_surface_diff", DIFFER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def probe_reference(differ, paths):
    """GET only — the reference is read-only, so verbs that mutate are never probed."""
    served = {}
    shell = []
    for path in paths:
        status, body = differ.get(REFERENCE_ORIGIN + path, None)
        if status != 404 and not differ.is_spa_shell(body):
            served[path] = status
        elif differ.is_spa_shell(body):
            shell.append(path)
    return served, shell


def main():
    differ = load_differ()
    port = differ.collect_port_routes()
    reference = differ.collect_reference_routes()
    ref_only = sorted(set(reference) - set(port))
    port_only = sorted(set(port) - set(reference))
    served, shell = probe_reference(differ, port_only)
    grouped = {}
    for path in ref_only:
        grouped.setdefault(cluster(path), []).append(path)
    payload = {
        "measured": datetime.now(timezone.utc).isoformat(timespec="seconds"),
        "method": (
            "route declarations: axum .route() strings under crates/server/src versus "
            "@Controller/@Get/@Post decorators under the pinned twenty-server src, with ApiPath "
            "enum values and template literals resolved, {path: [...], version: ...} option "
            "objects read from the path value only, and :param/* routes excluded from both sides"
        ),
        "upstreamSource": differ.UPSTREAM_SRC,
        "portDeclared": len(port),
        "referenceDeclared": len(reference),
        "overlap": sorted(set(port) & set(reference)),
        "referenceOnlyCount": len(ref_only),
        "portOnlyCount": len(port_only),
        "referenceOnly": ref_only,
        "referenceOnlyFiles": {path: reference[path].get("file") for path in ref_only},
        "referenceOnlyMethods": {path: sorted(reference[path].get("methods", []))
                                 for path in ref_only},
        "referenceOnlyGrouped": grouped,
        "portOnly": port_only,
        "portOnlyReferenceServed": served,
        "portOnlyReferenceShell": shell,
        "portOnlyReferenceNotFound": [path for path in port_only
                                      if path not in served and path not in shell],
        "notes": [
            "A bare @Controller(ApiPath.X) contributes the enum value as its base; a template "
            "literal such as `${ApiPath.Auth}/apps` contributes only the resolved literal, so "
            "/auth/apps handlers do not also produce /auth routes.",
            "Multi-alias controllers legitimately declare several bases for the same handlers, so "
            "a reference-only path can be the cross product of an alias list rather than a gap.",
            "Declaration equality says a path exists, not that its contract matches. Route rows "
            "close with a two-sided capture of the response, not with a router entry.",
            "Not probed against the read-only reference: POST /oauth/register, POST /webhooks/"
            "stripe and the large GET /open-api/* documents.",
            "The port-only leg is probed with GET only (the reference is never sent a mutating "
            "verb), so a path is counted as served when the reference answers something other than "
            "404 and other than the SPA shell. A templated path cannot be probed literally: the "
            "braces go out as-is, so any served/shell answer for it says nothing about a route. "
            "Measured 2026-12-02 the only non-404 non-shell answers were /graphql (200, mounted "
            "outside any @Controller) and /file/{folder}/{id} (403, literal braces).",
        ],
    }
    out = os.path.join(os.path.dirname(HERE), "parity", "backend",
                       "rest-route-surface-%s.json" % datetime.now(timezone.utc).strftime("%Y-%m-%d"))
    with open(out, "w") as handle:
        json.dump(payload, handle, indent=2, sort_keys=True)
        handle.write("\n")
    print("port %d ref %d overlap %d refOnly %d portOnly %d" % (
        payload["portDeclared"], payload["referenceDeclared"], len(payload["overlap"]),
        len(ref_only), len(port_only)))
    print("port-only probed with GET: served %s shell %d not-found %d" % (
        ", ".join("%s(%s)" % (path, status) for path, status in sorted(served.items())),
        len(shell), len(payload["portOnlyReferenceNotFound"])))
    print("groups", ", ".join("%s %d" % (k, len(v)) for k, v in sorted(grouped.items())))
    print("unclustered", grouped.get("unclustered"))
    print("wrote", out)


if __name__ == "__main__":
    main()
