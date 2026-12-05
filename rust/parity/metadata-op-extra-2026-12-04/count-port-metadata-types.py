"""Count the type universe the port's metadata plane could serve if `__schema` answered.

The ledger's single `port/metadata/introspection` row is real: the reference answers
`__schema { types { name kind } }` on `/metadata` to an authenticated caller with 730 types
(`legs-schema-introspection-probe.txt`), while `metadata/api/selection.rs` refuses the root. Serving it
would expose every type name the registries do not declare, so the row cannot be read in isolation -
this prints the pair the coordinator needs to sequence it against the object-shape work.

Reads the source only; no server, no database.
"""

import re

SELECTION_RS = "crates/server/src/metadata/api/selection.rs"
OPERATION_KIND_RS = "crates/server/src/metadata/api/operation_kind.rs"

REGISTRIES = (
    ("SCALAR_TYPES", "SCALAR"),
    ("TYPE_REGISTRY", "OBJECT"),
    ("UNION_REGISTRY", "UNION"),
    ("ENUM_VALUES", "ENUM"),
    ("INPUT_TYPES", "INPUT_OBJECT"),
    ("META_TYPES", "META"),
)


def body_of(text, const_name):
    start = text.index("const %s" % const_name)
    open_at = text.index("= &[", start) + len("= &[")
    depth, at = 1, open_at
    while depth:
        if text[at] == "[":
            depth += 1
        elif text[at] == "]":
            depth -= 1
        at += 1
    return text[open_at : at - 1]


def top_level_entries(body):
    entries, current, depth, in_string, escaped = [], "", 0, False, False
    for char in body:
        if in_string:
            current += char
            if escaped:
                escaped = False
            elif char == "\\":
                escaped = True
            elif char == '"':
                in_string = False
            continue
        if char == '"':
            in_string = True
            current += char
            continue
        if char in "([{":
            depth += 1
        if char in ")]}":
            depth -= 1
        if char == "," and depth == 0:
            entries.append(current)
            current = ""
        else:
            current += char
    if current.strip():
        entries.append(current)
    return [entry for entry in entries if entry.strip()]


def first_name(entry):
    match = re.search(r'"([A-Za-z_][A-Za-z0-9_]*)"', entry)
    return match.group(1) if match else None


selection = open(SELECTION_RS).read()
counts = {}
for const, kind in REGISTRIES:
    names = [first_name(e) for e in top_level_entries(body_of(selection, const))]
    counts[kind] = sorted({name for name in names if name})

operation_kind = open(OPERATION_KIND_RS).read()
roots = [
    name
    for name in re.findall(r'\("([A-Z][A-Za-z0-9]*)", OperationKind::', body_of(operation_kind, "ROOT_TYPE_NAMES"))
]

total = sum(len(v) for v in counts.values()) + len(roots)
print("PORT_METADATA_TYPES total=%d" % total)
for kind in ("OBJECT", "INPUT_OBJECT", "ENUM", "SCALAR", "UNION", "META"):
    print("PORT_METADATA_TYPES %-12s %d" % (kind, len(counts[kind])))
print("PORT_METADATA_TYPES %-12s %d %s" % ("ROOT", len(roots), ",".join(roots)))
print("REFERENCE_METADATA_TYPES total=730 OBJECT=378 SCALAR=12 ENUM=112 UNION=3 INPUT_OBJECT=225")
for kind, reference in (
    ("OBJECT", 378),
    ("INPUT_OBJECT", 225),
    ("ENUM", 112),
    ("SCALAR", 12),
    ("UNION", 3),
):
    print("DELTA %-12s port=%d reference=%d missing_at_least=%d" % (kind, len(counts[kind]), reference, reference - len(counts[kind])))
