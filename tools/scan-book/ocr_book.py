"""ocr_book.py PAGES.json FOLIOS.json OUT.json DUMP.txt: a scanned book's layout from ABBYY lines
(abbyy_pages.py): per leaf, running head, signature, footnotes and body blocks (par, heading,
centred, verse, big), paragraphs joined across pages. FOLIOS.json: {leaf: printed page} (leaves
not in it are skipped)."""
import sys,json,re,statistics
P=json.load(open(sys.argv[1])); FOL={int(k):v for k,v in json.load(open(sys.argv[2])).items()}
def ltext(l): return ''.join(r[0] for r in l['runs'])
def lfs(l):
    c={}
    for r in l['runs']: c[r[4]]=c.get(r[4],0)+len(r[0].strip())
    return max(c,key=c.get)
def words(l):
    """the line's words: each a list of [text, flags] segments"""
    out=[]; cur=[]
    for r in l['runs']:
        fl=('i' if r[1] else '')+('s' if r[2] else '')+('b' if r[3] else '')
        for part in re.split(r'(\s+)',r[0]):
            if not part: continue
            if part.isspace():
                if cur: out.append(cur); cur=[]
                continue
            if cur and cur[-1][1]==fl: cur[-1][0]+=part
            else: cur.append([part,fl])
    if cur: out.append(cur)
    return out
NOTEMARK=r'(?:\*\*|\*|[†‡§¶]|\|\||II|■j-|[tfJXj+I|])'
HEADRE=re.compile(r'DARK|SOUL|INTRODUC|CONTENTS|INDEX|CHAP|NIGHT')
margins={}; bodyfs={}
for leaf,p in enumerate(P):
    L=[l for par in p['pars'] for l in par['lines']]
    long=[l for l in L if len(ltext(l))>40]
    if len(long)>=4: bodyfs[leaf]=statistics.mode(lfs(l) for l in long); long=[l for l in long if lfs(l)==bodyfs[leaf]]
    if len(long)>=4: margins[leaf]=(statistics.median(l['l'] for l in long),statistics.median(l['r'] for l in long))
def margin(leaf):
    if leaf in margins: return margins[leaf]
    for d in range(2,40,2):
        for k in (leaf-d,leaf+d):
            if k in margins and P[k]['w']==P[leaf]['w']: return margins[k]
    for d in range(1,40):
        for k in (leaf-d,leaf+d):
            if k in margins: return margins[k]
    raise SystemExit(f'no margins near leaf {leaf}')
out=[]
for leaf,p in enumerate(P):
    if leaf not in FOL: continue
    H=p['h']; L=sorted([l for par in p['pars'] for l in par['lines']],key=lambda l:l['t'])
    Lm,Rm=margin(leaf); W=Rm-Lm
    B=bodyfs.get(leaf,10.0)
    page={'w':p['w'],'leaf':leaf,'folio':FOL[leaf],'head':None,'sig':None,'notes':[],'lines':[]}
    if L and L[0]['t']<0.125*H and HEADRE.search(ltext(L[0])):
        page['head']=ltext(L[0]); L=L[1:]
    if L and len(ltext(L[-1]).strip())<=3 and L[-1]['t']>0.8*H:
        page['sig']=ltext(L[-1]).strip(); L=L[:-1]
    # footnotes: a run of small lines at the bottom whose first line opens with a mark
    k=len(L)
    BH=statistics.median([l['b']-l['t'] for l in L if len(ltext(l))>40] or [55])
    small=lambda l: lfs(l)<=B-1 or l['b']-l['t']<0.85*BH
    while k>0 and small(L[k-1]): k-=1
    nl=L[k:]
    while nl and not (re.match(r'\s*\[?'+NOTEMARK+r'\s+[A-Z§\d\[(]',ltext(nl[0])) or re.match(r'\s*\[?\*\s*\S',ltext(nl[0]))): k+=1; nl=nl[1:]
    if nl and nl[0]['t']>0.55*H:
        page['noteLines']=[words(l) for l in nl]; page['noteBoxes']=[[l['l'],l['t'],l['r'],l['b']] for l in nl]; L=L[:k]
    else: page['noteLines']=[]; page['noteBoxes']=[]
    for l in L:
        rl=l['l']-Lm; rr=Rm-l['r']; fs=lfs(l); t=ltext(l).strip()
        if fs>=B+2: kind='big'
        elif fs<=B-1.5 and rl>100 and not re.fullmatch(r'[IVXLC]+[.,]?|[A-Z .]+',t): kind='verse'
        elif rl>40 and rr>40 and abs(rl-rr)<max(60,0.12*W): kind='centred'
        elif fs<=B-1.5 and rl>100: kind='verse'
        elif 30<=rl<=140: kind='indent'
        elif rl<30: kind='full'
        else: kind='odd'
        page['lines'].append({'B':B,'kind':kind,'rl':round(rl),'rr':round(rr),'fs':fs,'w':words(l),'t':t,'box':[l['l'],l['t'],l['r'],l['b']]})
    out.append(page)
# blocks: each line keeps its page (leaf, folio); pages keep head, signature and note lines
blocks=[]; cur=None
def new(kind,line):
    global cur
    cur={'kind':kind,'lines':[line]}; blocks.append(cur)
for page in out:
    first=True
    for ln in page['lines']:
        ln['leaf']=page['leaf']; ln['folio']=page['folio']
        k=ln['kind']; t=ln['t']
        prev=cur['lines'][-1] if cur else None
        heading=re.match(r'(CHAPTER|BOOK|STANZA)\b',t)
        if k=='big': new('big',ln)
        elif k=='centred':
            if cur and cur['kind']=='par' and prev['rr']<25 and not heading and not first: cur['lines'].append(ln)
            elif cur and cur['kind'] in('centred','big') and not first and not heading and ln['fs']==prev['fs'] and t.isupper()==prev['t'].isupper(): cur['lines'].append(ln)
            else: new('centred',ln)
        elif k=='verse':
            if cur and cur['kind']=='verse' and not first: cur['lines'].append(ln)
            else: new('verse',ln)
        elif k=='indent' and ln['fs']>=ln['B']-1: new('par',ln)
        elif k in('full','indent') and cur and cur['kind']=='par' and prev['rr']<25 and ln['fs']==prev['fs']: cur['lines'].append(ln)
        elif k in('full','indent'): new('par',ln)
        else: new('odd',ln)
        first=False
json.dump({'pages':out,'blocks':blocks},open(sys.argv[3],'w'))
with open(sys.argv[4],'w') as f:
    seen=set()
    for b in blocks:
        parts=[]
        for l in b['lines']:
            if l['leaf'] not in seen:
                seen.add(l['leaf']); pg=out[[p['leaf'] for p in out].index(l['leaf'])]
                parts.append(f"<pb {l['folio']}>")
                f.write(f"=== p.{l['folio']} (leaf {l['leaf']}) head={pg['head']!r} sig={pg['sig']!r}\n")
                for nl in pg['noteLines']: f.write('   [N] '+' '.join(''.join(s[0] for s in w) for w in nl)+'\n')
            parts.append(l['t'])
        sep=' / ' if b['kind'] in('verse','centred','big','odd') else ' '
        f.write(f"[{b['kind']}] "+sep.join(parts)+"\n")
