#!/usr/bin/env python3
"""Static checks on the framing flip expectations, runnable without a compile.

Three failure modes this catches, all of which cost a cold build when they are only found inside a flip
run: a `WANT` that no assertion can emit (`assert_eq!(..., "leg {name}")` prints `"leg " + name`, so a
WANT that quotes the tail of an interpolated message must not also carry the `leg ` prefix); a mutant
whose witness lives in the *other* file of the pin module; and a duplicated dict key, which python
resolves silently by keeping the last entry, so the censored anchor and the intended WANT never run.

The witness set is every file the group touches, because the payload-framing pin, the resolution pin and
the direct query-less pin all live in `api.rs` while one mutant edits `graphql.rs`.
"""

import ast
import re
import sys

sys.path.insert(0, ".")
import flip_mutate as fm  # noqa: E402

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/"
TUPLE_OPEN = re.compile(r"^\s{12}\(\s*$")
NAME_LINE = re.compile(r'^\s{12,16}"([^"]{6,})",\s*$')
LEG_LITERAL = re.compile(r'"(leg (?:\{\w+\})?[^"]*)"')


def forms(path):
    with open(WT + path) as handle:
        source = handle.read().splitlines()
    names = set()
    for index, line in enumerate(source):
        if TUPLE_OPEN.match(line):
            for follow in source[index + 1 : index + 5]:
                found = NAME_LINE.match(follow)
                if found:
                    names.add(found.group(1))
                    break
    emitted = {f"leg {name}" for name in names}
    for line in source:
        for literal in LEG_LITERAL.findall(line):
            if "{" not in literal:
                emitted.add(literal)
                continue
            variable = re.search(r"\{(\w+)\}", literal).group(1)
            for name in names:
                emitted.add(literal.replace("{" + variable + "}", name))
    return "\n".join(source), emitted


def duplicate_keys(path):
    tree = ast.parse(open(WT + path).read())
    report = []
    for node in ast.walk(tree):
        if isinstance(node, ast.Dict):
            seen = {}
            for key in node.keys:
                if isinstance(key, ast.Constant) and isinstance(key.value, str):
                    seen.setdefault(key.value, 0)
                    seen[key.value] += 1
            shadowed = [name for name, count in seen.items() if count > 1]
            if shadowed:
                report.append((len(node.keys), shadowed))
    return report


for count, shadowed in duplicate_keys("parity/metadata-parse-framing-2026-12-04/flip_mutate.py"):
    print(f"DUPLICATE_KEYS dict_size={count} shadowed={' '.join(sorted(set(shadowed)))}")

witnesses = {}
for group in ("FRAMING_MUTANTS", "SIZE_MUTANTS"):
    entries = getattr(fm, group)
    for path in {entry[0] for entry in entries.values()}:
        if path not in witnesses:
            witnesses[path] = forms(path)
    bad = []
    for mutant, entry in entries.items():
        want = entry[-1]
        reachable = any(want in text or any(form.startswith(want) for form in emitted)
                        for text, emitted in witnesses.values())
        if not reachable:
            bad.append(mutant)
        print(f"WANT {mutant} hit={1 if reachable else 0} target={entry[0].split('/')[-1]} \"{want}\"")
    print(f"GROUP {group} MUTANTS={len(entries)} UNGREPPABLE={len(bad)} {' '.join(bad)}")
    if len(entries) != len(set(entries)):
        print(f"GROUP {group} KEY_COUNT_MISMATCH")
sys.exit(0)
