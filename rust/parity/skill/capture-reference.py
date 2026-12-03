#!/usr/bin/env python3
"""Capture the reference skill surface, read-only, on both GraphQL planes.

Writes reference-*.json artifacts under rust/parity/skill/. Never prints a token.
"""

import json
import os
import sys
import urllib.error
import urllib.request

TOKEN_FILE = "/tmp/skill-plane-ref-token.json"
OUT_DIR = os.path.dirname(os.path.abspath(__file__))
ROOTS = ["skill", "skills", "createSkill", "updateSkill", "deleteSkill",
         "activateSkill", "deactivateSkill"]
SKILL_FIELDS = ["id", "name", "label", "icon", "description", "content",
                "isSystem", "isActive", "applicationId", "createdAt",
                "updatedAt", "isCustom"]


def main():
    state = json.load(open(TOKEN_FILE))
    origin = state["origin"]
    token = state["token"]
    host = origin.split("://", 1)[1]
    base = "http://127.0.0.1" + host.split(".localhost", 1)[1]

    def call(plane, query, variables=None):
        body = {"query": query}
        if variables is not None:
            body["variables"] = variables
        req = urllib.request.Request(
            base + plane,
            data=json.dumps(body).encode(),
            headers={
                "content-type": "application/json",
                "authorization": "Bearer " + token,
                "host": host,
                "origin": origin,
            },
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=60) as response:
                return response.status, json.loads(response.read().decode())
        except urllib.error.HTTPError as error:
            raw = error.read().decode("utf8", "replace")
            try:
                return error.code, json.loads(raw)
            except ValueError:
                return error.code, {"raw": raw[:400]}
        except Exception as error:  # noqa: BLE001
            return None, {"transport-error": str(error)[:200]}

    out = {"origin": origin, "planes": {}}

    for plane in ["/metadata", "/graphql"]:
        plane_out = {"introspect_type": {}, "root_presence": {}, "root_shapes": {}}
        status, body = call(
            plane,
            "query { __type(name: \"Skill\") { name kind "
            "fields(includeDeprecated: true) { name type { kind name ofType "
            "{ kind name ofType { kind name } } } isDeprecated deprecationReason } } }",
        )
        plane_out["introspect_type"] = {"status": status, "body": body}
        out["planes"][plane] = plane_out

    json.dump(out, open(os.path.join(OUT_DIR, "reference-metadata-type.json"), "w"),
              indent=2, sort_keys=True)

    probes = {}
    for plane in ["/metadata", "/graphql"]:
        probes[plane] = {}
        fields = " ".join(SKILL_FIELDS)
        status, body = call(plane, "query { skills { %s } }" % fields)
        probes[plane]["skills"] = {"status": status, "body": body}
        status, body = call(plane, 'query { skill(id: "00000000-0000-4000-8000-000000000000") { %s } }' % fields)
        probes[plane]["skill"] = {"status": status, "body": body}
        status, body = call(
            plane,
            "mutation { createSkill(input: { name: \"\", label: \"\", content: \"\" }) { id } }",
        )
        probes[plane]["createSkill-empty-input"] = {"status": status, "body": body}
        status, body = call(
            plane,
            'mutation { updateSkill(input: { id: "00000000-0000-4000-8000-000000000000", label: "x" }) { id } }',
        )
        probes[plane]["updateSkill-missing"] = {"status": status, "body": body}
        status, body = call(
            plane,
            'mutation { deleteSkill(id: "00000000-0000-4000-8000-000000000000") { id } }',
        )
        probes[plane]["deleteSkill-missing"] = {"status": status, "body": body}
        status, body = call(
            plane,
            'mutation { activateSkill(id: "00000000-0000-4000-8000-000000000000") { id } }',
        )
        probes[plane]["activateSkill-missing"] = {"status": status, "body": body}
        status, body = call(
            plane,
            'mutation { deactivateSkill(id: "00000000-0000-4000-8000-000000000000") { id } }',
        )
        probes[plane]["deactivateSkill-missing"] = {"status": status, "body": body}

    json.dump({"origin": origin, "probes": probes},
              open(os.path.join(OUT_DIR, "reference-probes.json"), "w"),
              indent=2, sort_keys=True)

    summary = {}
    for plane in probes:
        for root in probes[plane]:
            body = probes[plane][root]["body"]
            code = None
            if isinstance(body, dict) and body.get("errors"):
                ext = body["errors"][0].get("extensions") or {}
                code = ext.get("code")
            elif isinstance(body, dict) and body.get("data"):
                code = "DATA"
            summary["%s %s" % (plane, root)] = {
                "http": probes[plane][root]["status"],
                "verdict": code,
            }
    print(json.dumps(summary, indent=2, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
