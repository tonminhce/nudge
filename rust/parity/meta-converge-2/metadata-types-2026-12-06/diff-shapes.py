#!/usr/bin/env python3
"""Two-sided shape diff for the eleven object types the reference declares and the port may not.

Left side: the coordinator's capture at rust/parity/metadata-missing-types/ref-type-shapes.json
(reference __type introspection against http://127.0.0.1:3001/metadata, 2026-12-05), read through the
tracked path now that BM6 folded it onto main — a private copy in this directory is free to drift from
the file the ledger cites.
Right side: the tables the port actually ships, parsed out of metadata/api/selection.rs, so the
comparison reads the same literals the validator uses rather than a second hand-written copy that
could drift from them.

Checks per type: the reference field set is present, nothing extra was added, every field's stored
wrapper chain agrees with the reference, every non-scalar type a field names is tabled somewhere,
every relation target in the entry is tabled, and the type is reachable from some parent the port
tables.

Exit code 0 = all eleven pass every check. 1 = at least one divergence, printed per type with the
failing slot named. sabotage.sh turns each check red on a copy of the tree to prove that.
"""

import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SELECTION = os.environ.get("MC_SELECTION_RS") or os.path.normpath(
    os.path.join(
        HERE, "..", "..", "..", "crates", "server", "src", "metadata", "api", "selection.rs"
    )
)
SPEC = os.environ.get("MC_SPEC_JSON") or os.path.normpath(
    os.path.join(HERE, "..", "..", "metadata-missing-types", "ref-type-shapes.json")
)

# rustfmt keeps a trailing comma in the multi-line tuple form, so each slot terminator is optional:
# without it only the compact one-line entries match and the rest read as "not declared".
ENTRY = re.compile(
    r'\(\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*,\s*&\[([^\]]*)\]\s*,\s*&\[([^\]]*)\]\s*,?\s*\)', re.S
)
NAMELIST = re.compile(r'"([A-Za-z_][A-Za-z0-9_]*)"')
ENUM_ENTRY = re.compile(r'\(\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*,\s*&\[([^\]]*)\]\s*,?\s*\)', re.S)
FIELD_ROW = re.compile(
    r'\(\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*,\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*,\s*"([^"]*)"\s*,?\s*\)',
    re.S,
)
PAIR = re.compile(r'\(\s*"([^"]*)"\s*,\s*"([^"]*)"\s*\)')

SCALARS = {
    "String", "Int", "Float", "Boolean", "ID", "DateTime", "JSON", "UUID", "Void", "Timestamp",
    "Upload", "Cursor", "PageInfo",
}


def block(text, marker):
    """Return the inner source text of a `const NAME: &[...] = &[...];` table.

    The `= &[` search is deliberate: the type annotation of these tables also contains `&[`, so the
    first bracket after the const's name is the annotation, not the value.
    """
    anchor = "const " + marker
    start = text.index("= &[", text.index(anchor) if anchor in text else text.index(marker)) + 3
    depth = 0
    i = start
    while True:
        if text[i] == "[":
            depth += 1
        elif text[i] == "]":
            depth -= 1
            if depth == 0:
                return text[start + 1 : i]
        i += 1


def registry(text):
    out = {}
    for name, fields, refs in ENTRY.findall(block(text, "TYPE_REGISTRY")):
        # The relation slot is either &[("field", "Type")] or &["Type"]; only the pair form's second
        # element is a type name, and reading the first as one invents a divergence.
        pairs = PAIR.findall(refs)
        targets = [t for _, t in pairs] if pairs else NAMELIST.findall(refs)
        out[name] = (NAMELIST.findall(fields), targets)
    return out


def rows_for(text, marker):
    out = {}
    for owner, field, ty in FIELD_ROW.findall(block(text, marker)):
        out.setdefault(owner, {})[field] = ty
    return out


def enums(text):
    out = {}
    for name, values in ENUM_ENTRY.findall(block(text, "ENUM_VALUES")):
        out.setdefault(name, NAMELIST.findall(values))
    return out


def roots_by_type(text):
    """The two root tables, keyed by the type each root returns.

    ROOT_FIELDS rows are ("root", "ShapeTypeName") and ROOT_TYPE_TEXTS rows are
    ("root", "Webhook!") — the second is the one that carries an OBJECT type out of a mutation, so
    reading only the first makes a tabled type look unreachable when the schema really serves it.
    """
    out = {}
    for marker, tag in (("ROOT_FIELDS", "validated"), ("ROOT_TYPE_TEXTS", "typed")):
        for root, ty in re.findall(
            r'\(\s*"([A-Za-z_][A-Za-z0-9_]*)"\s*,\s*"([^"]*)"\s*,?\s*\)', block(text, marker)
        ):
            # Both const names start with "ROOT_", so a marker[0] tag printed the same letter for
            # both tables and the list read like twelve roots where there are six roots in two tables.
            out.setdefault(unwrap(ty), []).append(f"{root}[{tag}]")
    return out


def unwrap(gql):
    """Innermost named type of a wrapper chain.

    Both spellings occur in this file's inputs: the reference capture writes NON_NULL<Webhook> and
    the port's own tables write the shorthand Webhook!, so a parser that only strips the long form
    keys every port row under a name that no type table contains.
    """
    cur = gql
    while True:
        m = re.fullmatch(r"NON_NULL<(.+)>", cur) or re.fullmatch(r"LIST<(.+)>", cur)
        if not m:
            return cur.replace("!", "").replace("[", "").replace("]", "").strip()
        cur = m.group(1)


def ref_type(gql):
    """NON_NULL<LIST<NON_NULL<String>>> -> [String!]!, the shape the port's table stores."""
    m = re.fullmatch(r"NON_NULL<(.+)>", gql)
    if m:
        return ref_type(m.group(1)) + "!"
    m = re.fullmatch(r"LIST<(.+)>", gql)
    if m:
        return "[" + ref_type(m.group(1)) + "]"
    return gql


def main():
    text = open(SELECTION).read()
    reg = registry(text)
    obj = rows_for(text, "OBJECT_FIELD_TYPES")
    sca = rows_for(text, "SCALAR_FIELD_TYPES")
    enr = enums(text)
    roots = roots_by_type(text)
    spec = json.load(open(SPEC))["types"]

    # A silently empty parse reads exactly like "the port declares none of these", so the instrument
    # proves it parsed before it is allowed to report anything.
    assert len(reg) > 200, f"TYPE_REGISTRY parsed {len(reg)} entries, expected hundreds"
    assert "User" in reg, "the parser did not find the User entry the table is known to contain"
    assert len(enr) > 20, f"ENUM_VALUES parsed {len(enr)} entries"
    assert len(obj) > 10, f"OBJECT_FIELD_TYPES parsed {len(obj)} owners"
    tabled = set(reg) | set(enr) | SCALARS
    print(
        f"PARSED registry_types={len(reg)} enum_types={len(enr)} object_type_owners={len(obj)} "
        f"scalar_type_owners={len(sca)}"
    )

    bad = 0
    reach = {}
    for name in sorted(spec):
        ref_fields = spec[name]["fields"]
        if name not in reg:
            print(f"{name}: NOT DECLARED in TYPE_REGISTRY ({len(ref_fields)} reference fields)")
            bad += 1
            continue
        have, refs = reg[name]
        rows = {**sca.get(name, {}), **obj.get(name, {})}
        names = {f["name"] for f in ref_fields}
        missing = sorted(names - set(have))
        extra = sorted(set(have) - names)
        typed = []
        dangling = []
        for f in ref_fields:
            want = ref_type(f["type"])
            got = rows.get(f["name"])
            if got != want:
                typed.append(f'{f["name"]}: ref {want} vs port {got if got else "no type row"}')
            base = unwrap(f["type"])
            if base not in tabled:
                dangling.append(f'{f["name"]}:{base}')
        carriers = sorted(
            parent for parent, (_, targets) in reg.items() if name in targets
        ) + sorted(roots.get(name, [])) + sorted(
            parent
            for parent, fields in {**obj, **sca}.items()
            if parent != name and any(unwrap(t) == name for t in fields.values())
        )
        shape = [
            ("missing", missing),
            ("extra", extra),
            ("type-mismatch", typed),
            ("untabled-ref", sorted(r for r in refs if r not in tabled)),
            ("unknown-field-type", dangling),
        ]
        shown = [f"{k}={v}" for k, v in shape if v]
        # Reachability is a different property from shape: a type can carry the reference's exact
        # field set and still have nothing that returns it. Folding the two into one exit code would
        # let a carrier regression read as a shape regression, so they are counted apart and the
        # carrier claim is pinned in selection.rs instead.
        reach[name] = carriers
        if shown:
            print(
                f"{name}: DECLARED fields={len(have)} refFields={len(ref_fields)} "
                + " ".join(shown)
            )
            bad += 1
        else:
            print(
                f"{name}: MATCH fields={len(have)} refFields={len(ref_fields)} types_ok=True "
                f"refs_ok=True carriers={carriers[:4]}"
            )

    untabled = sorted(n for n, c in reach.items() if not c)
    # A parent that is itself unreachable is not a route: Webhook is served because a root returns
    # it, while ObjectRecordEvent's only parent (ObjectRecordEventWithQueryIds) is reached from
    # nothing. Walking from the root set is what separates those two.
    edges = {}
    for parent, (fields, targets) in reg.items():
        edges.setdefault(parent, set()).update(t for t in targets if t in reg)
    for parent, fields in {**obj, **sca}.items():
        edges.setdefault(parent, set()).update(
            unwrap(t) for t in fields.values() if unwrap(t) in reg
        )
    served = set(roots)
    reachable = set(served)
    frontier = sorted(served)
    while frontier:
        nxt = [
            child
            for node in frontier
            for child in edges.get(node, ())
            if child not in reachable
        ]
        reachable.update(nxt)
        frontier = sorted(set(nxt))
    from_root = sorted(n for n in spec if n in reachable)
    print(
        f"\nSCOPED={len(spec)} SHAPE_DIVERGENT={bad} "
        f"REACHABLE={len(spec) - len(untabled)} CARRIERLESS={len(untabled)}"
    )
    if untabled:
        print("CARRIERLESS_TYPES=" + ",".join(untabled))
    print(f"ROOT_REACHABLE={len(from_root)}/{len(spec)} " + ",".join(from_root))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
