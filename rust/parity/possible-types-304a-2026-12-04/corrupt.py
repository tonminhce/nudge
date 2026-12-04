import pathlib
import sys

label = sys.argv[1]
source = pathlib.Path(sys.argv[2])
text = source.read_text()

# One anchor for all five flips: the single body line of `union_member_types`.
# It hits once, so no neighbouring-line scoping is needed. The bare clauses it
# contains are not unique in this file (`union_members(type_name)` occurs twice,
# `*name == type_name` eight times), which is why the flips rewrite the whole
# line rather than a fragment of it.
ANCHOR = (
    "    union_members(type_name).map(|members| "
    "members.iter().map(|(name, _)| *name).collect())"
)

VARIANTS = {
    # answers nothing at all
    "f1": "    None",
    # ignores its argument and always reads one fixed union
    "f2": (
        '    union_members("WidgetConfiguration").map(|members| '
        "members.iter().map(|(name, _)| *name).collect())"
    ),
    # drops one member out of the answer
    "f3": (
        "    union_members(type_name).map(|members| members.iter()"
        '.filter(|(name, _)| *name != "PathCommandMenuItemPayload")'
        ".map(|(name, _)| *name).collect())"
    ),
    # turns the not-a-union answer into an empty list
    "f4": (
        "    Some(union_members(type_name).map(|members| "
        "members.iter().map(|(name, _)| *name).collect()).unwrap_or_default())"
    ),
    # reverses registry order
    "f5": (
        "    union_members(type_name).map(|members| "
        "members.iter().map(|(name, _)| *name).rev().collect())"
    ),
}

if label not in VARIANTS:
    raise SystemExit("UNKNOWN_LABEL")

hits = text.count(ANCHOR)
assert hits == 1, f"PATTERN_HITS={hits}"
source.write_text(text.replace(ANCHOR, VARIANTS[label], 1))
print(f"CORRUPT_{label}_APPLIED=1")
