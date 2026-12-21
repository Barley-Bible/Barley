#!/bin/sh
# Convert the public-domain books in the project library from their EPUBs.
#
#   tools/library-books.sh [--fetch] [LABEL...]
#
# Sources are downloaded into data/sources/epub/<dir>/book.epub (untrusted, one
# folder each, with SOURCE and FETCHED beside them); --fetch downloads any that
# are missing. Books go to data/out/books/<label in lower case>.sheaf. With LABELs, only
# those books are converted.
#
# Only books whose authors, translators and editors all died before 1956 are
# listed, so they are in the public domain in most countries, not only in the
# United States. The one exception, by the project's decision (2026-12-13), is
# Tozer's The Pursuit of God, public domain in the US; its licence notes say so. Project Gutenberg's header and licence are left out by the
# converter (class pg-boilerplate); what remains is the public-domain text.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
src="$root/data/sources/epub"
out="$root/data/out/books"
conv="$root/sheaf/target/release/sheaf-epub"
fetch=no
if [ "${1:-}" = "--fetch" ]; then fetch=yes; shift; fi
only=" $* "
[ -x "$conv" ] || (cd "$root/sheaf" && cargo build --release -p sheaf-import-epub)
mkdir -p "$out"

# book SOURCE LABEL [sheaf-epub options...]
# SOURCE is se:<author>/<book>[/<translator>] (Standard Ebooks) or pg:<number>
# (Project Gutenberg); its folder is se-<book> or pg-<number>.
book() {
    from=$1; label=$2; shift 2
    case $from in
        se:*) dir=se-$(echo "${from#se:}" | cut -d/ -f2) ;;
        pg:*) dir=pg-${from#pg:} ;;
        *) echo "unknown source $from" >&2; exit 1 ;;
    esac
    if [ "$only" != "  " ] && ! echo "$only" | grep -q " $label "; then return; fi
    if [ ! -s "$src/$dir/book.epub" ]; then
        [ $fetch = yes ] || { echo "missing $src/$dir/book.epub (use --fetch)" >&2; exit 1; }
        case $from in
            pg:*) "$root/tools/fetch-pg.sh" "${from#pg:}" "$src/$dir" ;;
            se:*) "$root/tools/fetch-se.sh" "${from#se:}" "$src/$dir" ;;
        esac
    fi
    lower=$(echo "$label" | tr 'A-Z' 'a-z')
    echo "== $label ($dir)"
    "$conv" "$src/$dir/book.epub" --public-domain --abbrev "$label" -o "$out/$lower.sheaf" "$@"
}

# Standard Ebooks
book se:john-bunyan/the-pilgrims-progress Pilgrim
book se:thomas-a-kempis/the-imitation-of-christ/william-benham Imitation
book se:g-k-chesterton/orthodoxy Orthodoxy
book se:g-k-chesterton/the-everlasting-man Everlasting
book se:george-macdonald/unspoken-sermons Unspoken
book se:d-l-moody/the-way-to-god-and-how-to-find-it WayToGod
book se:john-milton/paradise-lost Paradise
book se:dante-alighieri/the-divine-comedy/henry-wadsworth-longfellow Dante
book se:boethius/the-consolation-of-philosophy/h-r-james Boethius
book se:a-w-tozer/the-pursuit-of-god Tozer --license-notes "Public domain in the United States. A. W. Tozer died in 1963, so this book may still be under copyright in countries where copyright lasts 70 years or more after the author's death: check your local law before copying or sharing it."

# Project Gutenberg
book pg:3296 Confessions --author "Augustine of Hippo" --translator "E. B. Pusey"
book pg:45304 City1 --title "The City of God, Volume I" --author "Augustine of Hippo" --translator "Marcus Dods" \
    --start-at pgepubid00007 --end-at pgepubid00573
book pg:45305 City2 --title "The City of God, Volume II" --author "Augustine of Hippo" --translator "Marcus Dods" \
    --start-at pgepubid00010 --end-at pgepubid00587
book pg:45001 Institutes1 --title "Institutes of the Christian Religion, Volume I" --author "John Calvin" --translator "John Allen"
book pg:64392 Institutes2 --title "Institutes of the Christian Religion, Volume II" --author "John Calvin" --translator "John Allen"
book pg:1911 Liberty --title "Concerning Christian Liberty" --author "Martin Luther"
book pg:1722 Catechism --title "The Large Catechism" --author "Martin Luther" --translator "F. Bente" --translator "W. H. T. Dau"
book pg:13871 Presence --title "The Practice of the Presence of God" --author "Brother Lawrence" --start-at id00008
book pg:52958 Julian --title "Revelations of Divine Love" --author "Julian of Norwich" --start-at pgepubid00005
book pg:77576 Fathers --title "The Writings of the Apostolic Fathers" \
    --author "Clement of Rome" --author "Ignatius of Antioch" --author "Polycarp" --author "Hermas" --author "Papias" \
    --translator "Alexander Roberts" --translator "James Donaldson" --translator "Frederick Crombie"
book pg:2848 Antiquities --title "Antiquities of the Jews" --author "Flavius Josephus" --translator "William Whiston"
book pg:2850 Wars --title "The Wars of the Jews" --author "Flavius Josephus" --translator "William Whiston" --start-at pgepubid00003
book pg:22400 Foxe --title "Foxe's Book of Martyrs" --start-at pgepubid00005
book pg:654 Grace --author "John Bunyan" --start-at pgepubid00002
book pg:395 HolyWar --title "The Holy War" --author "John Bunyan" --end-at pgepubid00005
book pg:58135 Rest --title "The Saints' Everlasting Rest" --author "Richard Baxter" --start-at pgepubid00001
book pg:42557 Rutherford --title "Letters of Samuel Rutherford" --author "Samuel Rutherford"
book pg:34632 Edwards --author "Jonathan Edwards" --start-at pgepubid00006
book pg:46921 Pascal --author "Blaise Pascal" --translator "C. Kegan Paul"
book pg:38162 Ryle --title "Practical Religion" --author "J. C. Ryle" --start-at pgepubid00001
book pg:60669 WicketGate --title "Around the Wicket Gate" --author "C. H. Spurgeon"
book pg:57121 Humility --author "Andrew Murray"
book pg:26709 TeachUs --title "Lord, Teach Us to Pray" --author "Andrew Murray" --start-at pgepubid00004
book pg:65115 Bounds --author "E. M. Bounds" --start-at pgepubid00001
book pg:30241 HolySpirit --author "R. A. Torrey"
book pg:4540 InHisSteps --author "Charles M. Sheldon" --start-at pgepubid00002
