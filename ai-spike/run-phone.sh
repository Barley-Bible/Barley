#!/bin/sh
# The spike on a phone over adb (D36 step 1). Nothing is installed: every
# file goes in /data/local/tmp/ai-spike, and the folder is deleted at the
# end, also on failure or Ctrl-C. One model is on the phone at a time.
#
# Usage: run-phone.sh LIBRARY_DIR MODEL.gguf...
#   THREADS="3 4 5"   thread counts for the speed test (bench); at 6 or more
#                     threads land on the little cores and writing slows down
#   ASK_THREADS=4     threads for the ten questions
#   BIN=...           the binary (default: the arm64 CPU build; the Vulkan
#                     build is target/vulkan/aarch64-linux-android/release/ai-spike)
#   GPU_LAYERS=99     with the Vulkan build: layers on the GPU (default 0)
#   N=10              how many of the ten questions (fewer for a dry run)
#   ADB=...           adb (default: the SDK's)
# Results go to results/phone-<date>/.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
library="$1"; shift
adb="${ADB:-$HOME/Android/Sdk/platform-tools/adb}"
bin="${BIN:-$here/target/aarch64-linux-android/release/ai-spike}"
threads="${THREADS:-3 4 5}"
ask_threads="${ASK_THREADS:-4}"
gpu="--gpu-layers ${GPU_LAYERS:-0}"
d=/data/local/tmp/ai-spike

n=$("$adb" devices | awk 'NR > 1 && $2 == "device"' | wc -l)
if [ "$n" != 1 ]; then
  echo "need exactly one phone connected; adb devices says:" >&2
  "$adb" devices >&2
  exit 1
fi
model_name="$("$adb" shell getprop ro.product.model | tr -d '\r')"
echo "phone: $model_name, Android $("$adb" shell getprop ro.build.version.release | tr -d '\r')"
"$adb" shell df -h /data | tail -1

out="$here/results/phone-$(date +%Y%m%d-%H%M)"
mkdir -p "$out"
echo "$model_name" > "$out/device.txt"
"$adb" shell cat /proc/cpuinfo > "$out/cpuinfo.txt"

# keep the screen on while plugged in, as when the app is in use (with the
# screen off the scheduler moves the threads onto the little cores); the
# setting is put back afterwards
stay_on="$("$adb" shell settings get global stay_on_while_plugged_in | tr -d '\r')"
cleanup() {
  "$adb" shell pkill ai-spike 2>/dev/null || true
  "$adb" shell rm -rf "$d" || true
  echo "removed $d from the phone"
  "$adb" shell settings put global stay_on_while_plugged_in "${stay_on:-0}" || true
  echo "stay awake while plugged in: back to ${stay_on:-0}"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
"$adb" shell svc power stayon usb
"$adb" shell input keyevent KEYCODE_WAKEUP

"$adb" shell mkdir -p "$d/lib" "$d/models"
"$adb" push -q "$bin" "$d/ai-spike"
"$adb" shell chmod 755 "$d/ai-spike"
for f in "$library"/*.sheaf; do "$adb" push -q "$f" "$d/lib/"; done

# ten questions across the kinds: commentary, Bible text, the known faults,
# and one the sources can't answer
python3 -I -c '
import json, sys
ids = ["jn3-born-again", "gen1-day", "gen3-serpent", "isa53-suffer", "mt16-rock", "ex20-sabbath", "job1-satan", "mic6-require", "rev20-thousand", "no-lewis"]
qs = {q["id"]: q for f in sys.argv[1:3] for q in json.load(open(f))}
json.dump([qs[i] for i in ids][:int(sys.argv[4])], open(sys.argv[3], "w"))
' "$here/questions.json" "$here/questions-more.json" "$out/questions.json" "${N:-10}"
"$adb" push -q "$out/questions.json" "$d/questions.json"

# temperature and battery, as the shell user can read them
state() {
  echo "== $1 $(date +%T)"
  "$adb" shell dumpsys battery | grep -E 'level|temperature|status|powered' | tr -d '\r'
  echo "current_now (µA): $("$adb" shell cat /sys/class/power_supply/battery/current_now 2>/dev/null | tr -d '\r')"
  "$adb" shell dumpsys thermalservice | sed -n '/Current temperatures from HAL/,/^$/p' | tr -d '\r'
}

for m in "$@"; do
  name="$(basename "$m" .gguf)"
  echo "== $name"
  "$adb" push -q "$m" "$d/models/"
  want="$(sha256sum "$m" | cut -d' ' -f1)"
  got="$("$adb" shell sha256sum "$d/models/$(basename "$m")" | cut -d' ' -f1)"
  if [ "$want" != "$got" ]; then
    echo "$name: the copy on the phone doesn't match ($got, not $want)" >&2
    exit 1
  fi
  pm="$d/models/$(basename "$m")"

  state "before $name" >> "$out/state.txt"
  for t in $threads; do
    "$adb" shell "$d/ai-spike" bench $gpu --model "$pm" --threads "$t" --prompt 1050 --write 128 2>/dev/null | tee -a "$out/bench.txt"
  done
  state "after bench $name" >> "$out/state.txt"

  # every 10 s while the questions run: battery current and temperature
  ( while :; do
      printf '%s\t%s\t%s\n' "$(date +%T)" \
        "$("$adb" shell cat /sys/class/power_supply/battery/current_now 2>/dev/null | tr -d '\r')" \
        "$("$adb" shell dumpsys battery | awk '/temperature/ {print $2}' | tr -d '\r')"
      sleep 10
    done ) > "$out/samples-$name.tsv" &
  sampler=$!
  "$adb" shell "cd $d && ./ai-spike ask $gpu --v 3 --budget 3000 --model $pm --library lib --questions questions.json --threads $ask_threads --out r.json" \
    2> "$out/ask-$name.log" || echo "$name: ask failed (see ask-$name.log)" >&2
  kill "$sampler" 2>/dev/null || true
  "$adb" pull -q "$d/r.json" "$out/ask-$name.json" || true
  state "after questions $name" >> "$out/state.txt"
  "$adb" shell rm -f "$pm" "$d/r.json"
done
echo "results in $out"
