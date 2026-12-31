#!/bin/sh
# ocrs_all.sh ID IMGDIR OUTDIR LEAF...: fetch each leaf's page image and OCR it with ocrs
id=$1; img=$2; out=$3; shift 3
for n in "$@"; do
  f="$img/$n.jpg"
  if [ ! -s "$f" ]; then
    sleep 1
    curl -sfL --retry 6 --retry-all-errors --retry-delay 3 "https://archive.org/download/$id/page/leaf${n}_w1600.jpg" -o "$f" || { echo "fail $n"; rm -f "$f"; continue; }
  fi
  [ -s "$out/$n.txt" ] || ocrs "$f" -o "$out/$n.txt" 2>/dev/null
done
echo done
