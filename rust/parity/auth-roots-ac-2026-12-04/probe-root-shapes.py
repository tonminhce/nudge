#!/usr/bin/env python3
"""Capture the reference's object and input shapes behind every stubbed auth root.

Usage:
  probe-root-shapes.py <token-file>            # shapes for the return/input types of ROOTS
  probe-root-shapes.py <token-file> Type Name  # shapes for the named types only

Read-only: every document is a `__type` introspection query, so nothing can persist. Field lists are
printed with rendered types in declared order because the port's registry tables have to keep that
order. No token value is printed.
"""

import json
import re
import sys
import urllib.error
import urllib.request

import importlib.util

_spec = importlib.util.spec_from_file_location(
    "probe_auth_roots", __file__.rsplit("/", 1)[0] + "/probe-auth-roots.py"
)
_probe = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_probe)
ROOTS = _probe.ROOTS
TYPE_FRAGMENT = _probe.TYPE_FRAGMENT
call = _probe.call
render = _probe.render
text = _probe.text

FIELDS = "fields(includeDeprecated: true) { name type { ...t } }"
INPUT_FIELDS = "inputFields(includeDeprecated: true) { name type { ...t } }"


def shape(url, headers, name):
    query = (
        TYPE_FRAGMENT + ' { __type(name: "%s") { name kind description %s %s } }'
        % (name, FIELDS, INPUT_FIELDS)
    )
    status, payload = call(url, headers, query)
    info = (payload.get("data") or {}).get("__type") if isinstance(payload, dict) else None
    if info is None:
        print("TYPE %s ABSENT http=%s" % (name, status))
        return set()
    members = info.get("fields") or info.get("inputFields") or []
    print("TYPE %s kind=%s http=%s members=%d" % (name, info.get("kind"), status, len(members)))
    referenced = set()
    for member in members:
        rendered = render(member.get("type"))
        print("  %s: %s" % (member["name"], rendered))
        for found in re.findall(r"[A-Za-z_][A-Za-z0-9_]*", rendered):
            if found[0].isupper():
                referenced.add(found)
    return referenced


def main():
    signed = json.load(open(sys.argv[1]))
    host = signed["origin"].split("://", 1)[1]
    if ".localhost" in host or host.startswith("localhost:"):
        url = "http://127.0.0.1" + host.split(".localhost", 1)[1] + "/metadata"
        headers = {"host": host}
    else:
        url = signed["origin"].rstrip("/") + "/metadata"
        headers = {}
    headers["content-type"] = "application/json"
    headers["authorization"] = "Bearer " + signed["token"]

    if len(sys.argv) > 2:
        wanted = sys.argv[2:]
    else:
        wanted = []
        by_plane = {}
        for plane, name, args, risk in ROOTS:
            if plane not in by_plane:
                query = (
                    TYPE_FRAGMENT + ' { __type(name: "%s") { fields { name type { ...t } '
                    'args { name type { ...t } } } } }' % plane
                )
                _, payload = call(url, headers, query)
                by_plane[plane] = {
                    field["name"]: field
                    for field in ((payload.get("data") or {}).get("__type") or {}).get("fields") or []
                }
            field = by_plane[plane].get(name)
            if field is None:
                print("ROOT %s ABSENT_ON_%s" % (name, plane.upper()))
                continue
            wanted.append(text(field.get("type")))
            for argument in field.get("args") or []:
                argument_type = text(argument.get("type"))
                if argument_type and argument_type[0].isupper():
                    wanted.append(argument_type)
        wanted = sorted(set(item for item in wanted if item))

    print("# level1_types=%d" % len(wanted))
    level_two = set()
    for name in wanted:
        level_two |= shape(url, headers, name)

    extra = sorted(name for name in level_two if name not in wanted)
    print("# level2_unfetched=%d %s" % (len(extra), ",".join(extra)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
