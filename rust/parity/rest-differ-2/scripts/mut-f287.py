import ast

PATH = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch/rust/tools/api-surface-diff.py"
OLD = 'dispatch_control["clears"]) == "covered":'
NEW = 'dispatch_control["clears"]) is not None:'

src = open(PATH).read()
if src.count(OLD) != 1:
    print("MUTANT_NOT_APPLIED anchor_occurrences=%d" % src.count(OLD))
    raise SystemExit(3)
out = src.replace(OLD, NEW)
ast.parse(out)
open(PATH, "w").write(out)
print("MUTANT_APPLIED_OK SYNTAX_OK (release condition accepts any handler answer)")
