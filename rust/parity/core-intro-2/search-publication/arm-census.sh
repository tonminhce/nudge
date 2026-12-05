#!/bin/sh
# BLOCK B, static half: the spelling inventory for every core-plane operation. No cargo, no rustc -
# this only greps the declaration surface, so it runs inside a build hold.
#
# The census rule is that a core operation carries BOTH spellings: its entry in the CORE_ROOT_FIELDS
# catalog and a guarded dispatch arm. A root unpublished from introspection must keep the guarded
# string form even with no catalog entry and no arm, which is the position `search` is in.
set -u
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/core-introspection
G=rust/crates/server/src/query/entry/graphql.rs
S=rust/crates/server/src/query/entry/schema.rs
OUT=$WT/rust/parity/core-intro-2/search-publication/arm-census.txt

# first LABEL FILE REGEX  ->  "LABEL@line" or empty
first() {
  hit=$(grep -nE "$3" "$WT/$2" | head -1 | cut -d: -f1)
  [ -n "$hit" ] && printf '%s@%s' "$1" "$hit"
}

# the CORE_ROOT_FIELDS block only, so a literal in a test list cannot masquerade as a catalog entry
CATALOG_BLOCK=$(awk '/^const CORE_ROOT_FIELDS/,/^\];/' "$WT/$G" | grep -nE '^\s+"' | sed 's/^[0-9]*://')

{ printf '# core-plane spelling inventory (%s, tip %s)\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    "$(git -C "$WT" rev-parse --short HEAD)"
  printf '# catalog = CORE_ROOT_FIELDS entry (block-scoped), arm = guarded match arm,\n'
  printf '# dispatch = field.name test, classify = schema.rs test, publish = field_entry in the\n'
  printf '# spec table, hide = name listed in a CORE_HIDDEN_INTROSPECTION_* const\n\n'
  printf '%-19s| %-10s| %-8s| %-11s| %-12s| %-12s| %-9s| %s\n' \
    root catalog arm dispatch classify publish hide verdict
  for name in recordPermissions coreWorkflows createFileUpload completeFileUpload answerToolCall search; do
    cat_l=""
    echo "$CATALOG_BLOCK" | grep -qE "\"$name\"" && cat_l="catalog"
    arm_l=$(first '' "$G" "\"$name\" (=>|if )" | sed 's/^@/arm@/')
    disp_l=$(first 'disp' "$G" "field\.name (==|!=) \"$name\"")
    cls_l=$(first 'cls' "$S" "(==|!=) \"$name\"")
    pub_l=$(first 'pub' "$G" "field_entry\(\"$name\"")
    if [ -z "$pub_l" ]; then
      # field_entry( and its name argument sit on separate lines where rustfmt broke the call
      pub_line=$(awk -v pat="\"$name\"," '/field_entry\($/{getline nx; if (index(nx,pat)) {print NR; exit}}' "$WT/$G")
      [ -n "$pub_line" ] && pub_l="pub@$pub_line"
    fi
    hide_l=""
    [ "$name" = "search" ] && hide_l=$(first 'hide' "$G" '^const CORE_HIDDEN_INTROSPECTION_FIELDS')
    v=OK
    case "$name" in
      search)
        { [ -z "$cat_l" ] && [ -z "$arm_l" ] && [ -n "$disp_l" ] && [ -n "$cls_l" ] && [ -n "$hide_l" ]; } \
          || v=CHECK
        ;;
      *)
        { [ -n "$cat_l" ] && [ -n "$arm_l" ]; } || v=MISSING
        ;;
    esac
    printf '%-19s| %-10s| %-8s| %-11s| %-12s| %-12s| %-9s| %s\n' "$name" \
      "${cat_l:-none}" "${arm_l:-none}" "${disp_l:-none}" "${cls_l:-none}" "${pub_l:-none}" \
      "${hide_l:-none}" "$v"
  done
  printf '\n# every guarded-string spelling of the unpublished root\n'
  grep -nE '(==|!=) "search"' "$WT/$G" "$WT/$S" | sed "s|^$WT/||"
  printf '\n# the CORE_ROOT_FIELDS block and the hide consts\n'
  awk '/^const CORE_ROOT_FIELDS/,/^\];/' "$WT/$G" | sed "s|^|graphql.rs:|"
  grep -nE '^const CORE_HIDDEN' "$WT/$G" | sed "s|^|graphql.rs:|"
} > "$OUT"
cat "$OUT"
