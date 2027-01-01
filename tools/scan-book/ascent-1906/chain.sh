#!/bin/sh
# the Ascent's chain from the layout to the drafted notes (decisions carried by their text: remap.py)
set -e
H=$(cd "$(dirname "$0")" && pwd)
cd "${1:?usage: chain.sh WORKDIR (with A.json, Afol.json, B.json, Bfol.json, ocrs/, decisions.json, text_fix.txt, notes_fix.txt)}"
. "$H/env.sh"
python3 -I "$T/ocr_book.py" A.json Afol.json Amodel.json Adump.txt
python3 -I "$T/vote.py" Amodel.json B.json Bfol.json vote.json >/dev/null
python3 -I "$T/resolve.py" vote.json Afol.json ocrs "$D/ia-ascentofmountcar0000davi/ascentofmountcar0000davi_djvu.txt" "$D/ia-ascentmountcarme0000stjo/ascentmountcarme0000stjo_djvu.txt" "$D/ia-ascentofmountcar00johnuoft/ascentofmountcar00johnuoft_djvu.txt" --notes-later --more-rules --hand iii,iv,v,vi,vii,viii,ix,x,377,378,379,380,381,382,383,384,385,386,387,388 -o resolved.json > res.log
python3 -I "$T/ascent-1906/remap.py"
rm -rf flagsN; mkdir flagsN
python3 -I "$T/crops.py" resolved.json Amodel.json "${IMG:?IMG: the folder of copy A's page images}" flagsN/f --per 12 >/dev/null
python3 -I "$T/apply.py" Amodel.json resolved.json decide.txt A2.json | tail -n +2
python3 -I "$T/finish.py" A2.json book.json review.txt --glue-marks
python3 -I "$T/final_text.py" book.json text_fix.txt book2.json
python3 -I "$T/notes_draft.py" book2.json notes.txt
python3 -I "$T/notes_apply.py" notes.txt notes_fix.txt notes.json
python3 -I "$T/bodymarks.py" book2.json notes.json found.json > bm.txt; tail -1 bm.txt
