"""findline.py MODEL OUT.jpg TEXT...: crop the lines of copy A whose OCR text holds each TEXT"""
import sys,json,os
from PIL import Image
M=json.load(open(sys.argv[1])); crops=[]
for want in sys.argv[3:]:
    fo=None
    if '|' in want: fo,want=want.split('|',1)
    for b in M['blocks']:
        for l in b['lines']:
            if fo and l['folio']!=fo: continue
            t=l['t']
            if want in t:
                im=Image.open(f"{os.environ.get('IMG', 'img/dnA')}/{l['leaf']}.jpg"); L,T,R,Bm=l['box']
                crops.append(im.crop((max(0,L-20),T-60,R+20,Bm+110)))
                print(want,'@',l['folio'],repr(t))
w=max(c.width for c in crops); h=sum(c.height for c in crops)
o=Image.new('RGB',(w,h),'white'); y=0
for c in crops: o.paste(c,(0,y)); y+=c.height
o.save(sys.argv[2],quality=85)
