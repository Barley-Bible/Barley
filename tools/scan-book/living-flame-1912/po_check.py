"""po_check.py POEMS.txt BOOK2.json FIRST LAST: stanza numbers in sequence in each poem; the words against the blocks'"""
import sys,re,json,difflib
R={'I':1,'V':5,'X':10,'L':50}
def rom(s):
    v=0
    for k,c in enumerate(s):
        x=R[c]; v+= -x if k+1<len(s) and R[s[k+1]]>x else x
    assert s==toroman(v),s
    return v
def toroman(n):
    out=''
    for v,r in ((50,'L'),(40,'XL'),(10,'X'),(9,'IX'),(5,'V'),(4,'IV'),(1,'I')):
        while n>=v: out+=r; n-=v
    return out
L=[l.rstrip('\n') for l in open(sys.argv[1])]
title=None; want=None; words=[]; bad=0
for l in L:
    if l.startswith('# '): title=l; want=1; words+=re.sub(r'\{..\}','',l[2:]).split(); continue
    m=re.match(r'([nN]) (\S+)$',l)
    if m:
        v=int(m.group(2)) if m.group(1)=='n' else rom(m.group(2))
        if v!=want: print('number',title,m.group(2),'wanted',want); bad+=1
        want=v+1; continue
    if l.startswith('@') or not l.strip(): continue
    t=re.sub(r'^(#\+|##|:|>) ?','',l); t=re.sub(r'\{..\}','',t)
    words+= t.split()
B=json.load(open(sys.argv[2]))['blocks']
bw=[]
for i in range(int(sys.argv[3]),int(sys.argv[4])+1):
    for s,f in B[i]['segs']:
        if s.startswith('\0'): bw.append(' '); continue
        bw.append(s)
    bw.append(' ')
bw=''.join(bw).split()
norm=lambda w:re.sub(r'[_^*]','',w).lower()
A=[norm(w) for w in words]; Bn=[norm(w) for w in bw]
# the stanza numbers the blocks have are left out of the comparison
NUM=re.compile(r'[ivxl]+|in|ill|\d+')
Bn=[w for w in Bn if not NUM.fullmatch(w)]; A=[w for w in A if not NUM.fullmatch(w)]
sm=difflib.SequenceMatcher(None,Bn,A,autojunk=False)
for tag,i1,i2,j1,j2 in sm.get_opcodes():
    if tag!='equal': print(tag,' '.join(Bn[i1:i2])[:100],'=>',' '.join(A[j1:j2])[:100])
print(len(A),'words;',bad,'numbering faults')
