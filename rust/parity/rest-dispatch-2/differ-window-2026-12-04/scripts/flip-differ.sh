#!/bin/sh
# RED/GREEN pair for the differ's capture-window pin (#251 row 3).
WT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/rest-dispatch-2
SRC=$WT/rust/tools/api-surface-diff.py
GREEN=/tmp/rd2/diff-green.py
LOG=/tmp/rd2/flip-differ.log
: > "$LOG"
cp "$SRC" "$GREEN" || exit 2

leg() {
  name=$1
  ( cd "$WT/rust" && python3 tools/api-surface-diff.py --dispatch-clear-selftest ) \
    > "/tmp/rd2/flip-differ-$name.log" 2>&1
  rc=$?
  ( cd "$WT/rust" && python3 tools/api-surface-diff.py --differ-fidelity-selftest ) \
    > "/tmp/rd2/flip-differ-$name-fid.log" 2>&1
  frc=$?
  {
    echo "LEG=$name RC=$rc FIDELITY_RC=$frc"
    echo "FAILED_LINES=$(grep -c '^FAIL ' "/tmp/rd2/flip-differ-$name.log")"
    grep -E '^FAIL ' "/tmp/rd2/flip-differ-$name.log" | head -4 | sed 's/^/MARK /'
  } >> "$LOG"
  cp "$GREEN" "$SRC"
}

mutate() {
  python3 - "$SRC" "$1" <<'PY'
import sys
path, kind = sys.argv[1], sys.argv[2]
text = open(path).read()
before = text
if kind == "ref_back_to_200":
    # the historic asymmetry: reference 200, port 240
    text = text.replace(
        '            return resp.status, resp.read()[:PROBE_HEAD_WINDOW].decode("utf-8", "replace")\n'
        '    except urllib.error.HTTPError as err:\n'
        '        return err.code, err.read()[:PROBE_HEAD_WINDOW].decode("utf-8", "replace")\n'
        '    except Exception as exc:\n'
        '        return 0, str(exc)[:200]\n\n\ndef http_probe',
        '            return resp.status, resp.read()[:200].decode("utf-8", "replace")\n'
        '    except urllib.error.HTTPError as err:\n'
        '        return err.code, err.read()[:200].decode("utf-8", "replace")\n'
        '    except Exception as exc:\n'
        '        return 0, str(exc)[:200]\n\n\ndef http_probe',
    )
elif kind == "window_200":
    text = text.replace("PROBE_HEAD_WINDOW = 240", "PROBE_HEAD_WINDOW = 200")
if text == before:
    print("MUTANT_NOT_APPLIED=%s" % kind)
    sys.exit(9)
open(path, "w").write(text)
print("MUTANT_APPLIED=%s" % kind)
PY
}

for spec in "ref_back_to_200 red-asymmetric" "window_200 red-both-200"; do
  set -- $spec
  echo "=== FLIP $1" >> "$LOG"
  mutate "$1" >> "$LOG" 2>&1
  leg "$2"
  diff -q "$GREEN" "$SRC" >> "$LOG" 2>&1 && echo "RESTORED_IDENTICAL=$1" >> "$LOG"
done

echo "=== FINAL GREEN" >> "$LOG"
leg green
diff -q "$GREEN" "$SRC" >> "$LOG" 2>&1 && echo "RESTORED_IDENTICAL=final" >> "$LOG"
git -C "$WT" diff --stat -- rust/tools/api-surface-diff.py >> "$LOG" 2>&1
echo "FLIP_DONE=$(date -u +%Y-%m-%dT%H:%M:%SZ)" >> "$LOG"
