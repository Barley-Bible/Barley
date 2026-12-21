#!/bin/sh
# fetch-se.sh PATH OUTDIR: download a Standard Ebooks "advanced" EPUB (PATH as in
# /ebooks/PATH, e.g. john-bunyan/the-pilgrims-progress) through its download page,
# into its own folder with SOURCE and FETCHED beside it. Never follow the
# site's /honeypot link: it bans the address.
set -eu
p="$1"; out="$2"
base=$(echo "$p" | cut -d/ -f1-2 | tr / _)
extra=$(echo "$p" | cut -s -d/ -f3)
name="$base${extra:+_$extra}_advanced.epub"
page=$(curl -sfL "https://standardebooks.org/ebooks/$p/downloads/$name")
url=$(printf '%s' "$page" | grep -o 'http-equiv="refresh" content="0; url=[^"]*"' | sed 's/.*url=//; s/"$//')
[ -n "$url" ] || { echo "no download link for $p" >&2; exit 1; }
mkdir -p "$out"
curl -sfL -o "$out/book.epub" "https://standardebooks.org$url"
echo "https://standardebooks.org/ebooks/$p" > "$out/SOURCE.url"
echo "$p" > "$out/SOURCE"
date -u +%Y-%m-%d > "$out/FETCHED"
