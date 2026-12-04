#!/usr/bin/env python3
"""Apply or undo one named mutation of the metadata error-location code paths.

Each mutant removes one of the eight mechanisms that make a `/metadata` validation error carry
the same `locations` entry the reference answers, so a mutant that no pin notices means that
mechanism is unproven. `anchors` counts the matches for every anchor without writing anything.

Prints `ANCHOR_HITS=<n>` and exits 3 when an anchor is not unique, so a renamed or duplicated
site cannot silently skip a flip leg.
"""

import sys

SEL = "crates/server/src/metadata/api/selection.rs"
GQL = "crates/server/src/metadata/api/graphql.rs"

OBJECT_SPREAD = (
    "        if let Some(condition) = field.type_condition.as_deref() {\n"
    "            if !known_type(condition) {\n"
    "                errors.push(unknown_type_error(\n"
    "                    condition,\n"
    "                    type_condition_position(raw, condition, field),\n"
)
UNION_SPREAD = (
    "        let Some((_, member_fields)) = members.iter().find(|(name, _)| *name == condition)"
    " else {\n"
    "            if !known_type(condition) {\n"
    "                errors.push(unknown_type_error(\n"
    "                    condition,\n"
    "                    type_condition_position(raw, condition, field),\n"
)

MUTANTS = {
    "object-spread-position": (
        SEL,
        OBJECT_SPREAD,
        OBJECT_SPREAD.replace("type_condition_position(raw, condition, field)", "None"),
        "edges { node { ... on Nope",
    ),
    "union-spread-position": (
        SEL,
        UNION_SPREAD,
        UNION_SPREAD.replace("type_condition_position(raw, condition, field)", "None"),
        "getPageLayoutWidget",
    ),
    "input-object-key-position": (
        SEL,
        "                child.and_then(|(_, lit)| lit.key_position()),",
        "                None,",
        "bogusZzz",
    ),
    "input-value-position": (
        SEL,
        "                lit.position(),",
        "                None,",
        "first: \"one\"",
    ),
    "subscription-locations": (
        SEL,
        "        let mut errors = vec![\n"
        "            GraphQlError::validation(ANONYMOUS_SUBSCRIPTION_INTROSPECTION)\n"
        "                .with_locations(&[(field.line, field.column)]),\n"
        "        ];\n",
        "        let mut errors = vec![GraphQlError::validation(\n"
        "            ANONYMOUS_SUBSCRIPTION_INTROSPECTION,\n"
        "        )];\n",
        "the introspection refusal locates the top level field",
    ),
    "condition-offset": (
        SEL,
        "    Some(source_position(raw, found + 3))",
        "    Some(source_position(raw, found))",
        "getPageLayoutWidget",
    ),
    "parser-key-stamp": (
        GQL,
        "                    value.key_line = key_line;",
        "                    value.key_line = 0;",
        "bogusZzz",
    ),
    "parser-value-stamp": (
        GQL,
        "                    value.line = value_line;",
        "                    value.line = 0;",
        "first: \"one\"",
    ),
    "root-fields-current-workspace": (
        SEL,
        '    ("currentUserSessions", "UserSession"),\n    ("currentWorkspace", "Workspace"),\n',
        '    ("currentUserSessions", "UserSession"),\n',
        "currentWorkspace is declared by the live reference",
    ),
    "root-fields-record-permissions": (
        SEL,
        '    ("recordPermissions", "RecordPermissionsResult"),\n',
        "",
        "recordPermissions is declared by the live reference",
    ),
    "root-fields-complete-file-upload": (
        SEL,
        '    ("completeFileUpload", "FileWithSignedUrl"),\n',
        "",
        "completeFileUpload is declared by the live reference",
    ),
    "root-fields-create-file-upload": (
        SEL,
        '    ("createFileUpload", "FileUploadTarget"),\n',
        "",
        "createFileUpload is declared by the live reference",
    ),
}


GROUPS = {
    "locations": (
        "condition-offset",
        "input-object-key-position",
        "input-value-position",
        "object-spread-position",
        "parser-key-stamp",
        "parser-value-stamp",
        "subscription-locations",
        "union-spread-position",
    ),
    "root-fields": (
        "root-fields-current-workspace",
        "root-fields-record-permissions",
        "root-fields-complete-file-upload",
        "root-fields-create-file-upload",
    ),
}


def main():
    mode = sys.argv[1]
    if mode == "names":
        for name in GROUPS[sys.argv[2]]:
            print(name)
        return 0
    names = sys.argv[2:] or sorted(MUTANTS)
    root = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/"

    drifted = []
    for name in names:
        rel, old, new, expect = MUTANTS[name]
        text = open(root + rel).read()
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
        open(root + rel, "w").write(text.replace(source, target))
        print("%s %s %s" % (mode.upper(), name, rel))
    if drifted:
        print("ANCHOR_CENSUS_FAILED=%s" % " ".join(drifted))
        return 3
    return 0


if __name__ == "__main__":
    sys.exit(main())
