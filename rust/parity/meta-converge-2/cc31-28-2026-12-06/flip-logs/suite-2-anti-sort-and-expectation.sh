#!/bin/sh
# Second CC-31 order suite after the vacuity fix: the request-time-sort flip and the expectation-side
# flip each have to bite, and both pins have to be green on the restored tree.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge
SRC="$WT/rust/crates/server/src/metadata/api/selection.rs"
SNAP=/tmp/mc-cc31o-snapshot2.rs
cp "$SRC" "$SNAP"
cd "$WT/rust" || exit 3

# pre-flight: a compile error makes every leg read rc=101 with no test result line, which is not a flip
CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge cargo test -j 1 --no-run -p nudge-server --lib \
  > /tmp/mc-cc31o2-compile.log 2>&1
rc=$?
echo "PRECOMPILE|rc=$rc|$(grep -ac '^error' /tmp/mc-cc31o2-compile.log) error-lines"
[ "$rc" -eq 0 ] || exit 4

run() {
  local name=$1 test=$2
  local log=/tmp/mc-cc31o2-$name.log
  CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge cargo test -j 1 -p nudge-server --lib \
    "$test" -- --exact --test-threads=1 > "$log" 2>&1
  local rc=$?
  local ran=$(grep -ac 'test result:' "$log")
  printf 'LEG|%s|rc=%s|ran=%s|%s\n' "$name" "$rc" "$ran" "$(grep -a 'test result:' "$log" | head -1)"
  grep -a -m1 -A2 'panicked at' "$log" | tr '\n' ' ' | sed 's/  */ /g' | sed 's/^/    /'
  echo
  grep -a -m1 '^error' "$log" | sed 's/^/    COMPILE /'
  cp "$SNAP" "$SRC"
  echo "    restored_same=$(cmp -s "$SNAP" "$SRC" && echo yes || echo NO)"
}

# flip D: reinstate a request-time sort in union_member_types - the equality leg must catch it
python3 - <<'PY'
import pathlib
p = pathlib.Path("/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/crates/server/src/metadata/api/selection.rs")
t = p.read_text(encoding="utf8")
old = "    union_members(type_name).map(|members| members.iter().map(|(name, _)| *name).collect())"
new = ("    let mut names: Vec<&'static str> = union_members(type_name)\n"
       "        .map(|members| members.iter().map(|(name, _)| *name).collect())\n"
       "        .unwrap_or_default();\n"
       "    names.sort_unstable();\n"
       "    Some(names)")
assert t.count(old) == 1, "anchor matched %d times" % t.count(old)
p.write_text(t.replace(old, new), encoding="utf8")
print("FLIP_D request-time sort added inside union_member_types")
PY
run anti-sort metadata::api::selection::tests::a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe

# flip E: alphabetize BOTH the registry block and the expectation for one union. served then equals
# declared, so only the expectation-side leg can fire - that is the leg's whole job.
python3 - <<'PY'
import re
import pathlib

PATH = "/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/meta-converge/rust/crates/server/src/metadata/api/selection.rs"
src = pathlib.Path(PATH).read_text(encoding="utf8")


def split_entries(text):
    entries, depth, cur, in_str, esc = [], 0, "", False, False
    for ch in text:
        if in_str:
            cur += ch
            if esc:
                esc = False
            elif ch == "\\":
                esc = True
            elif ch == '"':
                in_str = False
            continue
        if ch == '"':
            in_str = True
            cur += ch
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        if ch == "," and depth == 0:
            entries.append(cur)
            cur = ""
        else:
            cur += ch
    if cur.strip():
        entries.append(cur)
    return entries


name_of = lambda e: re.search(r'"([A-Za-z0-9_]+)"', e).group(1)

# (1) registry block for PageLayoutWidgetPosition, members sorted by name
start = src.index("const UNION_REGISTRY: &[UnionEntry] = &[")
end = src.index("\n];", start)
region = src[start:end]
u = region.index('"PageLayoutWidgetPosition",')
lst = region.index("&[", u)
depth, i = 0, lst
while True:
    if region[i] in "([{":
        depth += 1
    elif region[i] in ")]}":
        depth -= 1
        if depth == 0:
            break
    i += 1
body = region[lst + 2:i]
entries = [e for e in split_entries(body) if e.strip()]
ordered = sorted(entries, key=name_of)
rebuilt = "&[" + ",".join("\n" + e.strip("\n ") for e in ordered) + ",\n        ]"
new_region = region[:lst] + rebuilt + region[i + 1:]
src = src[:start] + new_region + src[end:]

# (2) the same union's expectation list, sorted
old_exp = ('                "PageLayoutWidgetPosition",\n'
           '                &[\n'
           '                    "PageLayoutWidgetGridPosition",\n'
           '                    "PageLayoutWidgetVerticalListPosition",\n'
           '                    "PageLayoutWidgetCanvasPosition",\n'
           '                ],')
new_exp = ('                "PageLayoutWidgetPosition",\n'
           '                &[\n'
           '                    "PageLayoutWidgetCanvasPosition",\n'
           '                    "PageLayoutWidgetGridPosition",\n'
           '                    "PageLayoutWidgetVerticalListPosition",\n'
           '                ],')
assert src.count(old_exp) == 1, "expectation anchor matched %d times" % src.count(old_exp)
src = src.replace(old_exp, new_exp)
pathlib.Path(PATH).write_text(src, encoding="utf8")
print("FLIP_E registry and expectation both alphabetized for PageLayoutWidgetPosition: %s"
      % [name_of(e) for e in ordered])
PY
run expectation-alphabetized metadata::api::selection::tests::a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe

log=/tmp/mc-cc31o2-base.log
CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge cargo test -j 1 -p nudge-server --lib \
  metadata::api::selection::tests::a_declared_union -- --test-threads=1 > "$log" 2>&1
echo "BASE|rc=$?|ran=$(grep -ac 'test result:' "$log")|$(grep -a 'test result:' "$log" | head -1)"
