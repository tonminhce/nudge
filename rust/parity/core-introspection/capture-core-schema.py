#!/usr/bin/env python3
"""Two-sided capture of the CORE-plane introspection contract (ledger #276/#277/#278).

Every request is a read: only ``__schema`` and ``__type`` documents go on the wire, and the
reference database is never written.

  python3 capture-core-schema.py <ref-token> <port-token> <port-base> <build-label> <out-json>
      [<var-coercion-json> [<ref-only-types-json>]]

The reference answers on 127.0.0.1:3001 behind the app-origin Host header. The port answers on
``<port-base>``, and ``<build-label>`` names the binary serving it so the artifact records which
tree was scored (rule #262: the port git sha travels inside the artifact). Optional sixth and
seventh paths add the variable-coercion battery and the reference-only type-shape battery.

Every artifact also carries ``portTypeCount``: the published ``__schema.types`` count of the binary
that answered. The 43 -> 34 ref-only census was committed as a before/after pair whose two sides
both stamped ``8f10f267`` while one server published 623 types and the other 632, and nothing in the
files said which binary answered; the count makes that contradiction visible inside the artifact.
A run whose ``(portGitSha, portBuildLabel)`` differs from what is already in the target file exits 6
with ``CLOBBER_REFUSED`` instead of overwriting it, because a clobbered ``-before.json`` destroys the
only provenance a pair has. Set ``ALLOW_CLOBBER=1`` when the rewrite is intended.
"""

import datetime
import json
import os
import subprocess
import sys
import urllib.error
import urllib.request

REF_HOST = "ws-17jjf9u2rgf2cjn2k3r5m7t8b.localhost:3001"
META_TYPES = [
    "__Schema",
    "__Type",
    "__TypeKind",
    "__Field",
    "__InputValue",
    "__EnumValue",
    "__Directive",
    "__DirectiveLocation",
]
BUILTIN_SCALARS = ["String", "Boolean", "Int", "Float", "ID"]
TYPE_REF = "type { kind name ofType { kind name ofType { kind name ofType { kind name } } } }"

VAR_CASES = [
    (
        "list-at-string-bang-in-after",
        "query($x:String!){ people(after:$x, first:1){ edges { node { id } } } }",
        {"x": [1, 2]},
    ),
    (
        "list-at-int-bang-in-first",
        "query($n:Int!){ people(first:$n){ edges { node { id } } } }",
        {"n": [1, 2]},
    ),
    (
        "list-at-uuid-bang-in-after",
        "query($id:UUID!){ people(after:$id, first:1){ edges { node { id } } } }",
        {"id": [1, 2]},
    ),
    (
        "list-at-string-bang-in-filter",
        "query($s:String!){ people(filter:{name:{is:$s}}, first:1){ edges { node { id } } } }",
        {"s": ["a", "b"]},
    ),
    (
        "scalar-at-uuid-bang-in-after",
        "query($id:UUID!){ people(after:$id, first:1){ edges { node { id } } } }",
        {"id": "b7f2c1d0-1111-4aaa-8bbb-0123456789ab"},
    ),
    (
        "list-at-string-bang-in-file-folder",
        'mutation($f:String!){ createFileUpload(filename:"x.txt", size:1.0, fileFolder:$f){ id } }',
        {"f": ["uploads"]},
    ),
    (
        "literal-string-at-first",
        "query{ people(first:\"one\"){ edges { node { id } } } }",
        {},
    ),
    (
        "literal-list-at-first",
        "query{ people(first:[1,2]){ edges { node { id } } } }",
        {},
    ),
    (
        "literal-list-at-after",
        "query{ people(after:[1,2], first:1){ edges { node { id } } } }",
        {},
    ),
    (
        "int-var-at-filter-position",
        "query($f:Int!){ people(filter:$f){ edges { node { id } } } }",
        {"f": 5},
    ),
    (
        "string-var-at-composite-name-position",
        "query($s:String!){ people(filter:{name:$s}, first:1){ edges { node { id } } } }",
        {"s": "x"},
    ),
    (
        "string-var-at-first-position",
        "query($n:String!){ people(first:$n){ edges { node { id } } } }",
        {"n": "one"},
    ),
    (
        "numeric-string-at-first",
        'query{ people(first:"10"){ edges { node { id } } } }',
        {},
    ),
    ("null-at-first", "query{ people(first:null){ edges { node { id } } } }", {}),
    ("bool-at-first", "query{ people(first:true){ edges { node { id } } } }", {}),
    ("float-at-first", "query{ people(first:1.5){ edges { node { id } } } }", {}),
    ("scalar-at-order-by", "query{ people(orderBy:5, first:1){ edges { node { id } } } }", {}),
    (
        "string-at-order-by",
        'query{ people(orderBy:"name", first:1){ edges { node { id } } } }',
        {},
    ),
    ("list-at-filter", "query{ people(filter:[1,2]){ edges { node { id } } } }", {}),
    (
        "string-at-filter",
        'query{ people(filter:"x"){ edges { node { id } } } }',
        {},
    ),
    (
        "list-at-offset",
        "query{ people(offset:[1,2], first:1){ edges { node { id } } } }",
        {},
    ),
    ("literal-list-at-last", "query{ people(last:[1,2]){ edges { node { id } } } }", {}),
    (
        "literal-list-at-before",
        "query{ people(before:[1,2], first:1){ edges { node { id } } } }",
        {},
    ),
    (
        "order-filter-and-first-both-bad",
        'query{ people(filter:5, first:"x"){ edges { node { id } } } }',
        {},
    ),
    (
        "order-after-and-first-both-bad",
        "query{ people(after:[1], first:\"x\"){ edges { node { id } } } }",
        {},
    ),
    (
        "order-last-and-first-both-bad",
        'query{ people(last:"x", first:"y"){ edges { node { id } } } }',
        {},
    ),
]


def documents():
    docs = {
        "core-schema-types": "{ __schema { types { kind name } } }",
        "core-schema-directives": "{ __schema { directives { name } } }",
        "core-schema-directive-shapes": (
            "{ __schema { directives { name description isRepeatable locations args { name "
            "description defaultValue isDeprecated deprecationReason %s } } } }" % TYPE_REF
        ),
        "core-schema-root-types": (
            "{ __schema { queryType { name } mutationType { name } subscriptionType { name } } }"
        ),
        "workflow-run-shape": (
            '{ __type(name: "WorkflowRun") { kind name fields { name %s } } }' % TYPE_REF
        ),
    }
    for name in META_TYPES:
        docs["meta-" + name] = (
            '{ __type(name: "%s") { kind name specifiedByURL isOneOf fields(includeDeprecated: '
            "true) { name args(includeDeprecated: true) { name defaultValue isDeprecated %s } %s "
            "} inputFields { name } enumValues { name } interfaces { name } ofType { name } } }"
            % (name, TYPE_REF, TYPE_REF)
        )
    for name in BUILTIN_SCALARS + ["Date", "RawJson"]:
        docs["scalar-" + name] = (
            '{ __type(name: "%s") { kind name fields(includeDeprecated: true) { name } '
            "inputFields { name } enumValues { name } } }" % name
        )
    return docs


def send(base, token, query, host=None):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    request = urllib.request.Request(
        base + "/graphql",
        data=json.dumps({"query": query}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            return {"status": response.status, "body": json.loads(response.read().decode())}
    except urllib.error.HTTPError as error:
        return {"status": error.code, "body": error.read()[:400].decode("utf8", "replace")}
    except Exception as error:  # reachability is part of the measurement
        return {"status": None, "error": repr(error)}


def send_envelope(base, token, query, variables, host=None):
    headers = {"content-type": "application/json", "authorization": "Bearer " + token}
    if host:
        headers["host"] = host
    request = urllib.request.Request(
        base + "/graphql",
        data=json.dumps({"query": query, "variables": variables}).encode(),
        headers=headers,
        method="POST",
    )
    try:
        with urllib.request.urlopen(request, timeout=90) as response:
            raw = response.read().decode()
            status, content_type = response.status, response.headers.get("content-type")
    except urllib.error.HTTPError as error:
        raw = error.read().decode("utf8", "replace")
        status, content_type = error.code, error.headers.get("content-type")
    except Exception as error:  # reachability is part of the measurement
        return {"status": None, "error": repr(error)}
    try:
        body = json.loads(raw)
    except ValueError:
        body = None
    first = (body or {}).get("errors") or []
    return {
        "status": status,
        "contentType": content_type,
        "hasDataKey": bool(isinstance(body, dict) and "data" in body),
        "code": (first[0].get("extensions") or {}).get("code") if first else None,
        "subCode": (first[0].get("extensions") or {}).get("subCode") if first else None,
        "message": first[0].get("message") if first else None,
        "locations": first[0].get("locations") if first else None,
        "raw": raw[:900],
    }


def var_legs(ref, port):
    legs = {}
    for side, (base, token, host) in (("reference", ref), ("port", port)):
        legs[side] = {}
        for name, query, variables in VAR_CASES:
            legs[side][name] = dict(
                send_envelope(base, token, query, variables, host), query=query,
                variables=variables,
            )
    return legs


REF_ONLY_TYPES = {
    "scalar_filter": [
        "ArrayFilter",
        "BigFloatFilter",
        "BooleanFilter",
        "FloatFilter",
        "IntFilter",
        "RawJsonFilter",
        "StringFilter",
        "TSVectorFilter",
    ],
    "enum_filter": [
        "ActorSourceEnumFilter",
        "AgentChatThreadConversationTypeEnumFilter",
        "AttachmentFileCategoryEnumFilter",
        "BlocklistScopeEnumFilter",
        "CalendarEventParticipantResponseStatusEnumFilter",
        "CallRecordingRecordingRequestStatusEnumFilter",
        "CallRecordingStatusEnumFilter",
        "MessageCampaignStatusEnumFilter",
        "MessageChannelMessageAssociationDirectionEnumFilter",
        "MessageParticipantRoleEnumFilter",
        "OpportunityStageEnumFilter",
        "TaskStatusEnumFilter",
        "WorkflowRunStatusEnumFilter",
        "WorkspaceMemberDateFormatEnumFilter",
        "WorkspaceMemberNumberFormatEnumFilter",
        "WorkspaceMemberTimeFormatEnumFilter",
    ],
    "composite_filter_input": [
        "ActorFilterInput",
        "AddressFilterInput",
        "CurrencyFilterInput",
        "EmailsFilterInput",
        "FullNameFilterInput",
        "LinksFilterInput",
        "PhonesFilterInput",
        "RichTextFilterInput",
    ],
    "morph_relation_input": [
        "CampaignDeliveryConnectInput",
        "CampaignDeliveryRelationInput",
        "CampaignDeliveryWhereUniqueInput",
        "MessageSuppressionConnectInput",
        "MessageSuppressionRelationInput",
        "MessageSuppressionWhereUniqueInput",
        "ShortLinkConnectInput",
        "ShortLinkRelationInput",
        "ShortLinkWhereUniqueInput",
    ],
    "cursor": ["ConnectionCursor", "Cursor"],
}


def type_document(name):
    return (
        '{ __type(name: "%s") { kind name specifiedByURL isOneOf '
        "fields(includeDeprecated: true) { name args(includeDeprecated: true) { name %s } %s } "
        "inputFields(includeDeprecated: true) { name defaultValue isDeprecated %s } "
        "enumValues(includeDeprecated: true) { name } interfaces { name } "
        "possibleTypes { name } ofType { kind name } } }"
        % (name, TYPE_REF, TYPE_REF, TYPE_REF)
    )


def type_legs(ref, port):
    legs = {}
    for family, members in sorted(REF_ONLY_TYPES.items()):
        legs[family] = {}
        for name in members:
            legs[family][name] = {
                side: send(base, token, type_document(name), host)
                for side, (base, token, host) in (
                    ("reference", ref),
                    ("port", port),
                )
            }
    return legs


def token_of(path):
    data = json.load(open(path))
    return data.get("token") or data.get("accessToken")


def host_of(path):
    origin = json.load(open(path)).get("origin")
    return origin.split("://", 1)[1] if origin else REF_HOST


def unwrap(response, key):
    body = response.get("body")
    if not isinstance(body, dict):
        return None
    data = body.get("data") or {}
    if key == "__schema":
        return (data.get("__schema") or {})
    return data.get("__type")


def names(types):
    if not isinstance(types, list):
        return []
    return [t.get("name") for t in types if isinstance(t, dict) and t.get("name")]


def shape_line(side_leg):
    shape = unwrap(side_leg, "__type")
    if not isinstance(shape, dict):
        return {"present": False, "status": side_leg.get("status")}
    return {
        "present": True,
        "kind": shape.get("kind"),
        "isOneOf": shape.get("isOneOf"),
        "specifiedByURL": shape.get("specifiedByURL"),
        "fields": [f.get("name") for f in shape.get("fields") or []],
        "inputFields": [f.get("name") for f in shape.get("inputFields") or []],
        "enumValues": [f.get("name") for f in shape.get("enumValues") or []],
        "interfaces": [f.get("name") for f in shape.get("interfaces") or []],
        "possibleTypes": [f.get("name") for f in shape.get("possibleTypes") or []],
    }


def preflight(path, port_sha, label):
    """Stop a run from rewriting an artifact a different build was measured into (ALLOW_CLOBBER=1 to override)."""
    if not os.path.exists(path) or os.environ.get("ALLOW_CLOBBER") == "1":
        return
    previous = json.load(open(path))
    if (previous.get("portGitSha"), previous.get("portBuildLabel")) == (port_sha, label):
        return
    print(
        "CLOBBER_REFUSED %s stamped %s/%s but this run is %s/%s"
        % (
            path,
            str(previous.get("portGitSha"))[:8],
            previous.get("portBuildLabel"),
            port_sha[:8],
            label,
        ),
        file=sys.stderr,
    )
    sys.exit(6)


def main():
    ref_token_file, port_token_file, port_base, label, out_path = sys.argv[1:6]
    var_path = sys.argv[6] if len(sys.argv) > 6 else None
    types_path = sys.argv[7] if len(sys.argv) > 7 else None
    ref_token, port_token = token_of(ref_token_file), token_of(port_token_file)
    repo = subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True
    ).stdout.strip() or "."
    port_sha = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=repo, capture_output=True, text=True
    ).stdout.strip()
    ref_host = host_of(ref_token_file)
    sides = {}
    for side, (base, token, host) in {
        "reference": ("http://127.0.0.1:3001", ref_token, ref_host),
        "port": (port_base, port_token, None),
    }.items():
        sides[side] = {
            name: send(base, token, query, host) for name, query in sorted(documents().items())
        }

    port_schema = unwrap(sides["port"]["core-schema-types"], "__schema") or {}
    ref_schema = unwrap(sides["reference"]["core-schema-types"], "__schema") or {}
    port_types = names(port_schema.get("types"))
    ref_types = names(ref_schema.get("types"))
    preflight(out_path, port_sha, label)

    artifact = {
        "measuredAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "portGitSha": port_sha,
        "portBuildLabel": label,
        "portBase": port_base,
        "portTypeCount": len(port_types),
        "referenceBase": "http://127.0.0.1:3001",
        "referenceHostHeader": ref_host,
        "readsOnly": True,
        "sides": sides,
    }
    json.dump(artifact, open(out_path, "w"), indent=2, sort_keys=True)
    pset, rset = set(port_types), set(ref_types)
    port_meta = [n for n in port_types if n.startswith("__")]
    ref_meta = [n for n in ref_types if n.startswith("__")]

    print("CAPTURE %s" % out_path)
    print("PORT_SHA=%s BUILD=%s" % (port_sha[:8], label))
    print("port_types=%d ref_types=%d common=%d port_only=%d ref_only=%d"
          % (len(port_types), len(ref_types), len(pset & rset), len(pset - rset), len(rset - pset)))
    print("port_meta=%d ref_meta=%d meta_missing=%s"
          % (len(port_meta), len(ref_meta), sorted(set(ref_meta) - set(port_meta))))
    print("builtin_scalar_missing=%s" % sorted(set(BUILTIN_SCALARS) - pset))
    print("port_only_names=%s" % sorted(pset - rset))
    print("ref_only_names=%s" % sorted(rset - pset)[:60])
    print("port_duplicate_names=%d" % (len(port_types) - len(pset)))
    for side in ("port", "reference"):
        schema = unwrap(sides[side]["core-schema-root-types"], "__schema")
        direct = unwrap(sides[side]["core-schema-directives"], "__schema")
        print("%s roots=%s directives=%s"
              % (side,
                 {k: (schema or {}).get(k) for k in ("queryType", "mutationType",
                                                     "subscriptionType")},
                 names((direct or {}).get("directives"))))
        shape = unwrap(sides[side]["workflow-run-shape"], "__type")
        status = [f for f in (shape or {}).get("fields") or [] if f.get("name") == "status"]
        print("%s workflowRun.status=%s" % (side, json.dumps(status[0]["type"] if status else None)))

    if var_path:
        ref_side = ("http://127.0.0.1:3001", ref_token, ref_host)
        port_side = (port_base, port_token, None)
        legs = var_legs(ref_side, port_side)
        preflight(var_path, port_sha, label)
        json.dump(
            {
                "measuredAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
                "portGitSha": port_sha,
                "portBuildLabel": label,
                "portBase": port_base,
                "portTypeCount": len(port_types),
                "referenceBase": "http://127.0.0.1:3001",
                "referenceHostHeader": ref_host,
                "readsOnly": True,
                "legs": legs,
            },
            open(var_path, "w"),
            indent=2,
            sort_keys=True,
        )
        print("VAR_CAPTURE %s" % var_path)
        for name, _query, _vars in VAR_CASES:
            ref_env = legs["reference"][name]
            port_env = legs["port"][name]
            same = (
                ref_env.get("status") == port_env.get("status")
                and ref_env.get("code") == port_env.get("code")
                and ref_env.get("hasDataKey") == port_env.get("hasDataKey")
            )
            print("VAR %s ref=%s/%s/data=%s port=%s/%s/data=%s DIVERGES=%s"
                  % (name, ref_env.get("status"), ref_env.get("code"), ref_env.get("hasDataKey"),
                     port_env.get("status"), port_env.get("code"), port_env.get("hasDataKey"),
                     0 if same else 1))
            print("VAR %s ref_message=%s" % (name, json.dumps(ref_env.get("message"))))
            print("VAR %s port_message=%s" % (name, json.dumps(port_env.get("message"))))
            print("VAR %s ref_locations=%s port_locations=%s"
                  % (name, json.dumps(ref_env.get("locations")), json.dumps(port_env.get("locations"))))
            print("VAR %s ref_ct=%s port_ct=%s" % (name, ref_env.get("contentType"),
                                                   port_env.get("contentType")))

    if types_path:
        ref_side = ("http://127.0.0.1:3001", ref_token, ref_host)
        port_side = (port_base, port_token, None)
        families = type_legs(ref_side, port_side)
        preflight(types_path, port_sha, label)
        json.dump(
            {
                "measuredAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
                "portGitSha": port_sha,
                "portBuildLabel": label,
                "portBase": port_base,
                "portTypeCount": len(port_types),
                "referenceBase": "http://127.0.0.1:3001",
                "referenceHostHeader": ref_host,
                "readsOnly": True,
                "families": families,
            },
            open(types_path, "w"),
            indent=2,
            sort_keys=True,
        )
        print("TYPES_CAPTURE %s" % types_path)
        for family, members in sorted(families.items()):
            present = 0
            for name, legs in sorted(members.items()):
                ref_shape = shape_line(legs["reference"])
                port_shape = shape_line(legs["port"])
                present += 1 if ref_shape.get("present") else 0
                print("TYPE %s family=%s ref_present=%s ref_kind=%s ref_inputs=%s ref_fields=%s "
                      "port_present=%s"
                      % (name, family, ref_shape.get("present"), ref_shape.get("kind"),
                         ",".join(ref_shape.get("inputFields") or []),
                         ",".join(ref_shape.get("fields") or []),
                         port_shape.get("present")))
            print("FAMILY %s captured=%d/%d" % (family, present, len(members)))


main()
