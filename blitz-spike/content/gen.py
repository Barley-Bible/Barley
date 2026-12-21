import json,re,sys,html
G=json.load(open('/tmp/gen.json'))
P119=json.load(open('/tmp/ps119.json'))['verses']
CSS='''
@font-face{font-family:"Ezra SIL";src:url("../fonts/SILEOT.ttf")}
@font-face{font-family:"Noto Serif Hebrew";src:url("../fonts/NotoSerifHebrew-Regular.ttf")}
@font-face{font-family:"Gentium";src:url("../fonts/Gentium-Regular.ttf")}
@font-face{font-family:"Gentium";font-style:italic;src:url("../fonts/Gentium-Italic.ttf")}
@font-face{font-family:"Gentium";font-weight:bold;src:url("../fonts/Gentium-Bold.ttf")}
body{font-family:"Gentium",serif;font-size:18px;line-height:1.5;margin:24px 40px;max-width:760px;color:#222;background:#fff}
h1{font-size:26px;margin:0 0 8px}h2{font-size:20px;margin:22px 0 6px;color:#345}
.he{font-family:"Ezra SIL","Noto Serif Hebrew",serif;font-size:34px;line-height:1.9}
.he2{font-family:"Noto Serif Hebrew",serif;font-size:30px;line-height:1.9}
.gr{font-family:"Gentium",serif;font-size:26px;line-height:1.6}
.vn{font-size:.5em;vertical-align:super;color:#a33;font-family:"Gentium",serif;margin:0 .2em}
.lbl{font-size:13px;color:#777;font-family:sans-serif}
'''
def head(t,extra=''):
    return f'<!DOCTYPE html><html><head><meta charset="utf-8"><title>{t}</title><style>{CSS}{extra}</style></head><body><h1>{t}</h1>'
def acc(w): return re.search('[֑-֯]',w) is not None
def verse_he(v):
    ws=[w for _,w in G[str(v)]]
    s=''
    for i,w in enumerate(ws):
        s+=w
        if i<len(ws)-1: s+= '־' if not acc(w) else ' '
    return s+'׃'
def hebrew_page(cls):
    h=head('1. Genesis 1:1-5 (WLC), RTL')
    h+='<p class="lbl">Ezra SIL</p><div dir="rtl" lang="he" class="%s">'%cls
    for v in range(1,6): h+=f'<span class="vn">{v}</span>{verse_he(v)} '
    h+='</div><p class="lbl">Noto Serif Hebrew (same text)</p><div dir="rtl" lang="he" class="he2">'
    for v in range(1,6): h+=f'<span class="vn">{v}</span>{verse_he(v)} '
    h+='</div><p class="lbl">Generic font-family:serif (no webfont) - fallback test</p><div dir="rtl" lang="he" style="font-size:30px;line-height:1.9">'+verse_he(1)+' '+verse_he(2)+'</div>'
    h+='<p class="lbl">Justified RTL + isolated word with big size to inspect mark placement</p><div dir="rtl" lang="he" class="he" style="text-align:justify;font-size:34px">'+verse_he(2)+'</div><div dir="rtl" lang="he" class="he" style="font-size:90px;line-height:1.5">בְּרֵאשִׁ֖ית בָּרָ֣א</div></body></html>'
    return h
GREEK={1:'Ἐν ἀρχῇ ἦν ὁ λόγος, καὶ ὁ λόγος ἦν πρὸς τὸν θεόν, καὶ θεὸς ἦν ὁ λόγος.',
2:'οὗτος ἦν ἐν ἀρχῇ πρὸς τὸν θεόν.',
3:'πάντα δι’ αὐτοῦ ἐγένετο, καὶ χωρὶς αὐτοῦ ἐγένετο οὐδὲ ἕν. ὃ γέγονεν'}
def greek_page():
    h=head('2. John 1:1-3 (Nestle 1904, polytonic Greek)')
    h+='<p class="lbl">Gentium</p><div lang="grc" class="gr">'
    for v,t in GREEK.items(): h+=f'<span class="vn">{v}</span>{t} '
    h+='</div><p class="lbl">Fallback: generic serif</p><div lang="grc" style="font-size:26px;line-height:1.6">'+GREEK[1]+' '+GREEK[3]+'</div>'
    h+='<p class="lbl">Large, decomposed (NFD) form</p><div lang="grc" class="gr" style="font-size:80px">'+__import__('unicodedata').normalize('NFD','ἐν ἀρχῇ ὁ λόγος')+'</div></body></html>'
    return h
def bidi_page():
    h=head('3. Mixed bidi')
    h+='''<p>In the beginning (<span class="ref">Gen 1:1</span>) the text reads <span class="he" dir="rtl" lang="he" style="font-size:26px">בְּרֵאשִׁ֖ית בָּרָ֣א אֱלֹהִ֑ים</span> and the Greek <span class="gr" lang="grc" style="font-size:20px">λόγος</span> is rendered "Word" (John 1:1); compare <span class="he" lang="he" dir="rtl" style="font-size:26px">הַשָּׁמַ֖יִם</span>, 7 times.</p>
<p>Numbers and punctuation next to RTL: Gen 1:1 <span dir="rtl" class="he" style="font-size:26px">בראשית (1:1) ברא.</span> end.</p>
<p dir="rtl" lang="he" class="he" style="font-size:28px">פסוק עברי עם English words and Gen 1:1 reference וגם λόγος יווני.</p>
<p>Isolation: <bdi class="he" style="font-size:26px">אֱלֹהִ֑ים</bdi> / <span style="unicode-bidi:isolate" class="he">אלהים</span> / <bdo dir="rtl">abc 123</bdo></p>
</body></html>'''
    return h
def cards():
    css='''.cards{display:flex;flex-wrap:wrap;gap:8px;margin:8px 0}.card{display:flex;flex-direction:column;align-items:center;border:1px solid #bbb;border-radius:6px;padding:6px 10px;background:#fafaf5;min-width:70px}
.card .o{font-size:30px;line-height:1.5}.card .t{font-style:italic;font-size:14px;color:#456}.card .s{font-size:12px;color:#a33;font-family:sans-serif}.card .g{font-size:15px}
.ib{display:inline-block;text-align:center;border:1px solid #ccc;padding:4px 8px;margin:2px;vertical-align:top}'''
    h=head('4. Interlinear cards',css)
    heb=[('בְּרֵאשִׁ֖ית','bereshit','H7225','in-beginning'),('בָּרָ֣א','bara','H1254','created'),('אֱלֹהִ֑ים','elohim','H430','God'),('אֵ֥ת','et','H853','[obj]'),('הַשָּׁמַ֖יִם','hashamayim','H8064','the-heavens'),('וְאֵ֥ת','ve\'et','H853','and-[obj]'),('הָאָֽרֶץ','ha\'aretz','H776','the-earth')]
    gr=[('Ἐν','en','G1722','in'),('ἀρχῇ','archē','G746','beginning'),('ἦν','ēn','G2258','was'),('ὁ','ho','G3588','the'),('λόγος','logos','G3056','word'),('καὶ','kai','G2532','and'),('ὁ','ho','G3588','the'),('λόγος','logos','G3056','word'),('ἦν','ēn','G2258','was'),('πρὸς','pros','G4314','toward'),('τὸν','ton','G3588','the'),('θεόν','theon','G2316','God')]
    def card(w,t,s,g,c): return f'<div class="card"><span class="o {c}">{w}</span><span class="t">{t}</span><span class="s">{s}</span><span class="g">{g}</span></div>'
    h+='<h2>Gen 1:1 flex, dir=rtl (cards wrapped in narrow box)</h2><div class="cards" dir="rtl" lang="he" style="width:380px;border:1px dashed #999">'+''.join(card(*c,'he') for c in heb)+'</div>'
    h+='<h2>Gen 1:1 flex, row-reverse in LTR container</h2><div class="cards" style="flex-direction:row-reverse;justify-content:flex-end;width:380px;border:1px dashed #999">'+''.join(card(*c,'he') for c in heb)+'</div>'
    h+='<h2>Gen 1:1 inline-block, dir=rtl</h2><div dir="rtl" lang="he">'+''.join(f'<span class="ib"><div class="o he" style="font-size:30px">{w}</div><div style="font-style:italic;font-size:14px">{t}</div><div style="font-size:12px;color:#a33">{s}</div><div style="font-size:15px">{g}</div></span>' for w,t,s,g in heb)+'</div>'
    h+='<h2>John 1:1 flex LTR, wrapping</h2><div class="cards" style="width:520px;border:1px dashed #999">'+''.join(card(*c,'gr') for c in gr)+'</div></body></html>'
    return h
def ruby_page():
    h=head('7. CSS ruby interlinear')
    h+='<p class="gr" lang="grc"><ruby>Ἐν<rt>en / in</rt></ruby> <ruby>ἀρχῇ<rt>archē / beginning</rt></ruby> <ruby>ἦν<rt>ēn / was</rt></ruby> <ruby>ὁ<rt>ho</rt></ruby> <ruby>λόγος<rt>logos / word</rt></ruby></p>'
    h+='<p class="he" dir="rtl" lang="he"><ruby>בְּרֵאשִׁ֖ית<rt>bereshit</rt></ruby> <ruby>בָּרָ֣א<rt>bara</rt></ruby> <ruby>אֱלֹהִ֑ים<rt>elohim</rt></ruby></p>'
    h+='<p class="gr">Display:ruby-text via CSS: <span style="display:ruby"><span style="display:ruby-base">λόγος</span><span style="display:ruby-text">word</span></span></p></body></html>'
    return h
def foot_page():
    css='''.rl{color:#c00}sup a{color:#06c;text-decoration:none;font-size:.7em}.poem{margin:8px 0 8px 1em}.poem p{margin:0;padding-left:2.5em;text-indent:-2.5em}.poem p.i2{padding-left:4em}
.fn{border-top:1px solid #999;margin-top:24px;font-size:15px}.fn li{margin:3px 0}h3{font-size:18px;font-style:italic;text-align:center;margin:20px 0 4px}'''
    h=head('5. Footnotes, red letters, headings, poetry',css)
    h+='<h2>Matthew 5</h2><h3>The Beatitudes</h3><p><span class="vn">1</span>And seeing the multitudes, he went up into a mountain<sup><a href="#fn1">[1]</a></sup>: and when he was set, his disciples came unto him: <span class="vn">2</span><span class="rl">And he opened his mouth, and taught them, saying,</span> <span class="vn">3</span><span class="rl">Blessed are the poor in spirit: for theirs is the kingdom of heaven.</span><sup><a href="#fn2">[2]</a></sup></p>'
    h+='<h2>Psalm 23</h2><h3>The LORD is my shepherd</h3><div class="poem">'
    d=json.load(open('/tmp/ps23.json'))['verses']
    for v in d:
        t=v['text'].replace('\n',' ')
        parts=re.split(r'(?<=[;:]) ',t)
        h+=f'<p><span class="vn">{v["verse"]}</span>{parts[0]}</p>'
        for p in parts[1:]: h+=f'<p class="i2">{p}</p>'
    h+='</div><div class="fn"><ol><li id="fn1">Gk. <span class="gr" lang="grc">ὄρος</span>, hill or mountain. <a href="#top">&#8617;</a></li><li id="fn2">Some manuscripts omit v. 3 words. See <i>Gen 1:1</i> <span class="he" dir="rtl" style="font-size:20px">בְּרֵאשִׁ֖ית</span>.</li></ol></div></body></html>'
    return h
def long_page():
    h=head('6. Psalm 119 (KJV)')
    secs=0
    for v in P119:
        if (v['verse']-1)%8==0: h+=f'<h2>Section {(v["verse"]-1)//8+1}</h2>'
        h+=f'<p><span class="vn">{v["verse"]}</span>{v["text"].replace(chr(10)," ")}</p>'
    return h+'</body></html>'
for n,c in [('01-hebrew',hebrew_page('he')),('02-greek',greek_page()),('03-bidi',bidi_page()),('04-interlinear',cards()),('05-footnotes-poetry',foot_page()),('06-psalm119',long_page()),('07-ruby',ruby_page())]:
    open(n+'.html','w',encoding='utf8').write(c)
