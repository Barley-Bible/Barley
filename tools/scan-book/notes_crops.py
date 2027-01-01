"""notes_crops.py A2.json NOTES.txt IMGDIR OUTPREFIX: each page's notes area beside the draft text"""
import sys,json,os
from PIL import Image,ImageDraw,ImageFont
M=json.load(open(sys.argv[1])); img=sys.argv[3]; pre=sys.argv[4]
draft={}; cur=None
for ln in open(sys.argv[2],encoding='utf-8'):
    ln=ln.rstrip('\n')
    if ln.startswith('p.') and ' ' not in ln: cur=ln[2:]; draft[cur]=[]
    elif ln: draft[cur].append(ln)
font=ImageFont.truetype('/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf',20)
items=[]
for p in M['pages']:
    if not p['noteBoxes']: continue
    im=Image.open(os.path.join(img,f"{p['leaf']}.jpg")); sc=im.width/p['w']
    bx=p['noteBoxes']; l=min(b[0] for b in bx); t=min(b[1] for b in bx); r=max(b[2] for b in bx); bt=max(b[3] for b in bx)
    cr=im.crop((max(0,int(l*sc)-30),int(t*sc)-10,int(r*sc)+20,int(bt*sc)+10))
    k=min(0.6,1130/cr.width); cr=cr.resize((int(cr.width*k),int(cr.height*k)))
    items.append((p['folio'],cr,draft.get(p['folio'],[])))
per=12
for s in range(0,len(items),per):
    part=items[s:s+per]; W=1150
    H=sum(c.height+26*(len(d)+1)+12 for _,c,d in part)+10
    o=Image.new('RGB',(W,H),'white'); dr=ImageDraw.Draw(o); y=5
    for f,c,d in part:
        dr.text((5,y),f'p.{f}',fill=(0,0,200),font=font); y+=24
        o.paste(c,(10,y)); y+=c.height+4
        for ln in d: dr.text((20,y),ln[:110],fill=(200,0,0),font=font); y+=26
        y+=8
    o.save(f'{pre}{s//per+1:02d}.jpg',quality=85)
print(len(items),'pages')
