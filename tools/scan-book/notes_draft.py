"""notes_draft.py BOOK.json OUT.txt: each page's notes split at their marks, marks as printed by order (* † ‡ § || ¶ **),
references' OCR slips mended (Ib., lowercase roman chapters, arabic verses); for checking against the page images"""
import sys,json,re
sys.argv=[sys.argv[0],sys.argv[1]]+sys.argv[2:]
exec(open(__import__('os').path.join(__import__('os').path.dirname(__file__), 'marks.py')).read().split('BM=')[0].replace("B=json.load(open(sys.argv[1]))",""))
B=json.load(open(sys.argv[1]))
ROM=re.compile(r'^[ivxlc]+[.,;]?$')
def fix(n):
    ws=n.split(' ')
    out=[]
    for i,w in enumerate(ws):
        w=re.sub(r'^lb\.',"Ib.",w)
        if re.fullmatch(r'I[xvilc]+[.,;]?',w): w='l'+w[1:]
        prev=out[-1] if out else ''
        if ROM.match(prev.lower()) and re.fullmatch(r'[\dioIlSQ]+[.,;]?',w) and not w[0].isdigit() or (ROM.match(prev) and re.fullmatch(r'\d*[ioIlSQ][\dioIlSQ]*[.,;]?',w)):
            w=w.translate(str.maketrans('ioIlSQ','101189'))
        out.append(w)
    return ' '.join(out)
with open(sys.argv[2],'w') as f:
    for fo,s in B['notes'].items():
        s=''.join(x[0] for x in s if not x[0].startswith('\x00'))
        s=re.sub(r'^\s*[A-Z]\d?\s+(?=[*•♦#]\s)','',s)   # a signature letter on the notes' first line
        f.write(f'p.{fo}\n')
        for k,n in enumerate(split_notes(s)):
            n=re.sub(r'^\[?\S+\s*','',n) if not n.startswith('[') else '['+re.sub(r'^\[\S+\s*','',n)
            f.write(f'{SYM[k]} {fix(n)}\n')
