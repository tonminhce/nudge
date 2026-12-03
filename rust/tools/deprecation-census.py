"""Classify every upstream `deprecationReason:` declaration by the decorator that carries it.

The differ's enum leg scores `isDeprecated` for ENUM values only, so the field/argument
half of the reference's deprecation surface has no row kind. This census turns that
invisible surface into a counted, per-decorator breakdown.
"""

import json
import os
import re
from collections import Counter
from collections import OrderedDict

UPSTREAM = "/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src"
DECORATORS = ("@Field", "@Args", "@InputField", "@Mutation", "@Query", "@Subscription", "@ResolveField")

reason_re = re.compile(
    r"deprecationReason:\s*(?:'([^']*)'|\"([^\"]*)\"|`([^`]*)`|([A-Za-z_][A-Za-z0-9_.]*))"
)
decorator_re = re.compile(r"^\s*(" + "|".join(re.escape(d) for d in DECORATORS) + r")\b")
field_re = re.compile(r"^\s*(?:readonly\s+|public\s+|static\s+)?([A-Za-z_][A-Za-z0-9_]*)\s*!?\s*[:({]")
enum_block_re = re.compile(r"valuesMap\s*:")


def nearest_decorator(lines, index):
    for back in range(index, max(-1, index - 12), -1):
        match = decorator_re.match(lines[back])
        if match:
            return match.group(1), back
    return None, None


def nearest_field(lines, index):
    for forward in range(index, min(len(lines), index + 14)):
        match = field_re.match(lines[forward])
        if match and match.group(1) not in ("deprecationReason", "nullable", "defaultValue", "description"):
            return match.group(1)
    return "?"


records = []
for root, dirs, files in os.walk(UPSTREAM):
    dirs[:] = [d for d in dirs if d not in ("node_modules", "dist", "__tests__")]
    for name in files:
        if not name.endswith(".ts"):
            continue
        path = os.path.join(root, name)
        try:
            text = open(path, encoding="utf-8").read()
        except (OSError, UnicodeDecodeError):
            continue
        if "deprecationReason" not in text:
            continue
        lines = text.splitlines()
        for i, line in enumerate(lines):
            if "deprecationReason" not in line:
                continue
            window = " ".join(lines[i:i + 3])
            match = reason_re.search(window)
            if not match:
                continue
            reason = next(g for g in match.groups() if g is not None)
            decorator, _ = nearest_decorator(lines, i)
            in_enum = any(enum_block_re.search(l) for l in lines[max(0, i - 8):i])
            records.append(
                OrderedDict(
                    (
                        ("file", path[len(UPSTREAM) + 1:]),
                        ("line", i + 1),
                        ("carrier", "enum-value" if in_enum else decorator or "other"),
                        ("field", nearest_field(lines, i)),
                        ("reason", reason),
                    )
                )
            )

carriers = Counter(r["carrier"] for r in records)
by_area = Counter(r["file"].split("/")[1] if "/" in r["file"] else r["file"] for r in records)
out = OrderedDict(
    (
        ("total", len(records)),
        ("byCarrier", OrderedDict(carriers.most_common())),
        ("byAreaTop", by_area.most_common(20)),
        ("enumValueDeprecations", [r for r in records if r["carrier"] == "enum-value"]),
        ("records", records),
    )
)
print(json.dumps(out, indent=1))
