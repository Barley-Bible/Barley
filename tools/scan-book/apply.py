"""apply.py AMODEL.json RESOLVED.json DECIDE.txt OUT.json: put the chosen readings into copy A's words.
DECIDE: '<no> A|B|H|T:<text>' for each flagged difference (numbered by crops.py)."""
import sys,json
M=json.load(open(sys.argv[1])); R=json.load(open(sys.argv[2]))
dec={}
for ln in open(sys.argv[3],encoding='utf-8'):
    ln=ln.rstrip('\n')
    if not ln.strip(): continue
    no,_,v=ln.partition(' '); dec[int(no)]=v
pages={p['leaf']:p for p in M['pages']}
def word(k):
    if k[0]=='b': return M['blocks'][k[1]]['lines'][k[2]]['w'],k[3]
    return pages[k[1]]['noteLines'][k[2]],k[3]
def put(keys,text):
    ws,i=word(keys[0]); old=ws[i]
    fl=old[0][1] if old and all(s[1]==old[0][1] for s in old) else ''
    ws[i]=[[text,fl]] if text else []
    for k in keys[1:]:
        w2,j=word(k); w2[j]=[]
FORCE={('64','CHAPTER XIV.'):'A'}
n={'A':0,'B':0,'T':0,'H':0,'hand':0}; inserts=[]; hand=[]
for f,ds in R['diffs'].items():
    for d in ds:
        t=d['take']
        t=FORCE.get((f,' '.join(d['a'])),t)
        if t=='flag':
            v=dec.get(d['no'])
            if v is None: sys.exit(f"no decision for #{d['no']}")
            t='T' if v.startswith('T:') else v
            text=v[2:] if t=='T' else None
        if t=='A': n['A']+=1; continue
        if t in('H','hand'): n[t]+=1; hand.append((f,d.get('no'),d['a'],d['b'])); continue
        if t=='B': text=' '.join(d['b']).replace('/',"'")
        if not d['keys']:
            inserts.append((f,d.get('no'),d['b'],d.get('ctx'))); continue
        put(d['keys'],text); n['B' if d['take']=='B' else 'T']+=1
json.dump(M,open(sys.argv[4],'w'))
print(n); print('inserts not placed:'); [print('  ',x) for x in inserts]
