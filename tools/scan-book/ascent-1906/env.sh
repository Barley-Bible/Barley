export HEADRE='ASCENT|MOUNT|CARMEL|MYSTICISM|CARMELITE|CONTENTS|INDEX|CHAP|BOOK|book|chap|Carm|of mount|Asc|OOK|^\s*[\[(|t]\s*[cC]\w|\]\s*$|^\W*\S{0,2}\d\S{0,2}\W*$'
export DROPRE='Digitized|^\W*G[o0]{1,2}[gq]\S*\W*$|by\s+(Google|v\^ooQle|L\S*ooQ)'
export FSTOL=0.5
T=$(cd "$H/.." && pwd)   # H: this folder (chain.sh sets it)
D=$(cd "$H/../../../data/sources" && pwd)
export NOTESTART='\s*[({]\S{1,3}[)}]\s*\S'
export PAGEW=1905
