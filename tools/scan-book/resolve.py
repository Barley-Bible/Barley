"""resolve.py VOTE.json AFOL.json OCRSDIR D.txt... -o OUT.json: decide each place where copies A and B differ,
by a third reading (ocrs on A's page image, OCRSDIR/<leaf>.txt), the 1916 edition's text (D, context only)
and a dictionary; what none decides is flagged for the page images."""
import sys,json,re,os,argparse
ap=argparse.ArgumentParser(); ap.add_argument('vote'); ap.add_argument('afol'); ap.add_argument('ocrs'); ap.add_argument('d',nargs='+'); ap.add_argument('-o',required=True)
a=ap.parse_args()
V=json.load(open(a.vote)); leaf_of={v:int(k) for k,v in json.load(open(a.afol)).items()}
def letters(s): return ' '.join(re.sub(r'[^a-z0-9]','',w) for w in s.lower().replace('-\n','').split() if re.sub(r'[^a-z0-9]','',w))
def dehy(s): return re.sub(r'-\s*\n\s*','',s)
C={}
for f,l in leaf_of.items():
    p=os.path.join(a.ocrs,f'{l}.txt')
    if os.path.exists(p): C[f]=' '+letters(dehy(open(p).read()))+' '
CR={}
for f,l in leaf_of.items():
    p=os.path.join(a.ocrs,f'{l}.txt')
    if os.path.exists(p):
        toks=dehy(open(p).read()).split()
        CR[f]=[(t,re.sub(r'[^a-z0-9]','',t.lower())) for t in toks]
def craw(f,before,mid,after):
    """ocrs's own token(s) for mid, found by the letters of the words around it"""
    toks=CR.get(f)
    if not toks: return None
    seq=[x for x in letters(' '.join(before)).split()]; m=letters(mid).split(); aft=letters(' '.join(after)).split()
    want=seq+m+aft
    L=[t[1] for t in toks if t[1]]; R=[t[0] for t in toks if t[1]]
    hits=[i for i in range(len(L)-len(want)+1) if L[i:i+len(want)]==want]
    if len(hits)!=1: return None
    i=hits[0]+len(seq)
    return ' '.join(R[i:i+len(m)])
def pun(x): return re.sub(r'[A-Za-z0-9]','',x.replace('‘',"'").replace('’',"'").replace('“','"').replace('”','"'))
D=' '+' '.join(letters(dehy(open(x).read())) for x in a.d)+' '
WORDS=set()
for f in ('/usr/share/dict/american-english','/usr/share/dict/british-english'):
    WORDS|={w.strip().lower() for w in open(f,encoding='utf-8',errors='ignore')}
def isword(t):
    ws=[w for w in letters(t).split()]
    return bool(ws) and all(w in WORDS or w.isdigit() for w in ws)
def found(hay,before,mid,after):
    s=' '+' '.join(x for x in (letters(' '.join(before)),letters(mid),letters(' '.join(after))) if x)+' '
    return s in hay
out={}; n={}
def decide(f,d):
    A=' '.join(d['a']); B=' '.join(d['b'])
    ctx=d.get('ctx')
    if ctx:
        k=ctx.index('|'); before,after=ctx[:k][-2:],ctx[k+1:][:2]
    else: before=after=[]
    la,lb=letters(A),letters(B)
    if la==lb:
        if d['kind']=='punct' or d['kind']=='replace':
            # B's OCR reads ' as / and adds stray marks
            Bf=B.replace('/',"'")
            if Bf==A: return 'A','b-slash'
            if re.sub(r"[^\w'\"]",'',A)==re.sub(r"[^\w'\"]",'',B) and re.search(r'[\^\\|■•»#<]',B) and not re.search(r'[\^\\|■•»#<]',A): return 'A','b-junk'
            if re.search(r'[\^\\|■•»#<]',A) and not re.search(r'[\^\\|■•»#<]',B): return 'B','a-junk'
        JUNK=r'[\^\\|■•»#<>%/(\[\]♦€]'
        if re.sub(JUNK,'',B.replace('/',"'"))==A or re.sub(JUNK,'',B)==re.sub(r"['.,]",'',A) and '/' in B: return 'A','b-junk2'
        if A.replace('*','')==re.sub(JUNK,'',B).replace('*','') and A.count('*')!=B.count('*'): return 'A','mark'
        if re.sub(r'[♦€]','*',B)==A: return 'A','b-star'
        if A.rstrip('-')==B.rstrip('-'): return 'A','hyphen'
        if re.fullmatch(r'.*\.',A) and B==A[:-1]+'-': return 'A','b-dash'
        if B==A.replace(',',',,') or B==A.replace('.','..'): return 'A','b-double'
        if re.sub(r"(?<=\w)[.'](?=\w)",'',A)==B and isword(B): return 'B','a-inner'
        cr=craw(f,before,A,after)
        # ocrs leaves out most punctuation: only what it reads counts
        if cr is not None and pun(cr):
            if pun(cr)==pun(A) and pun(cr)!=pun(B): return 'A','ocrs-punct'
            if pun(cr)==pun(B) and pun(cr)!=pun(A): return 'B','ocrs-punct'
        return 'flag','punct'
    if d['kind']=='insert':
        if not lb or not isword(B) or len(lb.replace(' ',''))<2: return 'A','b-junk-insert'
    if d['kind']=='delete':
        if not la: return 'A','a-mark'
    c=C.get(f)
    fa=fb=None
    if c is not None:
        fa,fb=found(c,before,A,after),found(c,before,B,after)
        if fa and not fb: return 'A','ocrs'
        if fb and not fa: return 'B','ocrs'
    da,db=found(D,before,A,after),found(D,before,B,after)
    if da and not db: return 'A','1916'
    if db and not da: return 'B','1916'
    if len(d['a'])!=1 or len(d['b'])!=1: return 'flag','words'
    wa,wb=isword(A),isword(B)
    if wa and not wb: return 'A','dict'
    if wb and not wa: return 'B','dict'
    return 'flag','words'
HAND={'nihil','title','xxi','xxii','xxiii','xxiv','183','184','185','186','187'}
for f,ds in V['diffs'].items():
    for d in ds:
        r,why=('hand','hand') if f in HAND else decide(f,d); d['take']=r; d['why']=why; n[(r,why)]=n.get((r,why),0)+1
json.dump(V,open(a.o,'w'))
for k,v in sorted(n.items(),key=lambda x:-x[1]): print(k,v)
