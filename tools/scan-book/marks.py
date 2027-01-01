"""marks.py BOOK.json: each page's footnotes split at their marks, and the marks found in the page's text"""
import sys,json,re
B=json.load(open(sys.argv[1]))
SYM=['*','†','‡','§','||','¶','**']
NM=r'(?:\*\*|\*|†|‡|§|\|\||¶|II|\\\\|[tfJXIj+|])'
FORMS={'*':[r'\*'],'†':[r'†',r't',r'f',r'j',r'\|',r'!',r'I',r'■j-',r'1'],'‡':[r'‡',r'J',r'X',r'\+',r'I',r'\{',r'\$',r'i',r't',r'f'],'§':[r'§',r'\$'],'||':[r'\|\|',r'II',r'\|',r'll',r'\\\\'],'¶':[r'¶',r'\\\\',r'H',r'IF',r'\|'],'**':[r'\*\*']}
def split_notes(s):
    """the page's notes, split only where the next mark expected (*, †, ‡ …) begins one"""
    s=' '+s.strip(); out=[]; k=0; pos=0; starts=[]
    for k,sym in enumerate(SYM):
        if k==6: alts=r'\*\*'
        else: alts='|'.join(FORMS[sym])
        m=re.compile(r'(?:^|(?<=[.\])\d;,:]))\s+\[?(?:'+alts+r')(?=\s+\S)').search(s,pos if k==0 else pos+1)
        if k==0: m=re.compile(r'^\s*\[?[*•♦#]').search(s)
        if not m: break
        starts.append(m.start()); pos=m.end()
    starts.append(len(s))
    return [s[starts[i]:starts[i+1]].strip() for i in range(len(starts)-1)]
BM=re.compile(r'(?<=\S)\*\*|(?<=\S)\*|†|‡|\|\||¶|(?<=[.,;:!?’”)\]])[tfJ+!|X](?=\s|$|—)|(?<=[a-z])[†‡](?=\s|$)')
found={}; folio=None
for bi,b in enumerate(B['blocks']):
    for si,(t,fl) in enumerate(b['segs']):
        if t.startswith('\x00PB:'): folio=t[4:]; continue
        if t.startswith('\x00'): continue
        for m in BM.finditer(t): found.setdefault(folio,[]).append((bi,si,m.start(),m.group()))
bad=0
for f,s in B['notes'].items():
    s=''.join(x[0] for x in s if not x[0].startswith('\x00'))
    ns=split_notes(s); ms=found.get(f,[])
    if len(ns)!=len(ms):
        bad+=1; print(f'p.{f}: {len(ns)} notes, {len(ms)} marks'); print('   notes:',ns); print('   marks:',[m[3] for m in ms])
for f,ms in found.items():
    if f not in B['notes']: bad+=1; print(f'p.{f}: no notes, marks',[m[3] for m in ms])
print('pages with a mismatch:',bad)
