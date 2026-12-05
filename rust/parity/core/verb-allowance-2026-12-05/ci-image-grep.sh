#!/bin/sh
# Is the abort root absent from the reference's SHIPPED code, not just from its live schema?
# Read-only: greps the running container's filesystem, never writes to it.
set -eu
NAMES="abortFileUpload createFileUpload completeFileUpload deleteFileUpload abortSignedS3Upload \
uploadAppTarball deleteApplicationFiles deleteFile cancelUpload abortUpload unlinkFile removeFiles"
OUT=${1:-ci-image-grep.txt}
: > "$OUT"
for name in $NAMES; do
  count=$(docker exec twenty-ref sh -lc "grep -ro '$name' /app/packages 2>/dev/null | wc -l" | tr -d ' ')
  printf "%-26s %s\n" "$name" "$count" | tee -a "$OUT"
done
printf "%s\n" "--- shipped packages ---" | tee -a "$OUT"
docker exec twenty-ref sh -lc 'ls /app/packages' | tee -a "$OUT"
printf "%s\n" "--- image ---" | tee -a "$OUT"
docker inspect --format '{{.Config.Image}} {{.Id}}' twenty-ref | tee -a "$OUT"
