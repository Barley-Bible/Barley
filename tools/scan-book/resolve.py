"""resolve.py VOTE.json AFOL.json OCRSDIR D.txt... -o OUT.json: decide each place where copies A and B differ,
by a third reading (ocrs on A's page image, OCRSDIR/<leaf>.txt), another edition's or copy's text (D, context only)
and a dictionary; what none decides is flagged for the page images."""
import sys,json,re,os,argparse
ap=argparse.ArgumentParser(); ap.add_argument('vote'); ap.add_argument('afol'); ap.add_argument('ocrs'); ap.add_argument('d',nargs='+'); ap.add_argument('-o',required=True)
ap.add_argument('--notes-later',action='store_true',help='differences wholly inside footnotes are not flagged (the notes are read from the images afterwards): B is taken')
ap.add_argument('--more-rules',action='store_true',help='the rules added for the Ascent (1906): a footnote\'s words only A has kept, ¬ hyphens, lone specks, / for ’ and « for ‘, stray stops before a lowercase word, case settled by the third reading, note marks read differently, a lost CHAPTER line; and the context of differences in punctuation. Without it, the rules Dark Night (1908) was read with, so that its decide.txt still numbers the same places')
ap.add_argument('--hand',default='',help='folios set by hand from the page images (comma-separated): their differences are not decided here')
a=ap.parse_args(); MORE=a.more_rules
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
    ctx=d.get('ctx') if (MORE or d['kind']!='punct') else None
    if ctx:
        k=ctx.index('|'); before,after=ctx[:k][-2:],ctx[k+1:][:2]
    else: before=after=[]
    la,lb=letters(A),letters(B)
    # a footnote's words that only A has are kept for the notes step (B may have missed the line)
    if MORE and not B and d['keys'] and all(k[0]=='n' for k in d['keys']): return 'A','note-keep'
    if la==lb:
        if d['kind']=='punct' or d['kind']=='replace':
            # B's OCR reads ' as / and adds stray marks
            Bf=B.replace('/',"'")
            if Bf==A: return 'A','b-slash'
            if re.sub(r"[^\w'\"]",'',A)==re.sub(r"[^\w'\"]",'',B) and re.search(r'[\^\\|■•»#<]',B) and not re.search(r'[\^\\|■•»#<]',A): return 'A','b-junk'
            if re.search(r'[\^\\|■•»#<]',A) and not re.search(r'[\^\\|■•»#<]',B): return 'B','a-junk'
        JUNK=r'[\^\\|■•»#<>%/(\[\]♦€]'
        if MORE:
            # either copy: ¬ is a line-end hyphen; a lone speck where the other has nothing; / for ’ (with
            # the stop or comma before it lost); « for ‘; a stray stop or comma before a lowercase word
            if B.replace('¬','-')==A: return 'A','hyphen-sign'
            if A.replace('¬','-')==B: return 'B','hyphen-sign'
            SPECK=r'[•€#%\\«■♦^|/]+'
            if re.fullmatch(SPECK,A) and not B: return 'B','a-speck'
            if re.fullmatch(SPECK,B) and not A: return 'A','b-speck'
            if '/' in A and "'" in B and re.sub(r"[.,;:!?]?'",'/',B)==A: return 'B','a-slash'
            if '/' in B and "'" in A and re.sub(r"[.,;:!?]?'",'/',A)==B: return 'A','b-slash2'
            if A.replace('«',"'")==B: return 'B','a-guillemet'
            if B.replace('«',"'")==A: return 'A','b-guillemet'
            nxt=after[0] if after else ''
            if nxt[:1].islower() and not re.fullmatch(r'[ivxlcj]+[.,;]?|\d.*',nxt) and not A[:1].isupper():
                if B in (A+'.',A+',','.'+A) or re.sub(r"(?<=\w)'(?=\w)",'',B)==A: return 'A','b-stray-stop'
                if A in (B+'.',B+',','.'+B): return 'B','a-stray-stop'
                if A.endswith('.') and B==A[:-1]+',': return 'B','comma-lower'
                if B.endswith('.') and A==B[:-1]+',': return 'A','comma-lower'
        if re.sub(JUNK,'',B.replace('/',"'"))==A or re.sub(JUNK,'',B)==re.sub(r"['.,]",'',A) and '/' in B: return 'A','b-junk2'
        if A.replace('*','')==re.sub(JUNK,'',B).replace('*','') and A.count('*')!=B.count('*'): return 'A','mark'
        if re.sub(r'[♦€]','*',B)==A: return 'A','b-star'
        if A.rstrip('-')==B.rstrip('-'): return 'A','hyphen'
        if re.fullmatch(r'.*\.',A) and B==A[:-1]+'-': return 'A','b-dash'
        if B==A.replace(',',',,') or B==A.replace('.','..'): return 'A','b-double'
        if re.sub(r"(?<=\w)[.'](?=\w)",'',A)==B and isword(B): return 'B','a-inner'
        cr=craw(f,before,A,after)
        if MORE:
            if A!=B and A.lower()==B.lower() and cr is not None:
                if cr.strip('.,;:!?\'"‘’“”')==A.strip('.,;:!?\'"‘’“”'): return 'A','ocrs-case'
                if cr.strip('.,;:!?\'"‘’“”')==B.strip('.,;:!?\'"‘’“”'): return 'B','ocrs-case'
        # ocrs leaves out most punctuation: only what it reads counts
        if cr is not None and pun(cr):
            if pun(cr)==pun(A) and pun(cr)!=pun(B): return 'A','ocrs-punct'
            if pun(cr)==pun(B) and pun(cr)!=pun(A): return 'B','ocrs-punct'
        return 'flag','punct'
    if MORE:
        # a note mark read differently (marks are set from the notes later): only the word counts
        MK=r"[tfJXjI1T§‡†*+•■%$#?!l7]{1,2}$"
        if re.search(r"[.,;:!?'’”/]"+MK,A) and re.search(r"[.,;:!?'’”/]\s?"+MK,B):
            ra,rb=re.sub(MK,'',A).rstrip(),re.sub(MK,'',B).rstrip()
            if ra==rb: return 'A','mark2'
            if '/' in rb and re.sub(r"[.,;:!?]?'",'/',ra)==rb: return 'A','mark2-slash'
            if '/' in ra and re.sub(r"[.,;:!?]?'",'/',rb)==ra: return 'B','mark2-slash'
            if isword(rb) and not isword(ra): return 'B','mark2-dict'
            if isword(ra) and not isword(rb): return 'A','mark2-dict'
    if MORE and not B and re.fullmatch(r'CHAPTER [IVXLC]+\.',A): return 'A','chapter'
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
    if da and not db: return 'A','other'
    if db and not da: return 'B','other'
    if len(d['a'])!=1 or len(d['b'])!=1: return 'flag','words'
    wa,wb=isword(A),isword(B)
    if wa and not wb: return 'A','dict'
    if wb and not wa: return 'B','dict'
    return 'flag','words'
HAND=set(filter(None,a.hand.split(',')))
for f,ds in V['diffs'].items():
    for d in ds:
        r,why=('hand','hand') if f in HAND else decide(f,d)
        if r=='flag' and a.notes_later and d['keys'] and all(k[0]=='n' for k in d['keys']): r,why='B','notes-later'
        d['take']=r; d['why']=why; n[(r,why)]=n.get((r,why),0)+1
json.dump(V,open(a.o,'w'))
for k,v in sorted(n.items(),key=lambda x:-x[1]): print(k,v)
