"""abbyy_pages.py ABBYY.gz OUT.json: each page's text paragraphs from IA's ABBYY FineReader XML
(FineReader 6 or 10 schema): paragraph alignment and indents, and each line's box and runs (text,
italic, small caps, bold, font size). In the FineReader 10 schema a run's and a paragraph's looks
may come from their style (fontStyle, paragraphStyle), which the run's own attributes override.
--glyph-sizes: the OCR gave no real font sizes (every run the same), so each line's size is estimated
from its letters' heights (x-height letters, else capitals and figures), scaled so that the book's
commonest size reads 10."""
import sys,json,gzip,statistics,collections
import xml.etree.ElementTree as ET
ap=sys.argv[1:]; glyph='--glyph-sizes' in ap; ap=[a for a in ap if a!='--glyph-sizes']
pages=[]; NS=None; FST={}; PST={}
XH=set('acemnorsuvwxz'); CAP=set('ABCDEFGHIKLMNOPRSTUVWXYZ0123456789')
def yes(v): return v in ('true','1')
for ev,el in ET.iterparse(gzip.open(ap[0]),events=('start','end')):
    if NS is None:
        NS=el.tag[:el.tag.index('}')+1]
    if ev!='end': continue
    if el.tag==NS+'fontStyle': FST[el.get('id')]=dict(el.attrib); continue
    if el.tag==NS+'paragraphStyle': PST[el.get('id')]=dict(el.attrib); continue
    if el.tag!=NS+'page': continue
    P={'w':int(el.get('width')),'h':int(el.get('height')),'pars':[]}
    for blk in el.iter(NS+'block'):
        if blk.get('blockType')!='Text': continue
        for par in blk.iter(NS+'par'):
            ps=PST.get(par.get('style'),{})
            def pa(k,d): return par.get(k,ps.get(k,d))
            pr={'align':pa('align','Left'),'si':int(pa('startIndent','0')),'li':int(pa('leftIndent','0')),'ri':int(pa('rightIndent','0')),'lines':[]}
            for ln in par.iter(NS+'line'):
                runs=[]; xh=[]; ch=[]
                for f in ln.iter(NS+'formatting'):
                    for c in f.iter(NS+'charParams'):
                        if c.get('t') is None: continue
                        h=int(c.get('b'))-int(c.get('t'))
                        if c.text in XH: xh.append(h)
                        elif c.text in CAP: ch.append(h)
                    t=''.join((c.text or '') for c in f.iter(NS+'charParams'))
                    if not t: continue
                    fs=FST.get(f.get('style'),{})
                    def fa(k,d=''): return f.get(k,fs.get(k,d))
                    k=(yes(fa('italic')),yes(fa('smallcaps')),yes(fa('bold')),float(fa('fs','0').rstrip('.') or 0))
                    if runs and tuple(runs[-1][1:])==k: runs[-1][0]+=t
                    else: runs.append([t,*k])
                if runs:
                    em=statistics.median(xh)/0.45 if len(xh)>=3 else statistics.median(ch)/0.68 if ch else None
                    pr['lines'].append({'l':int(ln.get('l')),'t':int(ln.get('t')),'r':int(ln.get('r')),'b':int(ln.get('b')),'runs':runs,'em':em})
            if pr['lines']: P['pars'].append(pr)
    pages.append(P); el.clear()
if glyph:
    body=collections.Counter(round(l['em']/4)*4 for p in pages for par in p['pars'] for l in par['lines'] if l['em'] and len(''.join(r[0] for r in l['runs']))>40).most_common(1)[0][0]
    for p in pages:
        for par in p['pars']:
            for l in par['lines']:
                if l['em']:
                    for r in l['runs']: r[4]=round(20*l['em']/body)/2
for p in pages:
    for par in p['pars']:
        for l in par['lines']: del l['em']
json.dump(pages,open(ap[1],'w'))
print(len(pages),'pages')
