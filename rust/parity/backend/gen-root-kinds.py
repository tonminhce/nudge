#!/usr/bin/env python3
"""Emit the ROOT_KINDS table for the port-implemented /metadata roots.

The operation kind of every root comes from the reference's own introspection of its
metadata schema, captured read-only by metadata-operation-kind-probe.py. Roots that the
generated STUB_ROOTS table already carries are skipped so each name has one source.
"""

import json
import re
import sys

API_RS = "rust/crates/server/src/metadata/api.rs"
SERVICE_RS = "rust/crates/server/src/metadata/api/service.rs"


def read(path):
    with open(path, "r", encoding="utf-8") as handle:
        return handle.read()


def main():
    artifact = sys.argv[1] if len(sys.argv) > 1 else (
        "rust/parity/backend/metadata-operation-kind-2026-12-02.json")
    with open(artifact, "r", encoding="utf-8") as handle:
        captured = json.load(handle)

    ref_kind = {}
    for kind, fields in captured["referenceRootKinds"].items():
        for name in fields:
            ref_kind[name] = kind

    api_text = read(API_RS)
    start = api_text.index("pub(crate) fn port_metadata_root_field(name: &str) -> bool {")
    block = api_text[start:api_text.index("\n}\n", start)]
    port_names = set(re.findall(r'"([^"]+)"', block))
    for token in set(re.findall(r"handlers::([A-Z_]+)", block)):
        match = re.search(r'pub const %s: &str = "([^"]+)"' % token,
                          read("rust/crates/server/src/metadata/api/handlers.rs"))
        if match:
            port_names.add(match.group(1))

    stub_names = set(re.findall(r'StubRoot \{\s*name: "([^"]+)"', read(SERVICE_RS), re.S))
    owned = sorted(port_names - stub_names)

    missing = [name for name in owned if name not in ref_kind]
    if missing:
        raise SystemExit("the reference capture has no kind for: %s" % missing)

    print("pub const ROOT_KINDS: &[(&str, OperationKind)] = &[")
    for name in owned:
        print('    ("%s", OperationKind::%s),' % (name, ref_kind[name]))
    print("];")
    print("// port-implemented roots: %d of %d reference metadata roots" % (
        len(owned), len(ref_kind)), file=sys.stderr)
    for kind in ("Query", "Mutation", "Subscription"):
        count = sum(1 for name in owned if ref_kind[name] == kind)
        if count:
            print("//   %s: %d" % (kind, count), file=sys.stderr)


if __name__ == "__main__":
    main()
