#!/usr/bin/env python3
"""Compare the port's /metadata root registries against the captured reference kind table."""

import json
import re
import sys
from collections import OrderedDict

SERVICE_RS = "rust/crates/server/src/metadata/api/service.rs"
SELECTION_RS = "rust/crates/server/src/metadata/api/selection.rs"
API_RS = "rust/crates/server/src/metadata/api.rs"
HANDLERS_RS = "rust/crates/server/src/metadata/api/handlers.rs"


def read(path):
    with open(path, "r", encoding="utf-8") as handle:
        return handle.read()


def stub_roots(text):
    out = OrderedDict()
    pattern = re.compile(
        r'StubRoot \{\s*name: "([^"]+)",\s*kind: StubRootKind::(\w+),\s*return_type: "([^"]*)"',
        re.S,
    )
    for match in pattern.finditer(text):
        out[match.group(1)] = match.group(2)
    return out


def root_fields(text):
    block = text[text.index("const ROOT_FIELDS: &[(&str, &str)] = &["):]
    block = block[: block.index("\n];")]
    return OrderedDict((m.group(1), m.group(2)) for m in re.finditer(r'\("([^"]+)", "([^"]+)"\)', block))


def port_list(text):
    start = text.index("pub(crate) fn port_metadata_root_field(name: &str) -> bool {")
    end = text.index("\n}\n", start)
    block = text[start:end]
    names = re.findall(r'"([^"]+)"', block)
    handlers = read(HANDLERS_RS)
    consts = OrderedDict(
        (m.group(2), m.group(1))
        for m in re.finditer(r'pub const ([A-Z_]+_FIELD): &str = "([^"]+)"', handlers)
    )
    for token in re.findall(r"handlers::([A-Z_]+)", block):
        for value, const in consts.items():
            if const == token:
                names.append(value)
    return names, consts


def main():
    ref = json.load(open(sys.argv[1], encoding="utf-8"))["referenceRootKinds"]
    ref_kind = OrderedDict()
    for kind in ("Query", "Mutation", "Subscription"):
        for name in ref.get(kind, {}):
            ref_kind[name] = kind

    stubs = stub_roots(read(SERVICE_RS))
    validated = root_fields(read(SELECTION_RS))
    port_names, consts = port_list(read(API_RS))

    print("reference roots: Query=%d Mutation=%d Subscription=%d total=%d" % (
        len(ref.get("Query", {})), len(ref.get("Mutation", {})),
        len(ref.get("Subscription", {})), len(ref_kind)))
    print("port STUB_ROOTS=%d  ROOT_FIELDS=%d  port_metadata_root_field=%d" % (
        len(stubs), len(validated), len(set(port_names))))

    conflict = [(n, k, stubs[n]) for n, k in ref_kind.items() if n in stubs and stubs[n] != k]
    print("\nstub-kind conflicts vs reference (%d):" % len(conflict))
    for name, want, have in conflict:
        print("   %-40s reference=%s stub=%s" % (name, want, have))

    missing_stub = [n for n in ref_kind if n not in stubs]
    print("\nreference roots with NO stub entry (%d):" % len(missing_stub))
    for name in sorted(missing_stub):
        where = []
        if name in validated:
            where.append("ROOT_FIELDS:%d" % (validated[name] is not None))
        if name in set(port_names):
            where.append("port_list")
        print("   %-45s kind=%-12s %s" % (name, ref_kind[name], " ".join(where)))

    port_only = sorted({n for n in list(stubs) + list(validated) + port_names} - set(ref_kind))
    print("\nport-only root names (%d):" % len(port_only))
    for name in port_only:
        print("   %-45s stub=%s validated=%s in_port_list=%s" % (
            name, stubs.get(name), name in validated, name in set(port_names)))

    print("\nreference Subscription roots: %s" % sorted(ref.get("Subscription", {})))
    overlap = sorted(set(port_names) & set(stubs))
    print("\nport-implemented names that also have a stub entry (%d):" % len(overlap))
    for name in overlap:
        want = ref_kind.get(name)
        agree = "agree" if want == stubs[name] else "DISAGREE reference=%s" % want
        print("   %-45s stub=%-12s %s" % (name, stubs[name], agree))

    missing_any = sorted(n for n in set(port_names) | set(stubs) | set(validated) if n not in ref_kind)
    print("\nnames the reference never declares (%d): %s" % (len(missing_any), missing_any))
    unclassified = sorted(n for n in set(port_names) if n not in stubs and n not in ref_kind)
    print("\nport-list names needing a kind (%d): %s" % (len(unclassified), unclassified))


if __name__ == "__main__":
    main()
