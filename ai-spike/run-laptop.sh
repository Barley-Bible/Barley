#!/bin/sh
# Every candidate model on this computer: a speed bench, then the
# questions. Usage: run-laptop.sh MODELS_DIR LIBRARY_DIR [THREADS]
models="$1"; library="$2"; threads="${3:-12}"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$here/results"
for m in "$models"/*/*.gguf; do
  name="$(basename "$m" .gguf)"
  "$here/target/release/ai-spike" bench --model "$m" --threads "$threads" --prompt 1500 --write 128 >> "$here/results/laptop-bench.tsv" || echo "$name bench failed" >&2
  "$here/target/release/ai-spike" ask --model "$m" --library "$library" --questions "$here/questions.json" --threads "$threads" --out "$here/results/laptop-$name.json" 2> "$here/results/laptop-$name.log" || echo "$name failed" >&2
done
