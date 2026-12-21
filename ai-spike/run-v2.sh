#!/bin/sh
# Prompt v2 at two source budgets for the chosen models (questions only).
# Usage: run-v2.sh LIBRARY_DIR THREADS QUESTIONS.json PREFIX MODEL.gguf...
# Results: results/PREFIX-BUDGET-MODEL.json and .log
library="$1"; threads="$2"; questions="$3"; prefix="$4"; shift 4
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$here/results"
for m in "$@"; do
  name="$(basename "$m" .gguf)"
  for b in 6000 3000; do
    "$here/target/release/ai-spike" ask --v 2 --budget $b --model "$m" --library "$library" --questions "$questions" --threads "$threads" --out "$here/results/$prefix-$b-$name.json" 2> "$here/results/$prefix-$b-$name.log" || echo "$name $b failed" >&2
  done
done
