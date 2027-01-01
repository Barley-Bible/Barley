"""props_crops.py PROPS.tsv AMODEL.json IMGDIR OUTPREFIX [--per N]: montage copy A's line for each proposed mending
(PROPS: page, as read, proposed, and anything after it; as slash_props.py writes), labelled with its number, for
reading against the printing. The line is the first on that page holding the reading's first word."""
import sys, json, os
from PIL import Image, ImageDraw, ImageFont

rows = [l.rstrip('\n').split('\t') for l in open(sys.argv[1], encoding='utf-8') if l.strip()]
M = json.load(open(sys.argv[2]))
img, pre = sys.argv[3], sys.argv[4]
per = int(sys.argv[sys.argv.index('--per') + 1]) if '--per' in sys.argv else 14
pages = {p['leaf']: p for p in M['pages']}
lines = [l for b in M['blocks'] for l in b['lines']]
font = ImageFont.load_default(size=20)
cache = {}


def page(leaf):
    if leaf not in cache:
        cache[leaf] = Image.open(os.path.join(img, f'{leaf}.jpg'))
    return cache[leaf]


crops = []
for no, r in enumerate(rows, 1):
    folio, read, prop = r[0], r[1], r[2]
    rest = ' '.join(r[3:])
    first = read.split()[0] if read.split() else read
    hits = [l for l in lines if l['folio'] == folio and first in l['t'].split()]
    if not hits:
        hits = [l for l in lines if l['folio'] == folio and first in l['t']]
    label = f'#{no} p.{folio} {read!r} -> {prop!r}  {rest}' + (f'  ({len(hits)} lines)' if len(hits) > 1 else '')
    if not hits:
        crops.append((label + '  NOT FOUND', None))
        continue
    l = hits[0]
    im = page(l['leaf'])
    sc = im.width / pages[l['leaf']]['w']
    L, T, R, B = l['box']
    cr = im.crop((int(L * sc) - 10, int(T * sc) - 8, int(R * sc) + 10, int(B * sc) + 8))
    crops.append((label, cr.resize((int(cr.width * 0.6), int(cr.height * 0.6)))))
for s in range(0, len(crops), per):
    part = crops[s:s + per]
    W = max([c.width for _, c in part if c] + [1100]) + 20
    H = sum((c.height if c else 0) + 34 for _, c in part) + 10
    o = Image.new('RGB', (W, H), 'white')
    dr = ImageDraw.Draw(o)
    y = 5
    for label, c in part:
        dr.text((8, y), label[:150], fill=(200, 0, 0), font=font)
        y += 28
        if c:
            o.paste(c, (10, y))
            y += c.height + 6
    o.save(f'{pre}{s // per + 1:02d}.jpg', quality=85)
print(len(crops), 'proposals ->', (len(crops) + per - 1) // per, 'images')
