"""emit.py BOOK2.json NOTES.json FOUND.json OUT.xml [LINKS.json]: the 1908 Dark Night as ThML for `sheaf import thml-book`"""
import sys, json, re
sys.path.insert(0, __import__('os').path.dirname(__file__))
import dn_hand

B = json.load(open(sys.argv[1]))['blocks']
N = json.load(open(sys.argv[2]))
F = json.load(open(sys.argv[3]))
NOTE = '\x01'  # a note's place, then its number, then \x02

def esc(s):
    return s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')

# 1. note marks → placeholders, matched in order on each page
notes = []
for folio, marks in F.items():
    ns = N.get(folio, [])
    assert len(ns) == len(marks), folio
    for (bi, si, a, b, g, ctx), (mark, text) in zip(marks, ns):
        notes.append((bi, si, a, b, text))
by_seg = {}
for k, (bi, si, a, b, text) in enumerate(notes):
    by_seg.setdefault((bi, si), []).append((a, b, k))
for (bi, si), xs in by_seg.items():
    s, f = B[bi]['segs'][si]
    for a, b, k in sorted(xs, reverse=True):
        s = s[:a] + f'{NOTE}{k}\x02' + s[b:]
    B[bi]['segs'][si] = [s, f]

def note_xml(text):
    t = re.sub(r'^(\*\*|\*|†|‡|§|\|\||¶)\s*', '', text.strip())
    t = esc(t).replace('&lt;i&gt;', '<i>').replace('&lt;/i&gt;', '</i>').replace('&lt;sup&gt;', '<sup>').replace('&lt;/sup&gt;', '</sup>')
    t = t.replace('&lt;grc&gt;', '<span lang="grc">').replace('&lt;/grc&gt;', '</span>')
    assert '&lt;' not in t, t
    return f'<note>{t}</note>'

# 2. blocks → inline markup; leading page breaks come out before the element
def inline(segs, keep_pb=True):
    out = []
    for s, f in segs:
        if s.startswith('\x00PB:'):
            out.append(f'<pb n="{s[4:]}"/>' if keep_pb else '')
            continue
        if s == '\x00BR':
            out.append('\x03')  # a line's end, for verse
            continue
        t = esc(s)
        fl = set(f or '')
        if 's' in fl and t.strip():
            t = f'<span class="sc">{t}</span>'
        if 'i' in fl and t.strip():
            t = f'<i>{t}</i>'
        out.append(t)
    x = ''.join(out)
    x = x.replace('</i><i>', '').replace('</span><span class="sc">', '')
    return x

def tidy(x):
    # spaces after opening and before closing quotes across segments, around dashes
    x = re.sub(r'([‘“])((?:<[^>]+>)*) +', r'\1\2', x)
    x = re.sub(r' +((?:<[^>]+>)*)([’”])', r'\1\2', x)
    x = re.sub(r'— +', '—', x)
    x = re.sub(r' +—', '—', x)
    x = re.sub(r'  +', ' ', x)
    return x

def lead(x):
    """split leading page breaks off"""
    m = re.match(r'((?:<pb n="[^"]+"/>)*)(.*)$', x, re.S)
    return m.group(1), m.group(2)

def notes_in(x):
    return re.sub(NOTE + r'(\d+)\x02', lambda m: note_xml(notes[int(m.group(1))][4]), x)

# an opening quotation mark the OCR lost before a drop capital
QUOTE_AT = {238, 315, 553}
for i in QUOTE_AT:
    segs = B[i]['segs']
    k = next(k for k, (s, f) in enumerate(segs) if not s.startswith('\x00'))
    assert segs[k][0] == '', (i, segs[k])
    segs[k] = ['‘', '']

def text(i):
    return inline(B[i]['segs'])

def plain(i):
    return re.sub(r'<[^>]+>', '', inline(B[i]['segs'], keep_pb=False)).strip()

def el(tag, x):
    pb, body = lead(tidy(x))
    body = body.strip()
    return f'{pb}<{tag}>{notes_in(body)}</{tag}>'

def verse(x, italic=False):
    pb, body = lead(tidy(x))
    lines = [l.strip() for l in body.split('\x03')]
    if italic:
        lines = [l if l.startswith('<i>') else f'<i>{l}</i>' for l in lines]
    return pb + '<verse>' + ''.join(f'<l>{notes_in(l)}</l>' for l in lines) + '</verse>'

used = set()
def take(i):
    assert i not in used, i
    used.add(i)
    return text(i)

out = ['<?xml version="1.0" encoding="UTF-8"?>',
       '<ThML><ThML.head><generalInfo><description>The Dark Night of the Soul, translated by David Lewis (London: Thomas Baker, 1908)</description></generalInfo>',
       '<electronicEdInfo><published>London: Thomas Baker, 1908</published><DC><DC.Title>The Dark Night of the Soul</DC.Title><DC.Creator sub="Author" scheme="short-form">John of the Cross</DC.Creator></DC></electronicEdInfo></ThML.head>',
       '<ThML.body>']
for i in range(0, 20):
    used.add(i)  # set by hand
out.append(dn_hand.FRONT)

# Introduction (pp. v–xx)
def join(*idx):
    parts = [take(i) for i in idx]
    return ' '.join(parts)
out.append('<div1 title="Introduction" id="intro">')
out.append(el('h2', take(20)))
out.append(el('p', join(21, 22, 23)))
used.add(25)  # the p. v note's own text, set as a note
out.append(el('p', join(24, 26)))
i = 27
while i <= 46:
    if i == 41:
        out.append(el('p', join(41, 42))); i = 43; continue
    if i == 43:
        a, b = take(43), take(44)
        assert a.rstrip().endswith('dark-') and re.sub(r'^<pb n="[^"]+"/>', '', b).startswith('ness'), (a[-20:], b[:40])
        out.append(el('p', a.rstrip()[:-1] + b)); i = 45; continue
    x = take(i)
    out.append(verse(x) if B[i]['kind'] == 'verse' else el('p', x))
    i += 1
for i in (47, 48, 49):
    used.add(i)
out.append(dn_hand.SIGNATURE)
out.append('</div1>')
for i in range(50, 145):
    used.add(i)  # the contents, set by hand
out.append(dn_hand.contents())

# The poem (pp. 1–2) and the Explanation (p. 3)
out.append('<div1 title="The Dark Night of the Soul" id="poem">')
pb, t = lead(take(145))
out.append(f'{pb}<h2>{t}<br/>{take(146)}</h2>')
out.append(el('h4', take(147)))
out.append(el('h3', take(148)))
out.append(el('p', take(149)))
out.append(el('h3', take(150)))
for i in range(151, 167):
    x = take(i)
    out.append(verse(x) if B[i]['kind'] == 'verse' else el('h4', re.sub(r'</?b>', '', x)))
out.append('</div1>')
out.append('<div1 title="Explanation of the Stanzas" id="explanation">')
out.append(el('h2', take(167)))
out.append(el('p', take(168)))
out.append('</div1>')

# the books and their chapters
titles = {}
bk = None
for page, book, rows in dn_hand.CONTENTS:
    bk = book or bk
    for ch, desc, pg in rows:
        titles[(bk, ch.rstrip('.'))] = desc
SPLIT = {216: 'anger. ', 231: 'sloth. ', 282: 'soul. ', 438: 'heaven. '}
CHAP = re.compile(r'^CHAPTER [IVXL]+\.$')

def chapters(book, first, last):
    i = first
    open_ = False
    while i <= last:
        p = plain(i)
        if CHAP.match(p):
            if open_:
                out.append('</div2>')
            num = p.rstrip('.').split()[1]
            title = f'Chapter {num}. {titles[(book, "CHAPTER " + num)]}'
            out.append(f'<div2 title="{esc(title)}" id="b{book.lower()}c{num.lower()}">')
            open_ = True
            out.append(el('h3', take(i)))
            j = i + 1
            nxt = plain(j)
            if nxt == 'STANZA I.':
                i = j
                continue
            if j in SPLIT:
                x = take(j)
                k = x.index(SPLIT[j]) + len(SPLIT[j])
                out.append(el('h4', x[:k]))
                out.append(el('p', x[k:]))
                i = j + 1
                continue
            x = take(j)
            if j == 203:
                x = x + ' ' + take(204)
                j = 204
            out.append(el('h4', x))
            i = j + 1
            continue
        b = B[i]
        x = take(i)
        allital = all('i' in (f or '') for s, f in b['segs'] if not s.startswith('\x00') and s.strip())
        if b['kind'] == 'verse':
            out.append(verse(x, italic=False))
        elif b['kind'] == 'centred' and allital:
            out.append(verse(x))
        elif p in ('STANZA I.', 'END OF THE DARK NIGHT.'):
            out.append(el('h4' if p.startswith('STANZA') else 'h3', x))
        elif b['kind'] in ('centred', 'big', 'odd'):
            print('unexpected', i, b['kind'], p[:60], file=sys.stderr)
            out.append(el('p', x))
        else:
            out.append(el('p', x))
        i += 1
    if open_:
        out.append('</div2>')

out.append('<div1 title="Book I. Of the Night of Sense" id="book1">')
out.append(el('h2', take(169)))
out.append(el('h3', take(170)))
out.append(verse(take(171)))
out.append(el('p', take(172)))
chapters('I', 173, 322)
out.append('</div1>')
out.append('<div1 title="Book II. Of the Night of the Spirit" id="book2">')
out.append(el('h2', take(323)))
out.append(el('h3', take(324)))
chapters('II', 325, 582)
out.append('</div1>')
for i in range(583, len(B)):
    used.add(i)  # the index, set by hand
out.append(dn_hand.index())
out.append('</ThML.body></ThML>')
missing = [i for i in range(len(B)) if i not in used]
# the notes' Scripture references, in the KJV's numbering (refs_review.py: the Douay's names and the
# Vulgate's numbers turned into the KJV's, each read against the words the text quotes)
LINKS = json.load(open(sys.argv[5])) if len(sys.argv) > 5 else {}
OVERRIDE = {
    # the printing's verse is one before the words it quotes (the Douay's 83:3, 41:2)
    (195, 'Ps. lxxxiii. 2'): ['Ps.84.2'], (198, 'Ps. xli. 1'): ['Ps.42.1'],
    # the Vulgate numbers Job 16 and 40–41 otherwise than the Hebrew and the KJV
    (95, 'Job xvi. 13—17'): ['Job.16.12-Job.16.16'], (232, 'Job xli. 25'): ['Job.41.34'],
}
for (k, c), o in OVERRIDE.items():
    LINKS.setdefault(str(k), {})[c] = o

assert not missing, missing
x = '\n'.join(out)
# quotation marks the OCR turned, where the text runs across segments (each exactly once)
XFIX = [('say,’ When shall', 'say, ‘When shall'), ('and again,<i>’</i> Be reformed', 'and again, ‘Be reformed'),
        ('who ‘’ searcheth', 'who “searcheth'), ('reaches<pb n="xiii"/> <i>‘’</i> unto', 'reaches<pb n="xiii"/> “unto'), ('fault. ‘’ Although', 'fault. “Although'),
        ('understanding”.', 'understanding.'), ('ornaments;<i>”</i>', 'ornaments;’'), ('and “have brought', 'and ‘have brought'), ('nothing”,', 'nothing,'),
        ('<p>, “2. As a sick', '<p>2. As a sick'), ('</note>’ How narrow', '</note> ‘How narrow'),
        # specks at a line's start read as quotation marks
        ('WITH ‘GOD', 'WITH GOD'), ('right ‘we', 'right we'), ('progress, ‘exercised', 'progress, exercised'), ('become ‘strong', 'become strong'),
        ('He will ‘speak', 'He will speak'), ('its’ mouth', 'its ‘mouth'), ('sight. ‘', 'sight.”'), ('through • the', 'through the'),
        ('love *—', 'love’—'), ('Psalm, *As', 'Psalm, ‘As'), ('her/<note>', 'her,’<note>'), ('purple/<note>', 'purple.’<note>'), ('despair.. The', 'despair. The'),
        # specks after a page's last word read as a full stop
        ('only.<pb n="xx"/>', 'only<pb n="xx"/>'), ('road.<pb n="45"/>', 'road,<pb n="45"/>'), ('glows.<pb n="109"/>', 'glows,<pb n="109"/>')]
# a broken f, printed as "ot" (five times; the scans show the f's head missing)
assert x.count(' ot ') == 5, x.count(' ot ')
x = x.replace(' ot ', ' of ')
for a, b in XFIX:
    assert x.count(a) == 1, (a, x.count(a))
    x = x.replace(a, b)
assert NOTE not in x and '\x02' not in x and '\x03' not in x and '\x00' not in x
# every note placed once
assert x.count('<note>') == len(notes), (x.count('<note>'), len(notes))
def link(m, k=[-1]):
    k[0] += 1
    body = m.group(1)
    pos = 0
    for cited, refs in LINKS.get(str(k[0]), {}).items():
        i = body.find(cited, pos)
        assert i >= 0, (k[0], cited, body)
        tag = f'<scripRef osisRef="{" ".join("Bible:" + r for r in refs)}">{cited}</scripRef>'
        body = body[:i] + tag + body[i + len(cited):]
        pos = i + len(tag)
    return f'<note>{body}</note>'
x = re.sub(r'<note>(.*?)</note>', link, x, flags=re.S)
print(x.count('<scripRef'), 'references linked')
open(sys.argv[4], 'w').write(x)
print(len(notes), 'notes;', len(x), 'bytes')
