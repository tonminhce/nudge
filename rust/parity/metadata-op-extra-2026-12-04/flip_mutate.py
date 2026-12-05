#!/usr/bin/env python3
"""Apply or undo one named mutation of the `recordPermissions` metadata-plane typing.

The pin `record_permissions_targets_the_reference_permission_dto` depends on four separate mechanism:
the child edge that makes `permissions` an object, the type reference that names it non-null, the leaf
scalar rows that make `objectMetadataId` and each flag refuse a selection, and the registry entry that
gives the child type a field list. Each is removed on its own here; a mutant no leg notices would mean
that row is decoration rather than the thing the plane reads.

Prints `ANCHOR_HITS=<n>` and exits 3 when an anchor is not unique, so a renamed or duplicated row
cannot silently skip a flip leg.
"""

import sys

SELECTION = "crates/server/src/metadata/api/selection.rs"

ROOT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/"

CHILD_EDGE = (
    '        &["objectMetadataId", "permissions", "recordId"],\n'
    '        &[("permissions", "RecordPermissionsDTO")],\n'
)

DTO_TYPE = (
    '    (\n'
    '        "RecordPermissionsDTO",\n'
    '        &["canDelete", "canRead", "canSoftDelete", "canUpdate"],\n'
    '        &[],\n'
    '    ),\n'
)

OBJECT_REF = (
    '    (\n'
    '        "RecordPermissionsResult",\n'
    '        "permissions",\n'
    '        "RecordPermissionsDTO!",\n'
    '    ),\n'
)

MUTANTS = {
    "permissions-child-edge-untabled": (
        SELECTION,
        CHILD_EDGE,
        '        &["objectMetadataId", "permissions", "recordId"],\n'
        "        &[],\n",
        "notAFlag",
    ),
    "permissions-object-reference-untabled": (
        SELECTION,
        OBJECT_REF,
        "",
        "RecordPermissionsDTO!",
    ),
    "permission-flag-leaf-untabled": (
        SELECTION,
        '    ("RecordPermissionsDTO", "canRead", "Boolean!"),\n',
        "",
        "Boolean!",
    ),
    "target-identifier-leaf-untabled": (
        SELECTION,
        '    ("RecordPermissionsResult", "objectMetadataId", "UUID!"),\n',
        "",
        "UUID!",
    ),
    "permission-dto-type-undeclared": (
        SELECTION,
        DTO_TYPE,
        "",
        "notAFlag",
    ),
}


def main():
    mode = sys.argv[1]
    names = sys.argv[2:] or sorted(MUTANTS)
    if mode == "names":
        for name in sorted(MUTANTS):
            print(name)
        return 0

    drifted = []
    for name in names:
        rel, old, new, expect = MUTANTS[name]
        text = open(ROOT + rel).read()
        if mode == "anchors":
            hits = text.count(old)
            restored = text.count(new) if new else 0
            print("ANCHOR %s hits=%d reverse_hits=%d file=%s" % (name, hits, restored, rel))
            if hits != 1:
                drifted.append(name)
            continue
        if mode == "expect":
            print("EXPECT %s %s" % (name, expect))
            continue
        source, target = (old, new) if mode == "apply" else (new, old)
        hits = text.count(source)
        if hits != 1:
            print("ANCHOR_HITS=%d for %s" % (hits, name))
            return 3
        open(ROOT + rel, "w").write(text.replace(source, target))
        print("%s %s %s" % (mode.upper(), name, rel))
    if drifted:
        print("ANCHOR_CENSUS_FAILED=%s" % " ".join(drifted))
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
