"""Build union-leg mutants of api-surface-diff.py so each union class row can be shown to depend
on the table it claims to measure.

Each mutant blanks exactly one parsed port table and refuses to write when its anchor text is not
found once, so a mutant can never be a silent copy of the original. Run the differ with the mutant
in place of the tool (`python3 /tmp/df-mut-union-empty.py`) with the same REPO_ROOT/OUT_DIR/
PORT_ORIGIN/RUN_DATE the normal run uses, then compare `totals.byKind` against the real run.

  python3 rust/tools/union-leg-mutants.py union-empty /tmp/df-mut-union-empty.py
"""
import os
import sys

BASE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "api-surface-diff.py")

MUTATIONS = {
    # UNION_REGISTRY hidden: the leg falls back to the TYPE_REGISTRY placeholder, which is the
    # state batch K measured.
    "union-empty": [('"unionRegistry": union_registry,', '"unionRegistry": {},')],
    # ROOT_FIELDS and ARG_SPECS hidden: is_validated_root has nothing to consult, so every root
    # that reaches a union becomes unreachable.
    "roots-empty": [('"rootFieldNames": sorted(root_fields),', '"rootFieldNames": [],'),
                    ('"argSpecNames": sorted(arg_specs),', '"argSpecNames": [],')],
    # OBJECT_FIELD_TYPES hidden: no union-typed field carries a leaf pin.
    "oft-empty": [('"objectFieldTypes": object_field_types,', '"objectFieldTypes": [],')],
}


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in MUTATIONS:
        raise SystemExit("usage: union-leg-mutants.py <%s> <dest>" % "|".join(sorted(MUTATIONS)))
    name, dest = sys.argv[1], sys.argv[2]
    text = open(BASE, encoding="utf-8").read()
    for old, new in MUTATIONS[name]:
        if text.count(old) != 1:
            raise SystemExit("anchor %r seen %d times in %s, expected exactly 1"
                             % (old, text.count(old), BASE))
        text = text.replace(old, new)
    with open(dest, "w", encoding="utf-8") as handle:
        handle.write(text)
    print("%s -> %s" % (name, dest))
    return 0


if __name__ == "__main__":
    sys.exit(main())
