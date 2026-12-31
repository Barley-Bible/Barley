"""abbyy_pages.py ABBYY.gz OUT.json: each page's text paragraphs from IA's ABBYY FineReader XML:
paragraph alignment and indents, and each line's box and runs (text, italic, small caps, bold, font size)."""
import sys,json,gzip
import xml.etree.ElementTree as ET
NS='{http://www.abbyy.com/FineReader_xml/FineReader6-schema-v1.xml}'
pages=[]
for ev,el in ET.iterparse(gzip.open(sys.argv[1])):
    if el.tag!=NS+'page': continue
    P={'w':int(el.get('width')),'h':int(el.get('height')),'pars':[]}
    for blk in el.iter(NS+'block'):
        if blk.get('blockType')!='Text': continue
        for par in blk.iter(NS+'par'):
            pr={'align':par.get('align','Left'),'si':int(par.get('startIndent','0')),'li':int(par.get('leftIndent','0')),'ri':int(par.get('rightIndent','0')),'lines':[]}
            for ln in par.iter(NS+'line'):
                runs=[]
                for f in ln.iter(NS+'formatting'):
                    t=''.join((c.text or '') for c in f.iter(NS+'charParams'))
                    if not t: continue
                    k=(f.get('italic')=='true',f.get('smallcaps')=='true',f.get('bold')=='true',float(f.get('fs','0').rstrip('.') or 0))
                    if runs and tuple(runs[-1][1:])==k: runs[-1][0]+=t
                    else: runs.append([t,*k])
                if runs: pr['lines'].append({'l':int(ln.get('l')),'t':int(ln.get('t')),'r':int(ln.get('r')),'b':int(ln.get('b')),'runs':runs})
            if pr['lines']: P['pars'].append(pr)
    pages.append(P); el.clear()
json.dump(pages,open(sys.argv[2],'w'))
print(len(pages),'pages')
