"""notes_apply.py NOTES.txt FIX.tsv OUT.json: the checked notes per page: rows 'page<TAB>old<TAB>new' (\\n for a new
line; an empty old replaces the page's notes), each old found exactly once; then the printing's usual forms. Marks are * † ‡ § || ¶ ** †† or numbered, (1)."""
import sys,json,re
pages={}; order=[]; cur=None
for ln in open(sys.argv[1],encoding='utf-8'):
    ln=ln.rstrip('\n')
    if re.fullmatch(r'p\.\S+',ln): cur=ln[2:]; pages[cur]=[]; order.append(cur)
    elif ln: pages[cur].append(ln)
txt={p:'\n'.join(v) for p,v in pages.items()}
for row in open(sys.argv[2],encoding='utf-8'):
    row=row.rstrip('\n')
    if not row: continue
    p,old,new=row.split('\t'); old=old.replace('\\n','\n'); new=new.replace('\\n','\n')
    if not old: txt[p]=new; (order.append(p) if p not in order else None); continue
    if txt.get(p,'').count(old)!=1: sys.exit(f'p.{p}: {old!r} found {txt.get(p,"").count(old)} times')
    txt[p]=txt[p].replace(old,new)
out={}
for p in order:
    notes=[]
    for ln in txt[p].split('\n'):
        if not ln.strip(): continue
        mark,_,body=ln.partition(' ')
        body=re.sub(r'\bBk\. I\b','Bk. 1',body); body=re.sub(r'(^|\s)I (Cor|Thess|Tim|Pet|S\. Pet|St\. John|S\. John|Kings)\.',r'\g<1>1 \2.',body)
        body=re.sub(r'“ ','“',body); body=re.sub(r' ”','”',body); body=re.sub(r'‘ ','‘',body)
        if mark not in ('*','†','‡','§','||','¶','**','††') and not re.fullmatch(r'\(\d+\)',mark): sys.exit(f'p.{p}: no mark in {ln!r}')
        notes.append([mark,body])
    if notes: out[p]=notes
json.dump(out,open(sys.argv[3],'w'),ensure_ascii=False,indent=0)
print(len(out),'pages,',sum(len(v) for v in out.values()),'notes')
