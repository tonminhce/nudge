#!/bin/sh
# Emit one line when the build window opens, then exit.
# Gates: usable RAM >= 6 GiB, swap used < 3 GiB, no cargo/rustc alive, no canonical gate/harness alive.
# The bracket classes stop this script's own argv from matching the pgrep patterns.
set -u
i=0
while [ "$i" -lt 120 ]; do
  i=$((i + 1))
  free=$(vm_stat | awk '/Pages free/{f=$3} /Pages speculative/{s=$3} /Pages inactive/{a=$3} /Pages purgeable/{p=$3} END{gsub(/\./,"",f);gsub(/\./,"",s);gsub(/\./,"",a);gsub(/\./,"",p); printf "%.1f", (f+s+a+p)*4096/1073741824}')
  swap=$(sysctl -n vm.swapusage | sed -n 's/.*used = \([0-9.]*\)M.*/\1/p')
  cargo=$(pgrep -x car[g]o | wc -l | tr -d ' ')
  rustc=$(pgrep -x rus[t]c | wc -l | tr -d ' ')
  gate=$(pgrep -f 'gate-batc[h]|test-workspac[e]' | wc -l | tr -d ' ')
  ok=$(awk -v f="$free" -v s="$swap" -v c="$cargo" -v r="$rustc" -v g="$gate" 'BEGIN{print (f>=6 && s<3072 && c==0 && r==0 && g==0) ? 1 : 0}')
  if [ "$ok" = "1" ]; then
    echo "WINDOW_OPEN usable_gib=$free swap_used_mib=$swap cargo=$cargo rustc=$rustc gate=$gate"
    exit 0
  fi
  sleep 30
done
echo "WINDOW_STILL_CLOSED usable_gib=$free swap_used_mib=$swap cargo=$cargo rustc=$rustc gate=$gate"
