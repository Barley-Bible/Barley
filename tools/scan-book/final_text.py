"""final_text.py BOOK.json TEXTFIX.tsv OUT.json: the checked fixes put into the blocks' text (each 'old' once on its page;
an old written '=TEXT' matches only a segment that is exactly TEXT, and its new replaces the whole segment)"""
import sys,json
B=json.load(open(sys.argv[1])); fixes=[l.rstrip('\n').split('\t') for l in open(sys.argv[2],encoding='utf-8') if l.strip()]
used=[0]*len(fixes)
f=None
for b in B['blocks']:
    for s in b['segs']:
        if s[0].startswith('\x00PB:'): f=s[0][4:]; continue
        for i,(p,old,new) in enumerate(fixes):
            if p!=f: continue
            if old.startswith('='):
                if s[0]==old[1:]: used[i]+=1; s[0]=new
            elif old in s[0]:
                used[i]+=s[0].count(old); s[0]=s[0].replace(old,new)
bad=[(fixes[i],u) for i,u in enumerate(used) if u!=1]
if bad: sys.exit(f'fixes not used exactly once: {bad}')
import re
for b in B['blocks']:
    for s in b['segs']:
        if s[0].startswith('\x00'): continue
        t=s[0]
        t=re.sub(r'(^|(?<=\s))\*\s+(?=[A-Za-z])','‘',t)      # an opening quote both scans read as *
        t=re.sub(r'(^|\s)\*\s*$',r'\1',t)                  # a speck
        t=re.sub(r'([‘“])\s+',r'\1',t)
        t=re.sub(r'(?<=\S)\s+([’”])(?=[\s,.;:!?*†‡§¶|—]|$)',r'\1',t)
        t=re.sub(r'\s+([;:!?])',r'\1',t)
        s[0]=t
json.dump(B,open(sys.argv[3],'w'),ensure_ascii=False)
