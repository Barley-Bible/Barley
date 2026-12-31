"""jp2jpg.py SRCDIR OUTDIR: each leaf's JPEG 2000 page (…_NNNN.jp2) as OUTDIR/<leaf>.jpg"""
import sys,os,re
from PIL import Image
src,out=sys.argv[1:3]
for f in sorted(os.listdir(src)):
    m=re.search(r'_(\d{4})\.jp2$',f)
    if not m: continue
    o=os.path.join(out,f'{int(m.group(1))}.jpg')
    if not os.path.exists(o): Image.open(os.path.join(src,f)).convert('RGB').save(o,quality=90)
