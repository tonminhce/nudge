import ast
import re

PATH = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch/rust/tools/api-surface-diff.py"

src = open(PATH).read()
m = re.search(r'_EMPTY_ARG_VERB_DEC_RE = re\.compile\(\n\s*r"@\(([^)]*)\)', src)
if not m:
    print("MUTANT_NOT_APPLIED anchor_missing")
    raise SystemExit(3)
blind = "|".join(name + "_ZZZ" for name in m.group(1).split("|"))
out = src[:m.start(1)] + blind + src[m.end(1):]
if out == src:
    print("MUTANT_NOT_APPLIED no_change")
    raise SystemExit(3)
ast.parse(out)
re.compile(blind)
open(PATH, "w").write(out)
print("MUTANT_APPLIED_OK SYNTAX_OK (no verb decorator registers its own base)")
