#!/bin/sh
# the Living Flame's chain from the layout to its ThML (decisions carried by their text: remap.py)
set -e
H=$(cd "$(dirname "$0")" && pwd)
cd "${1:?usage: chain.sh WORKDIR (with A.json, Afol.json, B.json, Bfol.json, ocrs/, and copies of this folder's decisions.json, decide.txt, text_fix.txt, quotes_fix.txt, notes_fix.txt, links.json)}"
. "$H/env.sh"
python3 -I "$T/ocr_book.py" A.json Afol.json Amodel.json Adump.txt
python3 -I "$T/vote.py" Amodel.json B.json Bfol.json vote.json >/dev/null
python3 -I "$T/resolve.py" vote.json Afol.json ocrs "$D/ia-livingflameoflov0000stjo/livingflameoflov0000stjo_djvu.txt" "$D/ia-livingflameoflov0000davi/livingflameoflov0000davi_djvu.txt" --notes-later --more-rules --hand iii,iv,v,vi,vii,viii,311,312,313,314,315,316,317 -o resolved.json > res.log
python3 -I "$H/remap.py"
rm -rf flagsN; mkdir flagsN
python3 -I "$T/crops.py" resolved.json Amodel.json "${IMG:?IMG: the folder of copy A's page images}" flagsN/f --per 12 >/dev/null
[ "${STOP:-}" = crops ] && exit 0
python3 -I "$T/apply.py" Amodel.json resolved.json decide.txt A2.json | tail -n +2
python3 -I "$T/finish.py" A2.json book.json review.txt --glue-marks
python3 -I "$T/final_text.py" book.json text_fix.txt book2.json
# quotation marks, as the other copies read them where the scan lost or turned them (quotes_fix.py, then read)
python3 -I "$T/final_text.py" book2.json quotes_fix.txt book2.json
python3 -I "$T/notes_draft.py" book2.json notes.txt
python3 -I "$T/notes_apply.py" notes.txt notes_fix.txt notes.json
python3 -I "$T/bodymarks.py" book2.json notes.json found.json > bm.txt; tail -1 bm.txt
python3 -I "$H/emit.py" book2.json notes.json found.json lf.xml links.json
