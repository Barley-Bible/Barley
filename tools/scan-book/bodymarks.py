"""bodymarks.py BOOK.json NOTES.json [FOUND.json]: the note marks found in each page's text against its notes"""
import sys,json,re
B=json.load(open(sys.argv[1])); N=json.load(open(sys.argv[2]))
BM=re.compile(r'(?<=\S)\*\*|(?<=\S)\*|††|†|‡|\|\||¶|(?<=[a-z.,;:!?’”)\]])§(?=\s|$|—)|(?<=[.,;:!?’”)\]])[tfJ+!|X](?=\s|$|—)')
NUM=re.compile(r'\((?:\d{1,2}|[x*•ia])\)')   # numbered marks, on pages whose notes are numbered
found={}; folio=None
for bi,b in enumerate(B['blocks']):
    for si,(t,fl) in enumerate(b['segs']):
        if t.startswith('\x00PB:'): folio=t[4:]; continue
        if t.startswith('\x00'): continue
        pat=NUM if N.get(folio) and N[folio][0][0].startswith('(') else BM
        for m in pat.finditer(t): found.setdefault(folio,[]).append((bi,si,m.start(),m.end(),m.group(),t[max(0,m.start()-25):m.end()+10]))
bad=[]
for f in sorted(set(found)|set(N),key=lambda x:(x.isdigit(),int(x) if x.isdigit() else 0)):
    ms=found.get(f,[]); ns=N.get(f,[])
    if len(ms)!=len(ns): bad.append(f); print(f'p.{f}: notes {[n[0] for n in ns]} marks',[(m[4],m[5]) for m in ms])
print(len(bad),'pages differ')
if len(sys.argv)>3: json.dump(found,open(sys.argv[3],'w'),ensure_ascii=False)
