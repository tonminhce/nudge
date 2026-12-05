#!/usr/bin/env python3
"""Mutants for the metadata-plane upload family: the guard that decides whether a caller reaches the
uploader, the enum-literal adapter that lets a GraphQL folder name reach the storage slug, and the
delegation itself.

Each entry is (file, old, new, expect) where `expect` is the text the pin prints when THIS mechanism is
the one that failed. Every anchor must appear exactly once in its file, so `anchors` exits 3 on drift
rather than reporting a silent no-op mutation.
"""

import sys

SVC = "crates/server/src/metadata/api/service.rs"

MUTANTS = {
    "gate-accepts-any-flagged-caller": (
        SVC,
        """    if granted.is_some_and(|flags| {
        flags.iter().any(|candidate| {
            candidate
                .as_str()
                .is_some_and(|key| accepted.contains(&key))
        })
    }) {
""",
        "    if granted.is_some() {\n",
        "must surface the ai::errors::permission_flag_denied code",
    ),
    "gate-ignores-the-scoped-application-rule": (
        SVC,
        """            if calling_application_is_scoped(ctx.state, application.application_id).await {
""",
        """            if false
                && calling_application_is_scoped(ctx.state, application.application_id).await
            {
""",
        "the reference denies an AppTarball upload from a scoped calling application",
    ),
    "gate-ignores-workspace-activation": (
        SVC,
        "        if status.is_some_and(|status| workspace_is_activating(&status)) {\n",
        "        if false && status.is_some_and(|status| workspace_is_activating(&status)) {\n",
        "the reference's create guard returns before the flag list",
    ),
    "adapter-keeps-the-enum-literal": (
        SVC,
        """        if let Some(literal) = value.as_str() {
            if let Some(slug) = folder_slug_for_literal(literal) {
                *value = Value::String(slug.to_string());
            }
        }
""",
        "",
        "the metadata plane answers the reference's FileFolder enum",
    ),
    "delegation-answers-a-refusal-not-the-uploader": (
        SVC,
        """    crate::file::upload::graphql_complete_file_upload(ctx.state, ctx.workspace_id, ctx.selection)
        .await
""",
        """    Err(GraphQlError::internal("upload delegation removed"))
""",
        "the constraint that fired after the grant must be the missing file row",
    ),
    "guard-denial-stops-carrying-the-null-data-node": (
        SVC,
        """pub fn guard_denial_carries_null_data(operation_name: &str, code: &'static str) -> bool {
    upload_permission_gate_root(operation_name) && code == super::errors::FORBIDDEN
}
""",
        """pub fn guard_denial_carries_null_data(_operation_name: &str, _code: &'static str) -> bool {
    false
}
""",
        "must answer the bare null data node the reference's guard refusal carries",
    ),
}

GROUPS = {"upload-gate": tuple(sorted(MUTANTS))}


def selftest():
    root = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/"
    failed = []

    for name in sorted(MUTANTS):
        rel, old, new, _expect = MUTANTS[name]
        path = root + rel
        original = open(path).read()

        if original.count(old) != 1:
            print("SELFTEST %s ANCHOR_NOT_UNIQUE=%d" % (name, original.count(old)))
            failed.append(name)
            continue
        mutated = original.replace(old, new)
        if mutated == original:
            print("SELFTEST %s NO_OP_MUTANT" % name)
            failed.append(name)
            continue
        open(path, "w").write(mutated)
        reversion = open(path).read().replace(new, old)
        open(path, "w").write(reversion)
        if reversion != original:
            print("SELFTEST %s RESTORE_MISMATCH" % name)
            failed.append(name)
            continue
        print("SELFTEST %s apply=1 remove=1 identical=1" % name)

    if failed:
        print("SELFTEST_FAILED=%s" % " ".join(failed))
        return 3
    print("SELFTEST_MUTANTS=%d" % len(MUTANTS))
    return 0


def main():
    mode = sys.argv[1]
    if mode == "selftest":
        return selftest()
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
