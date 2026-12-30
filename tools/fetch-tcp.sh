#!/bin/sh
# fetch-tcp.sh ID...: download Text Creation Partnership transcriptions
# (github.com/textcreationpartnership/<ID>, CC0) at their current commit into
# data/sources/tcp/<ID>/<ID>.xml, with the commit in COMMIT beside it. Each
# file is untrusted data in a folder of its own; one already there is kept.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
for id in "$@"; do
    case $id in
        A[0-9][0-9][0-9][0-9][0-9]|B[0-9][0-9][0-9][0-9][0-9]) ;;
        *) echo "not a TCP id: $id" >&2; exit 1 ;;
    esac
    dir="$root/data/sources/tcp/$id"
    if [ -s "$dir/$id.xml" ] && [ -s "$dir/COMMIT" ]; then
        continue
    fi
    commit=$(curl -sf "https://api.github.com/repos/textcreationpartnership/$id/commits?per_page=1" | grep -m1 '"sha"' | sed 's/.*"sha": *"\([0-9a-f]*\)".*/\1/')
    [ ${#commit} = 40 ] || { echo "$id: no commit found" >&2; exit 1; }
    mkdir -p "$dir"
    curl -sf -o "$dir/$id.xml" "https://raw.githubusercontent.com/textcreationpartnership/$id/$commit/$id.xml"
    echo "$commit" > "$dir/COMMIT"
    echo "$id $commit $(wc -c < "$dir/$id.xml") bytes"
    sleep 1
done
