#!/bin/sh
# barley-ai's pipeline (--v 3) on all 53 questions at one budget.
# Usage: run-v3.sh LIBRARY_DIR THREADS BUDGET MODEL.gguf...
library="$1"; threads="$2"; budget="$3"; shift 3
here="$(cd "$(dirname "$0")" && pwd)"
all="$(mktemp)"
python3 -I -c 'import json,sys; json.dump(json.load(open(sys.argv[1]))+json.load(open(sys.argv[2])), open(sys.argv[3],"w"))' "$here/questions.json" "$here/questions-more.json" "$all"
for m in "$@"; do
  name="$(basename "$m" .gguf)"
  "$here/target/release/ai-spike" ask --v 3 --budget "$budget" --model "$m" --library "$library" --questions "$all" --threads "$threads" --out "$here/results/v3-$budget-$name.json" 2> "$here/results/v3-$budget-$name.log" || echo "$name failed" >&2
done
rm -f "$all"
