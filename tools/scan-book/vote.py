"""vote.py AMODEL.json BPAGES.json BFOLIOS.json OUT.json: align copy A's words (ocr_book.py) with copy B's
(abbyy_pages.py) page by page; write each A word's B reading where they differ. HEADRE and DROPRE as for ocr_book.py."""
import sys,os,json,re,difflib,statistics
M=json.load(open(sys.argv[1])); PB=json.load(open(sys.argv[2])); BF={int(k):v for k,v in json.load(open(sys.argv[3])).items()}
HEADRE=re.compile(os.environ.get('HEADRE',r'DARK|SOUL|INTRODUC|CONTENTS|INDEX|CHAP|NIGHT'))
DROPRE=re.compile(os.environ.get('DROPRE',r'Digitized|by\s+(Google|v\^ooQle|L\S*ooQ)'))
def ltext(l): return ''.join(r[0] for r in l['runs'])
def wtext(w): return ''.join(s[0] for s in w)
# A's words per folio: body lines in block order, then notes
A={}
for bi,b in enumerate(M['blocks']):
    for li,l in enumerate(b['lines']):
        for wi,w in enumerate(l['w']): A.setdefault(l['folio'],[]).append((('b',bi,li,wi),wtext(w)))
for p in M['pages']:
    for li,l in enumerate(p['noteLines']):
        for wi,w in enumerate(l): A.setdefault(p['folio'],[]).append((('n',p['leaf'],li,wi),wtext(w)))
# B's words per folio
B={}
for leaf,p in enumerate(PB):
    if leaf not in BF: continue
    H=p['h']; L=sorted([l for par in p['pars'] for l in par['lines']],key=lambda l:l['t'])
    L=[l for l in L if not (l['t']>0.8*H and len(ltext(l).strip())<40 and DROPRE.search(ltext(l)))]
    while L and L[0]['t']<0.13*H and (HEADRE.search(ltext(L[0])) or re.fullmatch(r'\W*[\dIVXLCivxlcSO]+\W*|\W*\[?(book|BOOK)\s+\S+',ltext(L[0]).strip())): L=L[1:]
    if L and len(ltext(L[-1]).strip())<=3 and L[-1]['t']>0.8*H: L=L[:-1]
    B[BF[leaf]]=[t for l in L for t in ltext(l).split()]
def canon(ws):
    """fold typography the two scans' OCR treat differently: curly quotes, spaces before ;:!?,. and inside
    quotation marks (a lone ” or ’ closes, “ or ‘ opens; a lone straight one alternates)"""
    out=[]; opening=False; open_={"'":False,'"':False}
    for ks,t in ws:
        lone=t in ('‘','’','“','”',"'",'"',"''")
        closing=None
        if lone:
            if t in ('’','”'): closing=True
            elif t in ('‘','“'): closing=False
        t=t.replace('‘',"'").replace('’',"'").replace('“','"').replace('”','"').replace("''",'"')
        if lone:
            if closing is None: closing=open_[t]
            open_[t]=not closing
            if closing and out: out[-1]=(out[-1][0]+ks,out[-1][1]+t); opening=False; continue
            out.append((list(ks),t)); opening=True; continue
        else:
            for q in ("'",'"'):
                if t.startswith(q): open_[q]=True
                if t.rstrip('.,;:!?*').endswith(q) and len(t)>1: open_[q]=False
        if out and re.fullmatch(r'[;:!?,.]+',t): out[-1]=(out[-1][0]+ks,out[-1][1]+t); opening=False; continue
        if out and opening: out[-1]=(out[-1][0]+ks,out[-1][1]+t); opening=False; continue
        out.append((list(ks),t)); opening=False
    return out
pend=[False]
def unq(t):
    """a word without its quotation marks (inner apostrophes stay): quotes are checked by their balance instead"""
    return re.sub(r"^['\"]+|(?<=[^\w])['\"]+|['\"]+$|['\"]+(?=[^\w'])",'',t)
norm=lambda t: re.sub(r'[^a-z0-9]','',t.lower()) or t
res={}; stats={'pages':0,'same':0,'diff':0,'aonly':0,'bonly':0}
for f,aw in A.items():
    bw=B.get(f)
    if bw is None: print('no B page',f); continue
    stats['pages']+=1
    aw=canon([([k],t) for k,t in aw]); bw=[t for _,t in canon([([i],t) for i,t in enumerate(bw)])]
    an=[norm(t) for _,t in aw]; bn=[norm(t) for t in bw]
    sm=difflib.SequenceMatcher(None,an,bn,autojunk=False)
    out=[]
    for op,i1,i2,j1,j2 in sm.get_opcodes():
        if op=='equal':
            for k in range(i2-i1):
                a=aw[i1+k][1]; b=bw[j1+k]
                if a==b or unq(a)==unq(b): stats['same']+=1
                else: out.append({'f':f,'keys':aw[i1+k][0],'ctx':[t for _,t in aw[max(0,i1+k-3):i1+k]]+['|']+[t for _,t in aw[i1+k+1:i1+k+4]],'a':[a],'b':[b],'kind':'punct'}); stats['diff']+=1
        else:
            out.append({'f':f,'keys':[x for kk,_ in aw[i1:i2] for x in kk],'ctx':[t for _,t in aw[max(0,i1-3):i1]]+['|']+[t for _,t in aw[i2:i2+3]],'a':[t for _,t in aw[i1:i2]],'b':bw[j1:j2],'kind':op}); stats['diff']+=1
            if op=='delete': stats['aonly']+=i2-i1
            if op=='insert': stats['bonly']+=j2-j1
    res[f]=out
json.dump({'diffs':res},open(sys.argv[4],'w'))
print(stats, sum(len(v) for v in res.values()),'diff groups')
