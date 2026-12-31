"""crops.py RESOLVED.json AMODEL.json IMGDIR OUTPREFIX [--per N]: montage the A page lines of each flagged
difference, labelled with its number and the two readings, for checking against the printing."""
import sys,json,os
from PIL import Image,ImageDraw,ImageFont
R=json.load(open(sys.argv[1])); M=json.load(open(sys.argv[2])); img=sys.argv[3]; pre=sys.argv[4]
per=int(sys.argv[sys.argv.index('--per')+1]) if '--per' in sys.argv else 14
pages={p['leaf']:p for p in M['pages']}
leaf_of={p['folio']:p['leaf'] for p in M['pages']}
items=[]; no=0
for f,ds in R['diffs'].items():
    for d in ds:
        if d['take']!='flag': continue
        no+=1; d['no']=no
        boxes=[]
        for k in d.get('keys',[]):
            if k[0]=='b': ln=M['blocks'][k[1]]['lines'][k[2]]; boxes.append((ln['leaf'],ln['box']))
            else: boxes.append((k[1],pages[k[1]]['noteBoxes'][k[2]]))
        if not boxes:
            # an insertion: the line of the word before it
            ctx=d.get('ctx'); boxes=[]
        items.append((no,f,d,boxes))
json.dump(R,open(sys.argv[1],'w'))
font=ImageFont.load_default(size=20) if hasattr(ImageFont,'load_default') else None
cache={}
def page(leaf):
    if leaf not in cache: cache[leaf]=Image.open(os.path.join(img,f'{leaf}.jpg'))
    return cache[leaf]
crops=[]
for no,f,d,boxes in items:
    label=f"#{no} p.{f} [{d['why']}] A={' '.join(d['a'])!r} B={' '.join(d['b'])!r}"
    if d.get('ctx'): label+='   ctx: '+' '.join(d['ctx'])
    if not boxes: crops.append((label,None)); continue
    leaf=boxes[0][0]; im=page(leaf); sc=im.width/pages[leaf]['w']
    l=min(b[1][0] for b in boxes if b[0]==leaf); t=min(b[1][1] for b in boxes if b[0]==leaf); r=max(b[1][2] for b in boxes if b[0]==leaf); bt=max(b[1][3] for b in boxes if b[0]==leaf)
    cr=im.crop((int(l*sc)-10,int(t*sc)-8,int(r*sc)+10,int(bt*sc)+8)); crops.append((label,cr.resize((int(cr.width*0.6),int(cr.height*0.6)))))
for s in range(0,len(crops),per):
    part=crops[s:s+per]; W=max([c.width for _,c in part if c]+[1100])+20
    H=sum((c.height if c else 0)+34 for _,c in part)+10
    o=Image.new('RGB',(W,H),'white'); dr=ImageDraw.Draw(o); y=5
    for label,c in part:
        dr.text((8,y),label[:150],fill=(200,0,0),font=font); y+=28
        if c: o.paste(c,(10,y)); y+=c.height+6
    o.save(f'{pre}{s//per+1:02d}.jpg',quality=85)
print(len(crops),'flagged ->',(len(crops)+per-1)//per,'images')
