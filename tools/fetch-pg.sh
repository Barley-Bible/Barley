#!/bin/sh
# fetch-pg.sh NUMBER OUTDIR: download a Project Gutenberg book's EPUB 3 into its
# own folder, with SOURCE (its page) and FETCHED (the date) beside it.
set -eu
id="$1"; out="$2"
mkdir -p "$out"
curl -sfL -A "sheaf-epub-fetch" -o "$out/book.epub" "https://www.gutenberg.org/ebooks/$id.epub3.images"
echo "https://www.gutenberg.org/ebooks/$id" > "$out/SOURCE"
date -u +%Y-%m-%d > "$out/FETCHED"
sleep 2
