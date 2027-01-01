"""carry the image-read decisions (decisions.json: by page, readings and context) to the current flag numbers"""
import json,os
new=json.load(open('resolved.json'))
if not os.path.exists('decisions.json'):
    old=json.load(open('resolved1.json')); dec={}
    for ln in open('decide1.txt',encoding='utf-8'):
        ln=ln.rstrip('\n'); no,_,v=ln.partition(' '); dec[int(no)]=v
    D=[]
    for f,ds in old['diffs'].items():
        for d in ds:
            if d['take']=='flag': D.append([f,d['a'],d['b'],d.get('ctx') or [],dec[d['no']]])
    json.dump(D,open('decisions.json','w'),ensure_ascii=False,indent=0)
D=json.load(open('decisions.json'))
om={}
for f,a,b,c,v in D: om.setdefault((f,tuple(a),tuple(b),tuple(c)),[]).append(v)
out=[]; miss=[]; n=0
for f,ds in new['diffs'].items():
    for d in ds:
        if d['take']!='flag': continue
        n+=1; k=(f,tuple(d['a']),tuple(d['b']),tuple(d.get('ctx') or []))
        if om.get(k): out.append(f'{n} {om[k].pop(0)}')
        else: miss.append((n,f,d['a'],d['b'],d.get('ctx')))
open('decide.txt','w').write('\n'.join(out)+'\n')
print('flags',n,'decided',len(out),'new',len(miss))
for m in miss: print('  NEW',m)
if miss: raise SystemExit('new flags: read them (crops) and add to decisions.json')
