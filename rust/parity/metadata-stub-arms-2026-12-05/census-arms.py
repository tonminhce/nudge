#!/usr/bin/env python3
"""Which auth carriers have a real arm in the AUTHENTICATED dispatcher.

Arming is a `dispatch(ctx)` match arm, not a `STUB_ROOTS` row and not a `dispatch_public` arm: the
fallthrough `name if super::service::stub_root(name).is_some() => stub_root(ctx).await` answers every
declared name the match does not reach. Arms come in the three shapes this file actually uses — a
quoted literal, a resolved `const NAME: &str = "literal"` (earlier fleet censuses counted the const
identifier and scored the arm as missing), and a `|` alternation whose pattern spans lines at indent 8 —
and a guard (`if ctx.is_query` / `if !ctx.is_query`) belongs to the arm but is not part of its name. Only
the region from `pub async fn dispatch` to the stub fallthrough is read, so a `dispatch_public` arm
cannot be mistaken for an authenticated one.
"""

import os
import re
import subprocess
import sys

WT = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge"
HANDLERS = "rust/crates/server/src/metadata/api/handlers.rs"
CONST = re.compile(r'^\s*(?:pub\s+)?const\s+([A-Z][A-Z0-9_]*):\s*&str\s*=\s*"([^"]+)"')
ARM_START = re.compile(r'^        \S')
ARM_FRAGMENT = re.compile(r'^        \| ')
LITERAL = re.compile(r'"((?:[^"\\]|\\.)*)"')
CONST_ID = re.compile(r"\b([A-Z][A-Z0-9_]{2,})\b")

tip = subprocess.run(["git", "-C", WT, "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
shown = subprocess.run(["git", "-C", WT, "show", f"HEAD:{HANDLERS}"], capture_output=True, text=True)
source = shown.stdout.splitlines() if shown.returncode == 0 else open(f"{WT}/{HANDLERS}").read().splitlines()

const_table = {}
for line in source:
    found = CONST.match(line)
    if found:
        const_table[found.group(1)] = found.group(2)

start = None
for number, line in enumerate(source):
    if line.startswith("pub async fn dispatch("):
        start = number + 1
        break
if start is None:
    sys.exit("no `pub async fn dispatch(` in handlers.rs")

arms = {}
index = start
while index < len(source):
    line = source[index]
    if "stub_root(name).is_some()" in line:
        break
    if not ARM_START.match(line) or line.strip().startswith("//"):
        index += 1
        continue
    pattern = line.strip()
    if "=>" not in pattern:
        walk = index + 1
        while walk < len(source) and ARM_FRAGMENT.match(source[walk]):
            pattern += " " + source[walk].strip()
            if "=>" in source[walk]:
                break
            walk += 1
        else:
            pattern = ""
    if "=>" in pattern:
        head = pattern.split("=>")[0]
        names = set(LITERAL.findall(head))
        names.update(const_table[ident] for ident in CONST_ID.findall(head) if ident in const_table)
        for name in names:
            arms.setdefault(name, index + 1)
    index += 1

# The denominator travels with the instrument: an import in /tmp is what a sweep deletes, and a
# census that silently loses its carrier list reports ARMED 0/0 as if the queue were empty.
carrier_file = os.environ.get("CARRIER_ROOTS", f"{WT}/rust/parity/metadata-stub-arms-2026-12-05/carrier-roots.txt")
carriers = [name for name in open(carrier_file).read().split() if name]
armed = [name for name in carriers if name in arms]

print(f"REVISION={tip} SOURCE={'git HEAD' if shown.returncode == 0 else 'worktree'}")
print(f"AUTHENTICATED_ARMS={len(arms)} STR_CONSTS={len(const_table)} CARRIERS={len(carriers)}")
for name in carriers:
    if name in arms:
        print(f"ROOT {name} armed=1 handlers.rs:{arms[name]}")
    else:
        print(f"ROOT {name} armed=0")
print(f"ARMED {len(armed)}/{len(carriers)}")
