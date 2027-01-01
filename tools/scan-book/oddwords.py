"""oddwords.py XML DICT... -- OTHER.txt...: words of the text found in no dictionary and in no other copy's OCR"""
import re, sys, collections
a = sys.argv.index('--')
x = open(sys.argv[1]).read()
x = re.sub(r'<pb [^>]*>', '', x)
x = re.sub(r'<[^>]+>', ' ', x)
known = set()
for f in sys.argv[2:a]:
    known |= {w.strip().lower() for w in open(f, errors='replace')}
other = set()
for f in sys.argv[a + 1:]:
    other |= set(re.findall(r"[a-zæœ]+", open(f, errors='replace').read().lower()))
c = collections.Counter(); ctx = {}
for m in re.finditer(r"[A-Za-zÆæŒœéèëêàâïîôûüç]+", x):
    w = m.group(0).lower()
    if w in known or w in other: continue
    if w.endswith('s') and (w[:-1] in known or w[:-1] in other): continue
    c[w] += 1; ctx.setdefault(w, x[max(0, m.start() - 40):m.end() + 30].replace('\n', ' '))
for w, n in sorted(c.items()):
    print(f'{n:3} {w:18} {ctx[w]!r}')
