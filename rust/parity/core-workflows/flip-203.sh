cd /Users/tonminh-mac/Documents/GitHub/nudge || exit 1
FILE=rust/crates/server/src/query/entry/graphql.rs
python3 - "$FILE" <<'PY'
import sys
path = sys.argv[1]
lines = open(path).read().split("\n")
start = next(i for i, l in enumerate(lines) if l.startswith('        "answerToolCall" if !is_query => {'))
depth = 0
end = start
for i in range(start, len(lines)):
    depth += lines[i].count("{") - lines[i].count("}")
    if depth == 0 and i > start:
        end = i
        break
del lines[start:end + 1]
open(path, "w").write("\n".join(lines))
print("REMOVED_ARM_LINES=%s..%s" % (start + 1, end + 1))
PY
if [ $? -ne 0 ]; then echo "FLIP_PREP_FAILED"; exit 1; fi
cd rust || exit 1
export NUDGE_TEST_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5444/nudge_answer_test
export TEST_REDIS_URL=redis://127.0.0.1:6379/9
export TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15
export NUDGE_REQUIRE_REDIS_TESTS=1
cargo test -j 2 -p nudge-server --lib -- query::entry::graphql::tests::answer_tool_call > /tmp/cw-flip-red.log 2>&1
echo "FLIP_RED_RC=$?"
cd /Users/tonminh-mac/Documents/GitHub/nudge || exit 1
git checkout -- rust/crates/server/src/query/entry/graphql.rs
echo "ARM_RESTORED=$(grep -c 'answerToolCall\" if !is_query' rust/crates/server/src/query/entry/graphql.rs)"
git status --porcelain rust/crates/server/src/query/entry/graphql.rs
cd rust || exit 1
cargo test -j 2 -p nudge-server --lib -- query::entry::graphql::tests::answer_tool_call > /tmp/cw-flip-green.log 2>&1
echo "FLIP_GREEN_RC=$?"
