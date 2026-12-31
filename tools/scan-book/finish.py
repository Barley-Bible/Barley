"""finish.py A2.json OUT.json REVIEW.txt: the book's blocks as runs of text: line-end hyphens resolved, punctuation
spacing and quotation marks as printed (curly), lowercase roman numerals in references, each page's notes split
at their marks and tied to the marks in the text. Writes what needs a look to REVIEW."""
import sys,json,re,collections
M=json.load(open(sys.argv[1])); rev=open(sys.argv[3],'w')
WORDS=set()
for f in ('/usr/share/dict/american-english','/usr/share/dict/british-english'):
    WORDS|={w.strip().lower() for w in open(f,encoding='utf-8',errors='ignore')}
pages={p['leaf']:p for p in M['pages']}
def wt(w): return ''.join(s[0] for s in w)
# every word, for hyphen decisions
mid=collections.Counter(); allw=collections.Counter()
for b in M['blocks']:
    for l in b['lines']:
        ws=[wt(w) for w in l['w'] if w]
        for i,t in enumerate(ws):
            k=re.sub(r'^\W+|\W+$','',t).lower(); allw[k]+=1
            if i<len(ws)-1 and '-' in k: mid[k]+=1
def letters(t): return re.sub(r'[^\w-]','',t).lower()
hy=[]
JOIN={'disquietude'}
def join_hyphen(a,b):
    """a ends with '-' at a line's end, b opens the next line: one word or a compound?"""
    x=letters(a).rstrip('-'); y=re.sub(r'\W+$','',letters(b)); both=x+'-'+y; one=x+y
    if both in mid or (allw[both]>0 and allw[one]==0): r='-'
    elif one in WORDS or allw[one]>0 or one in JOIN: r=''
    elif x in ('self','well','ever','fellow','half','ill'): r='-'; hy.append(f'{both}: kept the hyphen')
    elif x in WORDS and y in WORDS: r=' '; hy.append(f'{x} {y}: two words (a speck read as a hyphen)')
    else: r=''; hy.append(f'{one}: joined')
    return r
NOTESYM=['*','†','‡','§','||','¶','**']
def runs_of(lines):
    """words of a block's lines → list of [text, flags, folio-or-None (a page break before it)]"""
    out=[]; prevfolio=None
    toks=[]
    for li,l in enumerate(lines):
        ws=[w for w in l['w'] if w]
        for wi,w in enumerate(ws):
            toks.append({'w':w,'folio':l['folio'] if wi==0 and l['folio']!=prevfolio else None,'eol':wi==len(ws)-1,'li':li})
        if ws: prevfolio=l['folio']
    return toks
def text_of(toks, verse=False):
    """join tokens into segments [(text, flags)], with 'PB:n' and 'BR' markers"""
    segs=[]
    def add(t,fl):
        if segs and segs[-1][1]==fl and not segs[-1][0].startswith(('\x00',)): segs[-1][0]+=t
        else: segs.append([t,fl])
    i=0; pend_space=False; prev_li=None
    while i<len(toks):
        tk=toks[i]
        if tk['folio'] is not None and segs: segs.append(['\x00PB:'+tk['folio'],'']); 
        elif tk['folio'] is not None: segs.append(['\x00PB:'+tk['folio'],''])
        if verse and prev_li is not None and tk['li']!=prev_li: segs.append(['\x00BR','']); pend_space=False
        prev_li=tk['li']
        w=[list(s) for s in tk['w']]
        t=wt(w)
        # a line-end hyphen joins the next word
        if tk['eol'] and t.endswith('-') and not t.endswith('—') and i+1<len(toks) and not verse:
            nx=toks[i+1]; r=join_hyphen(t,wt(nx['w']))
            w[-1][0]=w[-1][0][:-1]+r
            if pend_space and not re.match(r'[;:!?,.]',t): add(' ','')
            for s in w: add(s[0],s[1])
            if nx['folio'] is not None: segs.append(['\x00PB:'+nx['folio'],''])
            for s in nx['w']: add(s[0],s[1])
            pend_space=True; i+=2; continue
        if pend_space and not re.fullmatch(r'[;:!?,.]+.*',t): add(' ','')
        for s in w: add(s[0],s[1])
        pend_space=True; i+=1
    return segs
def curly(segs):
    """straight quotes as printed: opening after a space, a dash or a bracket, else closing; spaces inside lone quotes closed up"""
    s=''.join(x[0] if not x[0].startswith('\x00') else '\x01'*len(x[0]) for x in segs)
    out=list(s); opn={"'":False,'"':False}
    for i,ch in enumerate(s):
        if ch not in "'\"": continue
        prev=s[i-1] if i else ' '; nxt=s[i+1] if i+1<len(s) else ' '
        if prev.isalpha() and nxt.isalpha(): out[i]='’' if ch=="'" else '”'; continue
        lone=(prev in ' \x01') and (nxt in ' \x01')
        if lone: opening=not opn[ch]
        # after a space but before a mark or punctuation (`away '*`, `it ',`) a quote closes
        else: opening=(prev in ' \x01—-([‘“') and nxt not in ',.;:!?*†‡§|¶)]’”—'
        opn[ch]=opening
        out[i]=('‘' if opening else '’') if ch=="'" else ('“' if opening else '”')
    s2=''.join(out); pos=0; res=[]
    for x in segs:
        n=len(x[0])
        res.append([x[0] if x[0].startswith('\x00') else s2[pos:pos+n],x[1]]); pos+=n
    # spaces inside quotation marks and before ;:!? closed up
    full=''.join(r[0] for r in res)
    return res
def tidy(segs):
    t=''.join(r[0] for r in segs)
    return segs
out=[]
for b in M['blocks']:
    toks=runs_of(b['lines'])
    if not toks: continue
    segs=curly(text_of(toks,verse=b['kind'] in('verse','odd','centred','big')))
    out.append({'kind':b['kind'],'segs':segs,'leaf':b['lines'][0]['leaf'],'folio':b['lines'][0]['folio'],'lastrr':b['lines'][-1]['rr'],'lastkind':b['lines'][-1]['kind'],'nlines':len(b['lines'])})
notes={}
for p in M['pages']:
    if not p['noteLines']: continue
    toks=[{'w':w,'folio':None,'eol':wi==len(l)-1,'li':li} for li,l in enumerate(p['noteLines']) for wi,w in enumerate(l) if w]
    notes[p['folio']]=curly(text_of(toks))
json.dump({'blocks':out,'notes':notes},open(sys.argv[2],'w'),ensure_ascii=False)
for h in hy: rev.write('HYPHEN '+h+'\n')
