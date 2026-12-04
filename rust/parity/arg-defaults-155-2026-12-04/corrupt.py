import sys

label = sys.argv[1]
path = sys.argv[2]
text = open(path).read()

row = '("agentRuns", &[("limit", "100")])'
array = '&[("limit", "100")]'

if label == "f1":
    target, new_text = row, '("agentRuns", &[("limit", "\\"100\\"")])'
elif label == "f2":
    target, new_text = '("limit", "100")', '("limit", "10O")'
elif label == "f3":
    target, new_text = array, '&[("limit", "100"), ("limit", "100")]'
elif label == "f4":
    target, new_text = row + ",\n", row + ",\n    " + row + ",\n"
elif label == "f5":
    target = ".find(|(name, _)| *name == arg)"
    new_text = ".find(|(name, _)| *name != arg)"
else:
    raise SystemExit("UNKNOWN_LABEL")

assert text.count(target) == 1, f"PATTERN_HITS={text.count(target)}"
out = text.replace(target, new_text, 1)
assert out != text, "PATTERN_NOT_FOUND"
open(path, "w").write(out)
print(f"CORRUPT_{label}_APPLIED=1")
