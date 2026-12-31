"""spot.py XML PAGE...: each page's text as it will read (notes in brackets)"""
import sys,re
x=open(sys.argv[1]).read()
x=re.sub(r'<note>(.*?)</note>',r' [NOTE: \1]',x,flags=re.S)
x=re.sub(r'</(p|h\d|l|verse)>','\n',x)
# keep only the first of repeated page marks
seen=set()
def pb(m):
    n=m.group(1)
    if n in seen: return ''
    seen.add(n); return f'\x00{n}\x00'
x=re.sub(r'<pb n="([^"]+)"/>',pb,x)
x=re.sub(r'<[^>]+>','',x)
parts=x.split('\x00')
pages={parts[i]:parts[i+1] for i in range(1,len(parts)-1,2)}
for p in sys.argv[2:]: print(f'=== {p}\n{pages[p].strip()}\n')
