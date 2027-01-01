"""emit.py BOOK2.json NOTES.json FOUND.json OUT.xml [LINKS.json]: the 1906 Ascent of Mount Carmel as ThML
for `sheaf import thml-book`.

The contents (pp. iii–x) and the indexes (pp. 377–388) are set by hand (asc_hand.py); the rest comes from
the blocks, in order, and every block is used once or dropped by name."""
import sys, os, json, re, difflib
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import asc_hand

B = json.load(open(sys.argv[1]))['blocks']
N = json.load(open(sys.argv[2]))
F = json.load(open(sys.argv[3]))
NOTE = '\x01'  # a note's place, then its number, then \x02

HAND = {'iii', 'iv', 'v', 'vi', 'vii', 'viii', 'ix', 'x'} | {str(p) for p in range(377, 389)}
# the essay's pages are printed 1–21, like the first pages of the text; they are e1–e21 in the blocks
def page(n):
    return n[1:] if n.startswith('e') else n

def esc(s):
    return s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')

# 1. note marks → placeholders, matched in order on each page
notes = []
for folio, marks in F.items():
    if folio in HAND:
        assert not N.get(folio), folio
        continue
    ns = N.get(folio, [])
    assert len(ns) == len(marks), (folio, len(ns), len(marks))
    for (bi, si, a, b, g, ctx), (mark, text) in zip(marks, ns):
        notes.append((bi, si, a, b, text))
assert len(notes) == sum(len(v) for v in N.values()), 'notes on pages without marks'
by_seg = {}
for k, (bi, si, a, b, text) in enumerate(notes):
    by_seg.setdefault((bi, si), []).append((a, b, k))
for (bi, si), xs in by_seg.items():
    s, f = B[bi]['segs'][si]
    for a, b, k in sorted(xs, reverse=True):
        s = s[:a] + f'{NOTE}{k}\x02' + s[b:]
    B[bi]['segs'][si] = [s, f]

def note_xml(text):
    t = esc(text.strip()).replace('&lt;i&gt;', '<i>').replace('&lt;/i&gt;', '</i>')
    assert '&lt;' not in t, t
    return f'<note>{t}</note>'

# misreadings in single blocks: (block, as read, as printed), each found once in one segment
BFIX = [(373, '4 ', '‘'), (510, '• ', '‘')]
for bi, a, b in BFIX:
    segs = B[bi]['segs']
    ks = [k for k, (t, f) in enumerate(segs) if a in t]
    assert len(ks) == 1 and segs[ks[0]][0].count(a) == 1, (bi, a)
    segs[ks[0]][0] = segs[ks[0]][0].replace(a, b)

# a speck read as a stop before a chapter's first word
for bi in (1023,):
    segs = B[bi]['segs']
    k = next(k for k, (t, f) in enumerate(segs) if not t.startswith('\x00'))
    assert segs[k][0].startswith('. '), (bi, segs[k])
    segs[k][0] = segs[k][0][2:]

# italics the OCR gave words that are roman in print (a speck, or a reader's pencil mark beside them)
UNITAL = {(1137, 'is'), (1199, 'His')}
for bi, word in UNITAL:
    segs = B[bi]['segs']
    ks = [k for k, (s, f) in enumerate(segs) if s == word and 'i' in (f or '')]
    assert len(ks) == 1, (bi, word)
    segs[ks[0]] = [word, '']

# 2. blocks → inline markup
def inline(segs, keep_pb=True):
    out = []
    for s, f in segs:
        if s.startswith('\x00PB:'):
            out.append(f'<pb n="{page(s[4:])}"/>' if keep_pb else '')
            continue
        if s == '\x00BR':
            out.append('\x03')  # a line's end
            continue
        fl = set(f or '')
        # a note's mark keeps out of the styles of the word it follows
        parts = re.split('(' + NOTE + r'\d+\x02)', s)
        for k, p in enumerate(parts):
            if k % 2:
                out.append(p)
                continue
            t = esc(p)
            if 's' in fl and t.strip():
                t = f'<span class="sc">{t}</span>'
            if 'i' in fl and t.strip():
                t = f'<i>{t}</i>'
            out.append(t)
    x = ''.join(out)
    x = x.replace('</i><i>', '').replace('</span><span class="sc">', '')
    x = re.sub(r'</i>( +)<i>', r'\1', x)
    x = re.sub(r'</span>( +)<span class="sc">', r'\1', x)
    return x

def tidy(x):
    x = re.sub(r'([‘“])((?:<[^>]+>)*) +', r'\1\2', x)
    x = re.sub(r' +((?:<[^>]+>)*)([’”])', r'\1\2', x)
    x = re.sub(r'— +', '—', x)
    x = re.sub(r' +—', '—', x)
    x = re.sub(r'  +', ' ', x)
    return x

def lead(x):
    m = re.match(r'((?:<pb n="[^"]+"/>)*)(.*)$', x, re.S)
    return m.group(1), m.group(2)

def notes_in(x):
    return re.sub(NOTE + r'(\d+)\x02', lambda m: note_xml(notes[int(m.group(1))][4]), x)

def plain(i):
    return re.sub(r'<[^>]+>', '', inline(B[i]['segs'], keep_pb=False)).replace('\x03', ' ').strip()

def norm(s):
    return re.sub(r'[^a-z0-9]', '', s.lower())

def striptags(s):
    return re.sub(r'<[^>]+>', '', s)

def cut_at(got, l, L):
    """where in l, a line of markup, the letters of got and l reach L; then the next space"""
    n = len(norm(striptags(got)))
    intag = False
    for k, c in enumerate(l):
        if c == '<':
            intag = True
        elif c == '>':
            intag = False
        elif not intag and norm(c):
            n += 1
            if n >= L:
                # the chapter's text begins after a stop, with a capital
                m = re.compile(r'[.;:]\s+(?:<[^>]+>)*[‘“]?(?:<[^>]+>)*[A-Z]').search(l, k)
                return m.start() + 1 if m else None
    return None

used = set()
def take(i):
    assert i not in used, i
    used.add(i)
    return inline(B[i]['segs'])

def el(tag, x):
    pb, body = lead(tidy(x))
    body = body.replace('\x03', ' ').strip()
    body = re.sub(r'  +', ' ', body)
    return f'{pb}<{tag}>{notes_in(body)}</{tag}>'

def lines_of(x):
    """a block's text split at its line ends, page breaks kept in front"""
    pb, body = lead(tidy(x))
    return pb, [l.strip() for l in body.split('\x03') if l.strip()]

def verse(lines, italic=False, pb=''):
    if italic:
        lines = [re.sub(r'</?i>', '', l) for l in lines]
        lines = [f'<i>{l}</i>' for l in lines]
    return pb + '<verse>' + ''.join(f'<l>{notes_in(l)}</l>' for l in lines) + '</verse>'

def sc_first(x):
    """a chapter's first word in small capitals, as printed; words the OCR read in capitals are the
    small capitals' whole run (‘O HAPPY lot!’)"""
    pb, body = lead(x)
    m = re.match(r'^([‘“]?)(?:<i>)?<span class="sc">([^<]*)</span>(?:</i>)?', body)
    if m:
        # flagged by the OCR: its capitals are the small capitals' own letters (italic only by mistake)
        w = m.group(2)
        if w.isupper():
            ws = w.split()
            w = ' '.join([ws[0][0] + ws[0][1:].lower()] + [v if v == 'I' else v.lower() for v in ws[1:]])
        return f'{pb}{m.group(1)}<span class="sc">{w}</span>{body[m.end():]}'
    m = re.match(r'([‘“]?)((?:[A-Z]+\b[,.]? ?)+)(?=[a-z ]|$)(.*)$', body, re.S)
    if m and len(m.group(2).strip()) > 1:
        caps, rest = m.group(2), m.group(3)
        tail = caps[len(caps.rstrip()):]
        words = caps.split()
        words = [w[0] + w[1:].lower() if k == 0 or w not in ('O', 'I') else w for k, w in enumerate(words)]
        words = [w if k == 0 else w.lower() if w not in ('I',) else w for k, w in enumerate(words)]
        return f'{pb}{m.group(1)}<span class="sc">{" ".join(words)}</span>{tail}{rest}'
    m = re.match(r'([‘“]?)([A-Za-z]+)(.*)$', body, re.S)
    assert m, body[:40]
    return f'{pb}{m.group(1)}<span class="sc">{m.group(2)}</span>{m.group(3)}'

out = ['<?xml version="1.0" encoding="UTF-8"?>',
       '<ThML><ThML.head><generalInfo><description>The Ascent of Mount Carmel, translated by David Lewis, with corrections and a prefatory essay by Benedict Zimmerman (London: Thomas Baker, 1906)</description></generalInfo>',
       '<electronicEdInfo><published>London: Thomas Baker, 1906</published><DC><DC.Title>The Ascent of Mount Carmel</DC.Title><DC.Creator sub="Author" scheme="short-form">John of the Cross</DC.Creator></DC></electronicEdInfo></ThML.head>',
       '<ThML.body>']
out.append(asc_hand.FRONT)

# the contents (blocks 0–256, pp. iii–x), set by hand
for i in range(0, 257):
    assert B[i]['folio'] in HAND, (i, B[i]['folio'])
    used.add(i)
out.append(asc_hand.contents())

# the prefatory essay (pp. 1–21 of its own)
out.append('<div1 title="The Development of Mysticism in the Carmelite Order" id="essay">')
pb, _ = lead(take(257))
for i in (258, 259, 260):
    take(i)
out.append(f'{pb}<h2>THE<br/>DEVELOPMENT OF MYSTICISM<br/>IN THE<br/>CARMELITE ORDER.</h2>')
# the essay's argument, one paragraph set in short lines
out.append(el('p', ' '.join(take(i) for i in range(261, 273))))
i = 273
while i <= 316:
    if i == 293:
        # the stanzas on p. 12, two of five lines
        ls = []
        for j in range(293, 300):
            pb, l = lines_of(take(j))
            ls += l
        assert len(ls) == 10, ls
        out.append(verse(ls[:5], italic=True) + verse(ls[5:], italic=True))
        i = 300
        continue
    x = take(i)
    out.append(el('p', sc_first(x) if i == 273 else x))
    i += 1
for i in range(317, 322):
    used.add(i)  # the signature, set by hand
out.append(asc_hand.SIGNATURE)
out.append('</div1>')

# the title, the argument and the stanzas (pp. 1–2)
out.append('<div1 title="The Ascent of Mount Carmel" id="argument">')
pb, _ = lead(take(322))
take(323)
out.append(f'{pb}<h2>THE<br/>ASCENT OF MOUNT CARMEL</h2>')
out.append(el('h3', take(324)))
out.append(el('p', take(325)))
out.append(el('h4', take(326)))
pb, ls = lines_of(take(327))
assert len(ls) == 10, ls
out.append(pb + '<h4>I</h4>' + verse(ls[:5]))
out.append('<h4>II</h4>' + verse(ls[5:]))
# the numeral III and the first word of its first line read as one block
x = take(328)
pb, t = lead(x)
assert t == 'III In', t
pb2, ls = lines_of(take(329))
out.append(pb + '<h4>III</h4>' + verse(['In ' + ls[0]] + ls[1:]))
for i in range(330, 340, 2):
    n = plain(i).upper()
    assert n in ('IV', 'V', 'VI', 'VII', 'VIII'), n
    pb, _ = lead(take(i))
    pb2, ls = lines_of(take(i + 1))
    assert len(ls) == 5, ls
    out.append(pb + f'<h4>{n}</h4>' + verse(ls))
out.append('</div1>')

# the books and their chapters
TITLES = asc_hand.titles()
CHAP = re.compile(r'^CHAPTER ([IVXL]+)\.\s*(.*)$')
STANZA = re.compile(r'^STANZA [IV]+\.$')
# blocks left out: a speck read as a block, and note lines the OCR took as text (their notes are in notes.json)
DROP = {349: '- #', 996: '‘Book ii. ch. vi.'}
for i, t in DROP.items():
    assert plain(i) == t, (i, plain(i))
# paragraphs the page broke where the next part begins with a capital (the printed text runs on)
JOIN = {577: '‘If ', 987: '', 1199: '', 1200: ''}
# verses in running text: italic lines set apart (the stanza's lines before each explanation)
def italic_block(i):
    segs = [(s, f) for s, f in B[i]['segs'] if not s.startswith('\x00') and s.strip()]
    return bool(segs) and all('i' in (f or '') for s, f in segs)

def is_empty(i):
    return not plain(i)

def chapters(book, first, last, first_par=False):
    i = first
    para = None  # the paragraph being built, joined across blocks
    opened = False

    def flush():
        nonlocal para
        if para is not None:
            out.append(el('p', para))
            para = None

    while i <= last:
        if i in DROP or is_empty(i):
            used.add(i)
            i += 1
            continue
        p = plain(i)
        m = CHAP.match(p)
        if m:
            flush()
            if opened:
                out.append('</div2>')
            n, rest = m.group(1), m.group(2)
            desc = TITLES[(book, n)]
            title = f'Chapter {n}. {desc}'
            out.append(f'<div2 title="{esc(title)}" id="b{book.lower()}c{n.lower()}">')
            opened = True
            pb, _ = lead(take(i))
            # the chapter's summary: its blocks, until they make up what the contents print (the printed
            # summary may differ by a word); a stanza's line may follow in the summary's last block
            got, lines, carry = rest, [], None
            j = i + 1
            L = len(norm(desc))
            if STANZA.match(plain(j)):
                got = desc  # the stanza is the chapter's heading
            def more(j):
                # a summary's last line may stand alone, beginning in lower case
                t = plain(j)
                return t[:1].islower() and len(norm(got + t)) <= L + 5
            while carry is None and (len(norm(got)) < 0.85 * L or more(j)):
                pb2, ls = lines_of(take(j))
                j += 1
                for l in ls:
                    if carry is not None:
                        carry += ' ' + l
                    elif len(norm(got)) >= L - 2:
                        lines.append(l)
                    elif len(norm(striptags(got + ' ' + l))) > L + 3:
                        # the summary's end and the chapter's first words read as one line
                        cut = cut_at(got, l, L)
                        if cut is None:  # the printed summary is longer than the contents'
                            got = (got + ' ' + l).strip()
                            continue
                        got = (got + ' ' + l[:cut]).strip()
                        rest_ = l[cut:].strip()
                        m2 = re.match(r'^([.,;:]+) *', rest_)
                        if m2:
                            got += m2.group(1)
                            rest_ = rest_[m2.end():]
                        carry = pb2 + rest_
                        print(f'split summary {book}.{n}: {got[-30:]!r} | {rest_[:30]!r}', file=sys.stderr)
                    else:
                        got = (got + ' ' + l).strip()
            r = difflib.SequenceMatcher(None, norm(got), norm(desc)).ratio()
            if r < 0.93:
                print(f'summary {book}.{n} ({r:.2f}): {got!r}\n   contents: {desc!r}', file=sys.stderr)
            got = re.sub(r'(\w)- (\w)', r'\1\2', got)
            out.append(f'{pb}<h3>CHAPTER {n}.</h3>')
            if got is not desc:
                out.append(f'<h4>{esc(got)}</h4>')
            if lines:  # a stanza's line printed with the summary
                out.append(verse(lines, italic=True))
            first_par = True
            i = j
            if carry is not None:
                para = sc_first(carry)
                first_par = False
            continue
        if STANZA.match(p):
            flush()
            out.append(el('h4', take(i)))
            i += 1
            continue
        if italic_block(i) and B[i]['kind'] in ('odd', 'centred', 'verse'):
            flush()
            pb, ls = '', []
            while i <= last and italic_block(i) and B[i]['kind'] in ('odd', 'centred', 'verse'):
                pb_, l = lines_of(take(i))
                pb = pb or pb_
                ls += l
                i += 1
            out.append(verse(ls, italic=True, pb=pb))
            continue
        x = take(i)
        pb, body = lead(x)
        starts_low = bool(re.match(r'^(?:<[^>]+>)*[a-z]', body)) and not re.match(r'^(?:<[^>]+>)*[ivx]+\. ', body)
        if para is not None and (starts_low or i in JOIN):
            prev = para.rstrip()
            ins = JOIN.get(i, '')
            if prev.endswith('-') and not ins and re.match(r'^(?:<[^>]+>)*[a-z]', body):
                para = prev[:-1] + pb + body
            else:
                para = prev + ' ' + pb + ins + body
            i += 1
            continue
        if starts_low:
            print('lowercase start with nothing before it', i, body[:40], file=sys.stderr)
        flush()
        if B[i]['kind'] in ('centred', 'big') and not first_par and i not in (482,):  # 482: a maxim, set as a paragraph
            print('centred block', i, p[:60], file=sys.stderr)
        para = sc_first(x) if first_par else x
        first_par = False
        i += 1
    flush()
    if opened:
        out.append('</div2>')

# the prologue (pp. 3–8)
out.append('<div1 title="Prologue" id="prologue">')
out.append(el('h2', take(340)))
chapters('', 341, 353, first_par=True)
out.append('</div1>')

def book_head(n, a, b, c=None):
    pb, _ = lead(take(a))
    desc = ' '.join(lead(tidy(take(k)))[1].replace('\x03', ' ') for k in ([b, c] if c else [b]))
    desc = re.sub(r'  +', ' ', desc).strip()
    out.append(f'{pb}<h2>BOOK {n}.</h2>')
    out.append(f'<h3>{esc(desc) if "<" not in desc else desc}</h3>')

out.append('<div1 title="Book I. The Dark Night of Sense" id="book1">')
book_head('I', 354, 355, 356)
chapters('I', 357, 511)
out.append('</div1>')
out.append('<div1 title="Book II. The Night of the Spirit: Faith" id="book2">')
book_head('II', 512, 513, 514)
chapters('II', 515, 902)
out.append('</div1>')
out.append('<div1 title="Book III. The Night of the Memory and the Will" id="book3">')
book_head('III', 903, 904, 905)
out.append(el('h3', take(906)))
out.append(el('p', sc_first(take(907))))
chapters('III', 908, 1261)
out.append(el('p', take(1262)))  # THE END
out.append('</div1>')
for i in range(1263, len(B)):
    assert B[i]['folio'] in HAND, (i, B[i]['folio'])
    used.add(i)
out.append(asc_hand.scripture_index())
out.append(asc_hand.matter_index())
out.append('</ThML.body></ThML>')
missing = [i for i in range(len(B)) if i not in used]
assert not missing, missing

x = '\n'.join(out)
# a page break repeated before the next block on the same page says nothing
x = re.sub(r'(<pb n="([^"]+)"/>)((?:(?!<pb )[\s\S])*?)<pb n="\2"/>', r'\1\3', x)
while True:
    y = re.sub(r'(<pb n="([^"]+)"/>)((?:(?!<pb )[\s\S])*?)<pb n="\2"/>', r'\1\3', x)
    if y == x:
        break
    x = y
# fixes in the running text, each found exactly once
XFIX = [
    # the essay
    ('this* wonderful', 'this wonderful'), ('Cardinal Wise man', 'Cardinal Wiseman'), ('Ascent ‘and the Obscure Night.’', '‘Ascent’ and the ‘Obscure Night.’'),
    # specks and broken letters
    ('<p><i>8. €</i> The second night,’', '<p>3. ‘The second night,’'), ('grace. • Of this', 'grace. Of this'), ('it ^as to travel', 'it has to travel'),
    ('outward^ palpable', 'outward, palpable'), ('f^om this', 'from this'), ('re¬ member', 'remember'), ('anything •bout', 'anything about'),
    ('must not *so use', 'must not so use'), ('</note> <i>£</i> Abraham', '</note> Abraham'), ('</note><i>%</i> But', '</note> But'),
    # specks read as hyphens at a line's end, and a dash printed short (p. 122)
    ('Imprison- ment', 'Imprisonment'), ('beginning- chose', 'beginning chose'), ('the- spirit', 'the spirit'), ('prayer- like', 'prayer—like'),
    ('will be- its', 'will be its'), ('regard to- moral', 'regard to moral'), ('image- is regarded', 'image is regarded'),
    # words the OCR lost under a reader's pencil marks (pp. 137, 166, 177, 283)
    ('or image. God is not', 'or image. As God is not'), ('<span class="sc">It</span> necessary for me', '<span class="sc">It</span> is necessary for me'),
    ('illustration: devil knows', 'illustration: The devil knows'), ('nothing to be afraid</p>', 'nothing to be afraid of.</p>'),
    # the first words of a note's line, read as text (p. 186)
    ('neither *St.<pb n="187"/> did', 'neither<pb n="187"/> did'),
    # a paragraph's number read at the end of the line above (p. 370)
    ('may be. 5.</p>\n<p>As to vocal', 'may be.</p>\n<p>5. As to vocal'),
]
# a broken f, printed as "ot" (23 times; the scans show the f's head missing, as in the 1908 Dark Night)
assert x.count(' ot ') == 23, x.count(' ot ')
x = x.replace(' ot ', ' of ')
# the essay's dates of death, marked with a dagger the OCR read as + (14 times)
assert x.count('(+ ') == 14, x.count('(+ ')
x = x.replace('(+ ', '(† ')
for a, b in XFIX:
    assert x.count(a) == 1, (a, x.count(a))
    x = x.replace(a, b)
# no space before a note's mark, a semicolon or a colon (the essay's OCR kept the printer's thin spaces)
x = re.sub(r' +<note>', '<note>', x)
x = re.sub(r'(\w|’|\)) +([;:])', r'\1\2', x)
# ellipses as printed, spaced: ' . . . ', and '. . . .' after a sentence's stop
x = re.sub(r'(?<=[^.\s])\.\.\.\.(?!\.)', '. . . .', x)
x = re.sub(r'(?<=[^.\s]) ?\.\.\.(?!\.) ?', ' . . . ', x)
_t = re.sub(r'<[^>]+>', '', re.sub(r'<note>.*?</note>', '', x, flags=re.S))
assert '..' not in _t, re.findall(r'.{20}\.\..{20}', _t)[:5]
# italics the OCR gave short runs of roman type (a speck or a reader's mark beside them, checked against the
# page images); the italics the printing has are kept
KEEP_I = {'Ignea sagitta,', 'Summa', 'Life,', 'Pater Noster,', 'Pater Noster.', 'gratis date,', 'gratis datæ,', 'gratis date',
          'e.g.,', '(ca.', 'O happy lot!', 'O, happy lot!', 'b.', 'Mount Carmel', 'Pater'}
x = x.replace('<i>Mount Carmel’</i>', '<i>Mount Carmel</i>’').replace('<i>Pater</i> Noster—', '<i>Pater Noster</i>—')
def unital(part):
    def f(m):
        return m.group(0) if m.group(1) in KEEP_I else m.group(1)
    return re.sub(r'(?<!<l>)<i>([^<]{1,14})</i>', f, part)
x = ''.join(p if p.startswith('<note>') else unital(p) for p in re.split(r'(<note>.*?</note>)', x, flags=re.S))
# opening quotation marks the OCR lost or turned (quotes.tsv: as read, then as printed)
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'quotes.tsv'), encoding='utf-8') as f:
    for line in f:
        if line.startswith('#') or not line.strip():
            continue
        a, b = line.rstrip('\n').split('\t')
        assert x.count(a) == 1, ('quotes.tsv', a, x.count(a))
        x = x.replace(a, b)
assert NOTE not in x and '\x02' not in x and '\x03' not in x and '\x00' not in x
assert x.count('<note>') == len(notes), (x.count('<note>'), len(notes))
LINKS = json.load(open(sys.argv[5])) if len(sys.argv) > 5 else {}
OVERRIDE = {
    # this translation numbers the second half of the Vulgate's Psalms 9 and 113 from 1, as the Hebrew's 10 and 115
    (33, 'Ps. cxiii. 8'): ['Ps.115.8'], (206, 'Ib. ix. 17'): ['Ps.10.17'],
    # the Vulgate numbers Job 40 otherwise than the Hebrew and the KJV
    (148, 'xl. 1'): ['Job.40.6'], (401, 'Job xl. 16'): ['Job.40.21'],
    (310, 'Ps. lxxxv. 8'): ['Ps.86.8'],
}
for (k, c), o in OVERRIDE.items():
    if LINKS:
        assert c in LINKS.get(str(k), {}) or k == 310, (k, c)
        LINKS.setdefault(str(k), {})[c] = o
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
