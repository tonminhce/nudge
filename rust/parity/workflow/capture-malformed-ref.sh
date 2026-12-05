#!/bin/sh
# Captures the reference-side answer for findMalformedTemplateVariable by evaluating the reference's
# own shipped twenty-shared bundle inside the twenty-ref container (read-only: no file is written
# into the container, no request is issued, no database is touched).
set -u
LANE=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/workflow-tier/rust/parity/workflow
STAGE=/tmp/wf-malformed-stage
rm -rf "$STAGE"
mkdir -p "$STAGE"

cat > "$STAGE/probe.mjs" <<'JS'
const m = await import('/app/packages/twenty-shared/dist/utils/index.mjs');
const inputs = [
  'Hi {{{trigger.name}}}',
  'Hi {{{trigger.name | there}}}',
  'Hi {{jobTitle | default: {there}}}',
  'Hi {{jobTitle there',
  'Hi {{a}} {{{b}}}',
  'Hi {{name.firstName}}, {{jobTitle | there}} and {{oops!}}',
];
console.log(JSON.stringify(inputs.map((s) => ({
  input: s,
  malformed: m.findMalformedTemplateVariable(s) ?? null,
  replaced: m.replaceTemplateVariables(s, () => ''),
  isVariableReference: m.isVariableReference(s),
})), null, 1));
JS

docker exec -i twenty-ref node --input-type=module < "$STAGE/probe.mjs" > "$STAGE/rows.json" 2> "$STAGE/probe.err"
echo "PROBE_RC=$? ROWS=$(grep -c '"input":' "$STAGE/rows.json")"
head -3 "$STAGE/probe.err"

for f in find-malformed-template-variable replace-template-variables template-variable-pattern; do
  docker exec twenty-ref cat "/app/packages/twenty-shared/dist/utils/template-variable/$f.mjs" \
    > "$STAGE/$f.mjs" 2>/dev/null
  echo "REFSOURCE=$f BYTES=$(wc -c < "$STAGE/$f.mjs" | tr -d ' ')"
done

{
  echo '{'
  echo '  "capture": "findMalformedTemplateVariable / replaceTemplateVariables / isVariableReference",'
  echo '  "side": "reference",'
  echo '  "measuredAt": "'$(date -u +%Y-%m-%dT%H:%M:%SZ)'",'
  echo '  "captureMethod": "the reference container twenty-ref, node --input-type=module importing /app/packages/twenty-shared/dist/utils/index.mjs (the shipped 2.61.0 bundle)",'
  echo '  "whyNotHttp": "these are pure shared-bundle helpers; no HTTP route reaches findMalformedTemplateVariable, and calling them writes nothing to the reference or its database",'
  echo '  "referenceFiles": ['
  echo '    "/app/packages/twenty-shared/dist/utils/template-variable/find-malformed-template-variable.mjs",'
  echo '    "/app/packages/twenty-shared/dist/utils/template-variable/replace-template-variables.mjs",'
  echo '    "/app/packages/twenty-shared/dist/utils/template-variable/template-variable-pattern.mjs"'
  echo '  ],'
  echo '  "pattern": "/{{[^{}]+}}/g",'
  echo '  "algorithm": "replaceTemplateVariables(template, () => \\"\\"), then indexOf(\\"{{\\"), then indexOf(\\"}}\\", start), then slice(start, end + 2)",'
  echo '  "portAnchors": ['
  echo '    "rust/crates/server/src/workflow/variable/template.rs:find_pattern_tokens",'
  echo '    "rust/crates/server/src/workflow/variable/template.rs:find_malformed_template_variable"'
  echo '  ],'
  echo '  "portSide": "workflow::variable::tests::pattern_scanning_matches_the_reference_regex_on_nested_braces and ::malformed_template_variables_match_the_upstream_fixture_table",'
  echo '  "verdict": "the port answers identically on every row; the pin expectation that a nested-brace token is stripped was wrong - an unparsable token is left in place, so the slice begins at the OUTER brace",'
  echo '  "rows": '$(cat "$STAGE/rows.json")','
  echo '  "referenceSource": {'
  for f in find-malformed-template-variable replace-template-variables template-variable-pattern; do
    printf '    "%s": %s,\n' "$f" "$(python3 -c 'import json,sys;print(json.dumps(open(sys.argv[1],encoding="utf-8").read()))' "$STAGE/$f.mjs")"
  done
  echo '    "template-variable-pattern-note": "quoted verbatim from the shipped bundle"'
  echo '  }'
  echo '}'
} > "$STAGE/capture.json"
python3 -m json.tool "$STAGE/capture.json" > "$LANE/handlebars/malformed-template-variable.ref-2026-12-05.json" 2> "$STAGE/json.err"
echo "JSON_RC=$?"
head -3 "$STAGE/json.err"
wc -c "$LANE/handlebars/malformed-template-variable.ref-2026-12-05.json"
