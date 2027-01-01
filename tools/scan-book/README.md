# Books read from scans

Some public-domain books have no transcription we can use: none at all, or only a modernised one. These scripts make one from the Internet Archive's scans of a printing: two copies' OCR collated word by word, a third reading, the page images for everything still in doubt, and ThML that `sheaf import thml-book` reads. Each book has a folder holding what was decided by reading the page images, and the ThML made from it.

The scans and their OCR are downloaded data (untrusted, `data/sources/ia-<id>/`, one folder each). These scripts stay here and are given paths. Run Python with `-I`. Pillow is needed for the page images, and [ocrs](https://github.com/robertknight/ocrs) (`cargo install ocrs-cli`) for the third reading.

## The steps

| Script | What it does |
|---|---|
| `abbyy_pages.py` | ABBYY XML (`*_abbyy.gz`, FineReader 6 or 10) → each page's lines, with boxes, styles and font sizes; `--glyph-sizes` estimates the sizes from the letters' heights when the OCR gave none |
| `ocr_book.py` | Layout: running heads, signatures and notes found and split off; lines classed (centred, verse, indented); blocks; paragraphs joined across pages. A book's own settings come from the environment (`HEADRE`, `DROPRE`, `FSTOL`, `NOTESTART`, `PAGEW`; see the script; unset, Dark Night's) |
| `vote.py` | Copy A's words against copy B's, page by page (folio maps for both); the places where they differ |
| `jp2jpg.py`, `ocrs_all.sh` | Copy A's page images (from its `_jp2.zip`) and a third reading of each page by ocrs |
| `resolve.py` | Each difference decided by rules (B's habitual slips, marks, hyphens), the third reading, other editions' or copies' text (context only) and a dictionary; what nothing decides is flagged. `--hand` names pages set by hand, `--notes-later` leaves the notes to their own step, `--more-rules` adds the Ascent's rules (without it, Dark Night's, so its `decide.txt` numbers the same places) |
| `crops.py` | The flagged places cut from the page images, numbered, for reading |
| `apply.py` | The decisions (`decide.txt`: number, then `A`, `B`, `H` or `T:text`) applied |
| `finish.py` | Hyphens at line ends (joined or kept by the book's own usage and a dictionary), quotation marks turned as printed, styles kept; `--glue-marks` joins note marks the OCR set apart as words |
| `marks.py`, `notes_draft.py`, `notes_crops.py`, `notes_apply.py` | Each page's footnotes: drafted from the OCR, cut from the images, mended (`notes_fix.txt`) |
| `slash_props.py`, `props_crops.py` | Closing quotes (and a note mark after them) copy A's OCR read as `/`: proposals from the other copies' OCR in `text_fix.txt`'s form, and their lines cut from the images for reading |
| `split_words.py`, `line_joins.py` | Words the OCR divided at a line's end and lost the hyphen of (`dark ness`), proposed as `text_fix.txt` rows: from the other copies' words, or (`line_joins.py`) from the layout's line ends, where joined they make a word the copies or an English word list have; rows whose two parts are words themselves (`in sensible`) are marked, to be read in context |
| `final_text.py` | Slips found by reading the images mended (`text_fix.txt`: page, as read, as printed; each must match once; an `=` before the text as read matches a whole segment, as a lone mark in italics). Run again with `quotes_fix.txt` for the quotation marks |
| `quotes_fix.py` | Closing quotes with no opening one that the other copies' OCR reads as opening quotes (`crying:’ O` for `crying: ‘O`), as rows for `final_text.py`; those it can't decide are listed for the images |
| `bodymarks.py` | The note marks in each page's text against its notes: every page must agree |
| `marks_hint.py` | On the pages `bodymarks.py` finds disagreeing, where the other copies' OCR has a note mark that copy A's text lacks: a guide to the page images |
| `<book>/emit.py` | ThML: the book's structure, notes at their marks, page numbers, styles, the parts set by hand (`dn_hand.py`), slips across segments (`XFIX`) and the Scripture links |
| `refs_review.py` | The notes' Scripture references, from the Douay's names and the Vulgate's numbers to the KJV's (psalms through `sheaf map` on the WLC), beside the words the text quotes and the KJV verse, for reading (`refs.tsv`); `links.json` is what `emit.py` links |
| `findline.py`, `spot.py` | Checking: a line cut from the page image by its OCR text (`IMG`: the images' folder); a page's text as it will read, to compare with its image |
| `quotes_check.py`, `oddwords.py` | Checking the ThML: closing quotation marks with no opening one (specks, or opening marks lost); words found in no dictionary and in no other copy's OCR |

Then `sheaf import thml-book` (with `--no-prose`, since the links are set) and `sheaf-conformance scan-words` against both copies' OCR. Read a few pages chosen at random against their images afterwards.

## The Dark Night of the Soul (London, 1908)

`dark-night-1908/`: St. John of the Cross, translated by David Lewis, corrected and introduced by Benedict Zimmermann. Copy A is `darknightofsoul00sain`, copy B `TheDarkNightOfTheSoul1908` (Google's scan; its OCR reads `'` as `/`); the 1916 edition (`darknightofsoul01john`) served as context only. Of 1,196 places where A and B differ, 295 were read from the images; the front matter, the contents, the index and all 242 notes were read from the images too. The licence notes say what is kept and mended.

```sh
cd sheaf
X=../tools/scan-book/dark-night-1908/darknight.xml
./target/release/sheaf import thml-book $X -o data/out/books/darknight.sheaf --id org.barleybible.john-of-the-cross-dark-night \
  --title "The Dark Night of the Soul" --abbrev DarkNight --author "St. John of the Cross" \
  --published "London: Thomas Baker, 1908 (translated by David Lewis, with corrections and an introductory essay by Benedict Zimmermann)" \
  --description "St. John of the Cross's treatise on the soul's passive purgation, explaining the first two stanzas of his poem \"In a dark night\" and, briefly, the third: the night of sense and the night of the spirit. David Lewis's translation as corrected by Benedict Zimmermann, with his introduction." \
  --source https://archive.org/details/darknightofsoul00sain --revision $(sha256sum $X | cut -c1-12) --license LicenseRef-public-domain \
  --license-notes "$(cat ../tools/scan-book/dark-night-1908/license-notes.txt)" --permitted-uses display,redistribute,modify,commercial,ai-ingest --no-prose
./target/release/sheaf-conformance scan-words data/out/books/darknight.sheaf 30 data/sources/ia-darknightofsoul00sain/*_djvu.txt data/sources/ia-TheDarkNightOfTheSoul1908/*_djvu.txt
```

47 parts, 47,244 words, 242 footnotes, 160 Scripture references linked, 206 printed pages; `scan-words` PASS (1 word, the title page's MCMVIII); 0.09 MB packed, 0.50 MB installed.

## The Ascent of Mount Carmel (London, 1906)

`ascent-1906/`: St. John of the Cross, translated by David Lewis, corrected and with a prefatory essay by Benedict Zimmermann. Copy A is `TheAscentOfMountCarmel` (the 1906 first impression, Google's scan, with a reader's pencil marks, which are ignored); copy B is `ascentofmountcar0000john`, the 1922 fourth impression from the same plates; the OCR of `ascentofmountcar0000davi`, `ascentmountcarme0000stjo` and `ascentofmountcar00johnuoft` served as context only. Of 3,758 places where A and B differ, 349 were read from the images (`decisions.json`, carried to the current flag numbers by `remap.py`); the front matter, the contents, the Scripture index, the index of matters (`asc_hand.py` from `contents.txt`, `sindex.txt`, `mindex.txt`) and all 479 notes were read from the images too. `chain.sh WORKDIR` runs the steps from the layout to the notes (`env.sh`: the book's settings); `quotes.tsv` holds the slips mended in the ThML (each must match once), `printed.txt` what is kept as printed and what mended. The licence notes say what is kept and mended.

```sh
cd sheaf
X=../tools/scan-book/ascent-1906/ascent.xml
./target/release/sheaf import thml-book $X -o data/out/books/ascent.sheaf --id org.barleybible.john-of-the-cross-ascent \
  --title "The Ascent of Mount Carmel" --abbrev Ascent --author "St. John of the Cross" \
  --published "London: Thomas Baker, 1906 (translated by David Lewis, with corrections and a prefatory essay by Benedict Zimmermann)" \
  --description "St. John of the Cross's treatise on the active night of the soul, explaining the first stanza of his poem \"In a dark night\": how the soul is emptied of its desires, and its understanding, memory and will purified by faith, hope and love, on the way to union with God. David Lewis's translation as corrected by Benedict Zimmermann, with his essay on the development of mysticism in the Carmelite Order, and the book's Scripture index and index of matters." \
  --source https://archive.org/details/TheAscentOfMountCarmel --revision $(sha256sum $X | cut -c1-12) --license LicenseRef-public-domain \
  --license-notes "$(cat ../tools/scan-book/ascent-1906/license-notes.txt)" --permitted-uses display,redistribute,modify,commercial,ai-ingest --no-prose
./target/release/sheaf-conformance scan-words data/out/books/ascent.sheaf 30 data/sources/ia-TheAscentOfMountCarmel/*_djvu.txt data/sources/ia-ascentofmountcar0000john/*_djvu.txt
```

101 parts, 114,889 words, 479 footnotes, 367 Scripture references linked, 416 printed pages, 61 tables (the contents and the Scripture index); `scan-words` PASS (8 words: æ in Latin and in Michæas, datæ, and two words the OCR split); 0.20 MB packed, 1.07 MB installed. `refs_review.py` gained the Ascent's abbreviations (Genes., Josue, 1–4 Kings, Paral., Mich., Coloss. and others) and reads "Ibid." as "Ib.".

## The Living Flame of Love (London, 1912, reprinted 1919)

`living-flame-1912/`: St. John of the Cross, with his Letters, Poems and Minor Writings, translated by David Lewis, with Cardinal Wiseman's essay and Benedict Zimmerman's additions and introduction. Copy A is `livingflameoflov0000stjo` and copy B `livingflameoflov0000davi`, two scans of the 1919 reprint. Of 745 places where A and B differ, 101 were read from the images (`decisions.json`, `decide.txt`); the front matter, the contents, the indexes (`lf_hand.py`), all 230 notes and the poems (`poems.txt`, checked with `po_check.py`) were read from the images too. `chain.sh WORKDIR` runs every step from the OCR to the ThML (`livingflame.xml`). The OCR lost the hyphens of words divided at lines' ends, mended by `split_words.py` and `line_joins.py` (each doubtful row read in context); opening quotation marks it turned are in `quotes_fix.txt` (`quotes_fix.py`, the rest read from the images). The poems' indented lines are Sheaf's `indent` (SPEC §12). The licence notes say what is kept and mended.

```sh
cd sheaf
X=../tools/scan-book/living-flame-1912/livingflame.xml
./target/release/sheaf import thml-book $X -o data/out/books/livingflame.sheaf --id org.barleybible.john-of-the-cross-living-flame \
  --title "The Living Flame of Love" --abbrev LivingFlame --author "St. John of the Cross" \
  --published "London: Thomas Baker, 1912, reprinted 1919 (translated by David Lewis, with an essay by Cardinal Wiseman and additions and an introduction by Benedict Zimmerman)" \
  --description "St. John of the Cross's explanation of his poem \"O living flame of love\", on the soul transformed in the love of God, with his Instructions and Precautions, his Letters, his Spiritual Maxims and his Poems. David Lewis's translation, with Cardinal Wiseman's essay on St. John of the Cross, Benedict Zimmerman's introduction, and the book's Scripture index and index of matters." \
  --source https://archive.org/details/livingflameoflov0000stjo --revision $(sha256sum $X | cut -c1-12) --license LicenseRef-public-domain \
  --license-notes "$(cat ../tools/scan-book/living-flame-1912/license-notes.txt)" --permitted-uses display,redistribute,modify,commercial,ai-ingest --no-prose
./target/release/sheaf-conformance scan-words data/out/books/livingflame.sheaf 30 data/sources/ia-livingflameoflov0000stjo/*_djvu.txt data/sources/ia-livingflameoflov0000davi/*_djvu.txt
```

93 parts, 76,765 words, 230 footnotes, 158 Scripture references linked, 363 printed pages, 42 tables (the contents and the indexes), 438 lines set in; `scan-words` PASS (9 words: the censor's name Ahaus, Aprilis, the Scripture index's Exodus and Roman numerals its OCR misread, and four words the other scans divide); 0.15 MB packed, 0.87 MB installed. `refs_review.py` gained the Living Flame's abbreviations (Isa., Psalm, Hab., Ruth, 1 St. Pet., St. James, St. Jam.), leaves the Vulgate's Esther x. 4 to xvi. unlinked, and takes a chapter after a semicolon only for a book its note names.
