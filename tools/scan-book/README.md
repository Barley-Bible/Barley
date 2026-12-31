# Books read from scans

Some public-domain books have no transcription we can use: none at all, or only a modernised one. These scripts make one from the Internet Archive's scans of a printing: two copies' OCR collated word by word, a third reading, the page images for everything still in doubt, and ThML that `sheaf import thml-book` reads. Each book has a folder holding what was decided by reading the page images, and the ThML made from it.

The scans and their OCR are downloaded data (untrusted, `data/sources/ia-<id>/`, one folder each). These scripts stay here and are given paths. Run Python with `-I`. Pillow is needed for the page images, and [ocrs](https://github.com/robertknight/ocrs) (`cargo install ocrs-cli`) for the third reading.

## The steps

| Script | What it does |
|---|---|
| `abbyy_pages.py` | ABBYY XML (`*_abbyy.gz`) → each page's lines, with boxes, styles and font sizes |
| `ocr_book.py` | Layout: running heads, signatures and notes found and split off; lines classed (centred, verse, indented); blocks; paragraphs joined across pages |
| `vote.py` | Copy A's words against copy B's, page by page (folio maps for both); the places where they differ |
| `jp2jpg.py`, `ocrs_all.sh` | Copy A's page images (from its `_jp2.zip`) and a third reading of each page by ocrs |
| `resolve.py` | Each difference decided by rules (B's habitual slips, marks, hyphens), the third reading, the other edition's text (context only) and a dictionary; what nothing decides is flagged |
| `crops.py` | The flagged places cut from the page images, numbered, for reading |
| `apply.py` | The decisions (`decide.txt`: number, then `A`, `B`, `H` or `T:text`) applied |
| `finish.py` | Hyphens at line ends (joined or kept by the book's own usage and a dictionary), quotation marks turned as printed, styles kept |
| `marks.py`, `notes_draft.py`, `notes_crops.py`, `notes_apply.py` | Each page's footnotes: drafted from the OCR, cut from the images, mended (`notes_fix.txt`) |
| `final_text.py` | Slips found by reading the images mended (`text_fix.txt`: page, as read, as printed; each must match once) |
| `bodymarks.py` | The note marks in each page's text against its notes: every page must agree |
| `<book>/emit.py` | ThML: the book's structure, notes at their marks, page numbers, styles, the parts set by hand (`dn_hand.py`), slips across segments (`XFIX`) and the Scripture links |
| `refs_review.py` | The notes' Scripture references, from the Douay's names and the Vulgate's numbers to the KJV's (psalms through `sheaf map` on the WLC), beside the words the text quotes and the KJV verse, for reading (`refs.tsv`); `links.json` is what `emit.py` links |
| `findline.py`, `spot.py` | Checking: a line cut from the page image by its OCR text; a page's text as it will read, to compare with its image |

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
