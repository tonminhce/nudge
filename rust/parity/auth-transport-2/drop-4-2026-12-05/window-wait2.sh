#!/bin/sh
# Fires once when the auth-transport build window genuinely opens: no compiler in the fleet, no
# canonical gate, usable RAM at or above 6 GiB and swap used below 3 GiB. Silent while closed.
# The measurement is python because an unquoted heredoc silently mangles the swap regex, and an
# empty swap value compares as zero, which would make the condition pass vacuously.
while :; do
  read -r usable swap cargo rustc gate <<EOF
$(python3 -c "
import re, subprocess
vm = subprocess.run(['vm_stat'], capture_output=True, text=True).stdout
ps = int(re.search(r'page size of (\d+)', vm).group(1))
def pages(label):
    return int(re.search(label + r':\s+(\d+)\.', vm).group(1))
usable = sum(pages(k) for k in ('Pages free', 'Pages speculative', 'Pages inactive')) * ps / 2**30
sw = subprocess.run(['sysctl', '-n', 'vm.swapusage'], capture_output=True, text=True).stdout
used = float(re.search(r'used = ([0-9.]+)M', sw).group(1)) / 1024
def count(*args):
    r = subprocess.run(['pgrep'] + list(args), capture_output=True, text=True)
    return len([x for x in r.stdout.split() if x])
print('%.2f %.2f %d %d %d' % (usable, used, count('-x','cargo'), count('-x','rustc'),
      count('-f','gat[e]-batch.sh','test-worksac[e].sh')))
")
EOF
  case "$usable$swap$cargo$rustc$gate" in
    *[!0-9.]*|"") sleep 90; continue ;;
  esac
  if [ "$cargo" = 0 ] && [ "$rustc" = 0 ] && [ "$gate" = 0 ] && \
     awk -v u="$usable" 'BEGIN{exit !(u>=6)}' && \
     awk -v w="$swap" 'BEGIN{exit !(w<3)}'; then
    echo "BUILD_WINDOW_OPEN usable=${usable}GiB swap_used=${swap}GiB cargo=${cargo} rustc=${rustc} gate=${gate}"
    exit 0
  fi
  if [ "${TEST:-0}" = 1 ]; then
    echo "PROBE usable=${usable}GiB swap_used=${swap}GiB cargo=${cargo} rustc=${rustc} gate=${gate}"
    exit 0
  fi
  sleep 90
done
