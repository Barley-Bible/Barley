"""ocr_book.py PAGES.json FOLIOS.json OUT.json DUMP.txt: a scanned book's layout from ABBYY lines
(abbyy_pages.py): per leaf, running head, signature, footnotes and body blocks (par, heading,
centred, verse, big), paragraphs joined across pages. FOLIOS.json: {leaf: printed page} (leaves
not in it are skipped). The book's running heads: HEADRE (a regular expression; Dark Night's by
default); lines to drop at the foot of a page, such as a scanner's watermark: DROPRE; how far two
lines' sizes may differ and still be the same type (sizes estimated from glyphs are noisy): FSTOL; how else
a footnote may begin, such as numbered marks `(1)`: NOTESTART; the page width the layout's pixel
thresholds are scaled from (unset: not scaled): PAGEW."""
import sys,os,json,re,statistics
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
NOTEMARK=r'(?:\*\*|\*|[†‡§¶•■#♦]|\|\||II|■j-|[tfJXj+I|])'
SIG=r'(?:[A-Z]\d?\s+)?'  # a signature letter may share the notes' first line
HEADRE=re.compile(os.environ.get('HEADRE',r'DARK|SOUL|INTRODUC|CONTENTS|INDEX|CHAP|NIGHT'))
FSTOL=float(os.environ.get('FSTOL','0'))
NOTESTART=re.compile(os.environ['NOTESTART']) if os.environ.get('NOTESTART') else None
PAGEW=float(os.environ.get('PAGEW','0'))
DROPRE=re.compile(os.environ.get('DROPRE',r'Digitized|by\s+(Google|v\^ooQle|L\S*ooQ)'))
def headband(L,H):
    """the lines at the top of the page that sit beside the first (a running head set in pieces)"""
    if not L or L[0]['t']>=0.125*H: return 0
    t0=L[0]['t']; h0=L[0]['b']-L[0]['t']; k=1
    while k<len(L) and L[k]['t']<t0+0.6*h0: k+=1
    return k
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
    S=p['w']/PAGEW if PAGEW else 1  # the pixel thresholds were set on pages PAGEW wide (Dark Night's: not scaled)
    B=bodyfs.get(leaf,10.0)
    page={'w':p['w'],'leaf':leaf,'folio':FOL[leaf],'head':None,'sig':None,'notes':[],'lines':[]}
    L=[l for l in L if not (l['t']>0.8*H and len(ltext(l).strip())<40 and DROPRE.search(ltext(l)))]
    k=headband(L,H); ht=' '.join(ltext(l) for l in sorted(L[:k],key=lambda l:l['l']))
    if k and (HEADRE.search(ht) or re.fullmatch(r'\W*[\dIVXLCivxlc]+\W*',ht.strip())):
        page['head']=ht; L=L[k:]
    if L and len(ltext(L[-1]).strip())<=3 and L[-1]['t']>0.8*H:
        page['sig']=ltext(L[-1]).strip(); L=L[:-1]
    # footnotes: a run of small lines at the bottom whose first line opens with a mark
    k=len(L)
    BH=statistics.median([l['b']-l['t'] for l in L if len(ltext(l))>40] or [55*S])
    small=lambda l: lfs(l)<=B-1 or l['b']-l['t']<0.85*BH
    while k>0 and small(L[k-1]): k-=1
    nl=L[k:]
    while nl and not (re.match(r'\s*'+SIG+r'\[?'+NOTEMARK+r'\s+[A-Z§\d\[(]',ltext(nl[0])) or re.match(r'\s*'+SIG+r'\[?[*•#♦]\s*\S',ltext(nl[0])) or (NOTESTART and NOTESTART.match(ltext(nl[0])))): k+=1; nl=nl[1:]
    if nl and nl[0]['t']>0.55*H:
        # notes set side by side: a line on the first note's row belongs to the notes, read left to right
        while k>0 and abs(L[k-1]['b']-nl[0]['b'])<0.5*BH: k-=1; nl=[L[k]]+nl
        rows=[]
        for l in nl:
            if rows and abs(l['b']-rows[-1][0]['b'])<0.5*BH: rows[-1].append(l)
            else: rows.append([l])
        nl=[l for r in rows for l in sorted(r,key=lambda l:l['l'])]
        page['noteLines']=[words(l) for l in nl]; page['noteBoxes']=[[l['l'],l['t'],l['r'],l['b']] for l in nl]; L=L[:k]
    else: page['noteLines']=[]; page['noteBoxes']=[]
    for l in L:
        rl=l['l']-Lm; rr=Rm-l['r']; fs=lfs(l); t=ltext(l).strip()
        if fs>=B+2: kind='big'
        elif fs<=B-1.5 and rl>100*S and not re.fullmatch(r'[IVXLC]+[.,]?|[A-Z .]+',t): kind='verse'
        elif rl>40*S and rr>40*S and abs(rl-rr)<max(60*S,0.12*W): kind='centred'
        elif fs<=B-1.5 and rl>100*S: kind='verse'
        elif 30*S<=rl<=140*S: kind='indent'
        elif rl<30*S: kind='full'
        else: kind='odd'
        page['lines'].append({'B':B,'kind':kind,'rl':round(rl),'rr':round(rr),'fs':fs,'S':S,'w':words(l),'t':t,'box':[l['l'],l['t'],l['r'],l['b']]})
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
            if cur and cur['kind']=='par' and prev['rr']<25*prev['S'] and not heading and not first: cur['lines'].append(ln)
            elif cur and cur['kind'] in('centred','big') and not first and not heading and abs(ln['fs']-prev['fs'])<=FSTOL and t.isupper()==prev['t'].isupper(): cur['lines'].append(ln)
            else: new('centred',ln)
        elif k=='verse':
            if cur and cur['kind']=='verse' and not first: cur['lines'].append(ln)
            else: new('verse',ln)
        elif k=='indent' and ln['fs']>=ln['B']-1: new('par',ln)
        elif k in('full','indent') and cur and cur['kind']=='par' and prev['rr']<25*prev['S'] and abs(ln['fs']-prev['fs'])<=FSTOL: cur['lines'].append(ln)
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
