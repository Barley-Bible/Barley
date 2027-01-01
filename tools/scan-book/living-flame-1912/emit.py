"""emit.py BOOK2.json NOTES.json FOUND.json OUT.xml [LINKS.json]: the 1912 Living Flame of Love (1919 reprint)
as ThML for `sheaf import thml-book`.

The front matter, the contents and the indexes are set by hand (lf_hand.py), and so are the poems
(poems.txt, read from the page images with the checked words; po_check.py compares them). The rest comes
from the blocks, in order: every block is used once or dropped by name."""
import sys, os, json, re
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import lf_hand

B = json.load(open(sys.argv[1]))['blocks']
N = json.load(open(sys.argv[2]))
F = json.load(open(sys.argv[3]))
NOTE = '\x01'  # a note's place, then its number, then \x02

ROMAN_FRONT = ['iii', 'iv', 'v', 'vi', 'vii', 'viii']
POEM_PAGES = {str(p) for p in range(251, 311)}
HAND = set(ROMAN_FRONT) | {str(p) for p in range(311, 318)} | POEM_PAGES


def esc(s):
    return s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


# 1. note marks → placeholders, matched in order on each page (the poems' notes are placed from poems.txt)
notes = []
for folio, marks in F.items():
    if folio in HAND:
        assert folio in POEM_PAGES or not N.get(folio), folio
        continue
    ns = N.get(folio, [])
    assert len(ns) == len(marks), (folio, len(ns), len(marks))
    for (bi, si, a, b, g, ctx), (mark, text) in zip(marks, ns):
        notes.append((bi, si, a, b, text))
poem_notes = {p: N[p] for p in POEM_PAGES if N.get(p)}
assert len(notes) + sum(len(v) for v in poem_notes.values()) == sum(len(v) for v in N.values()), 'notes on pages without marks'
by_seg = {}
for k, (bi, si, a, b, text) in enumerate(notes):
    by_seg.setdefault((bi, si), []).append((a, b, k))
for (bi, si), xs in by_seg.items():
    s, f = B[bi]['segs'][si]
    for a, b, k in sorted(xs, reverse=True):
        s = s[:a] + f'{NOTE}{k}\x02' + s[b:]
    B[bi]['segs'][si] = [s, f]


def note_xml(text):
    t = esc(text.strip())
    for a, b in (('&lt;i&gt;', '<i>'), ('&lt;/i&gt;', '</i>'), ('&lt;span class="sc"&gt;', '<span class="sc">'),
                 ('&lt;/span&gt;', '</span>')):
        t = t.replace(a, b)
    assert '&lt;' not in t, t
    return f'<note>{t}</note>'


# misreadings in single blocks: (block, as read, as printed), each found once in one segment
BFIX = [
    (153, 'That woundest tenderly.’', '‘That woundest tenderly.’'),
    (177, 'Break the web of this sweet encounter.’', '‘Break the web of this sweet encounter.’'),
]
for bi, a, b in BFIX:
    segs = B[bi]['segs']
    ks = [k for k, (t, f) in enumerate(segs) if a in t]
    assert len(ks) == 1 and segs[ks[0]][0].count(a) == 1, (bi, a, [t for t, f in segs])
    segs[ks[0]][0] = segs[ks[0]][0].replace(a, b)


# 2. blocks → inline markup
def inline(segs, keep_pb=True):
    out = []
    for s, f in segs:
        if s.startswith('\x00PB:'):
            out.append(f'<pb n="{s[4:]}"/>' if keep_pb else '')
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
    """a block's text without markup or note marks"""
    x = re.sub(NOTE + r'\d+\x02', '', inline(B[i]['segs'], keep_pb=False))
    return re.sub(r'<[^>]+>', '', x).replace('\x03', ' ').strip()


used = set()


def take(i):
    assert i not in used, i
    used.add(i)
    return inline(B[i]['segs'])


def drop(i, text):
    assert plain(i) == text, (i, plain(i))
    take(i)


def el(tag, x):
    pb, body = lead(tidy(x))
    body = body.replace('\x03', ' ').strip()
    body = re.sub(r'  +', ' ', body)
    return f'{pb}<{tag}>{notes_in(body)}</{tag}>'


def lines_of(x):
    """a block's text split at its line ends, page breaks kept in front"""
    pb, body = lead(tidy(x))
    return pb, [l.strip() for l in body.split('\x03') if l.strip()]


def verse(lines, pb=''):
    return pb + '<verse>' + ''.join(f'<l>{notes_in(l)}</l>' for l in lines) + '</verse>'


def sc_first(x):
    """a part's first word in small capitals, as printed (the OCR read them as capitals)"""
    pb, body = lead(x)
    m = re.match(r'^([‘“]?)(?:<i>)?<span class="sc">([^<]*)</span>(?:</i>)?', body)
    if m:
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
        words = [w[0] + w[1:].lower() if k == 0 else (w if w in ('I', 'O') else w.lower()) for k, w in enumerate(words)]
        return f'{pb}{m.group(1)}<span class="sc">{" ".join(words)}</span>{tail}{rest}'
    return x


SMALL = {'a', 'an', 'and', 'as', 'at', 'by', 'de', 'en', 'for', 'from', 'in', 'its', 'of', 'on', 'or', 'the', 'to',
         'with', 'y', 'el', 'mi', 'la'}


def title_case(s):
    """a heading printed in capitals, for the contents"""
    ws = s.lower().split()
    out = []
    for k, w in enumerate(ws):
        if k and w in SMALL:
            out.append(w)
        else:
            out.append(w[0].upper() + w[1:] if w[0].isalpha() else w[0] + w[1].upper() + w[2:])
    return ' '.join(out).replace('St. john', 'St. John')


def is_empty(i):
    return not plain(i)


def starts_low(body):
    return bool(re.match(r'^(?:<[^>]+>)*[a-z]', body))


class Prose:
    """paragraphs built across blocks: a block beginning in lower case goes on with the paragraph before it"""

    def __init__(self):
        self.para = None
        self.first = False  # the next paragraph's first word is in small capitals

    def flush(self):
        if self.para is not None:
            out.append(el('p', self.para))
            self.para = None

    def add(self, i, join=False):
        x = take(i)
        pb, body = lead(x)
        if self.para is not None and (starts_low(body) or join):
            prev = self.para.rstrip()
            if prev.endswith('-') and starts_low(body):
                self.para = prev[:-1] + pb + body
            else:
                self.para = prev + ' ' + pb + body
            return
        if starts_low(body):
            print('lowercase start with nothing before it', i, body[:40], file=sys.stderr)
        self.flush()
        self.para = sc_first(x) if self.first else x
        self.first = False


out = ['<?xml version="1.0" encoding="UTF-8"?>',
       '<ThML><ThML.head><generalInfo><description>The Living Flame of Love, with his Letters, Poems, and Minor Writings, translated by David Lewis, with an essay by Cardinal Wiseman and additions and an introduction by Benedict Zimmerman (London: Thomas Baker, 1912; reprinted 1919)</description></generalInfo>',
       '<electronicEdInfo><published>London: Thomas Baker, 1912 (reprinted 1919)</published><DC><DC.Title>The Living Flame of Love</DC.Title><DC.Creator sub="Author" scheme="short-form">John of the Cross</DC.Creator></DC></electronicEdInfo></ThML.head>',
       '<ThML.body>']
out.append(lf_hand.FRONT)

# the front matter and the contents (pp. iii–viii), set by hand
i = 0
while B[i]['folio'] in ROMAN_FRONT:
    used.add(i)
    i += 1
assert i == 27, i
out.append(lf_hand.contents())

# the essay (pp. ix–xlii)
out.append('<div1 title="An Essay on St. John of the Cross, by Cardinal Wiseman" id="essay">')
pb, _ = lead(take(27))
take(28)
take(29)
out.append(f'{pb}<h2>AN ESSAY ON ST. JOHN OF THE CROSS</h2>')
out.append('<h3>WRITTEN BY HIS EMINENCE CARDINAL WISEMAN<br/>AS A PREFACE TO THE FIRST ENGLISH EDITION</h3>')
pr = Prose()
pr.first = True
for i in range(30, 110):
    pr.add(i)
pr.flush()
# the place and date, and the note the essay's pages carry without a mark
out.append(el('p', take(110) + '\x03' + take(111)).replace(',</span> ', ',</span><br/>'))
out.append('<p>⁂ The first edition was in two volumes, but this is in four; hence the words placed in square brackets.</p>')
out.append('</div1>')

# the introduction (pp. xliii–lv)
out.append('<div1 title="Introduction, by Rev. Benedict Zimmerman" id="introduction">')
out.append(el('h2', take(112)))
pr = Prose()
pr.first = True
drop(115, 'xliii')  # the page's number, read as a line
for i in (113, 114, 116, 117, 118, 119, 120, 121, 122, 123, 124):
    pr.add(i)
pr.flush()
sig = [lines_of(take(i)) for i in (125, 126, 127)]
out.append('<p>' + '<br/>'.join(notes_in(l) for pb, ls in sig for l in ls) + '</p>')
pr = Prose()
pr.add(128)
pr.flush()
out.append(el('p', take(129)))
out.append('</div1>')

# the Living Flame (pp. 1–130)
out.append('<div1 title="The Living Flame of Love" id="flame">')
out.append(el('h2', take(130)))
out.append('<div2 title="Prologue" id="prologue">')
out.append(el('h3', take(131)))
pr = Prose()
pr.first = True
for i in range(132, 136):
    pr.add(i)
pr.flush()
out.append('</div2>')
# the four stanzas (pp. 3–4): the numerals, then each stanza's lines
out.append('<div2 title="Stanzas" id="stanzas">')
out.append(el('h3', take(136)))
for n, (a, b) in zip(('I', 'II', 'III', 'IV'), ((137, 138), (None, 139), (140, 141), (142, 143))):
    pb = ''
    if a is not None:
        assert plain(a).upper().replace('IN', 'III') == n, (a, plain(a))
        pb, _ = lead(take(a))
    pb2, ls = lines_of(take(b))
    assert len(ls) == 6, (b, ls)
    out.append(pb + pb2 + f'<h4>{n}</h4>' + verse(ls))
out.append('</div2>')
print('stanzas done', file=sys.stderr)

STANZA = re.compile(r'^STANZA ([IV]+)$')
LEMMA = re.compile(r'^‘.*’$')


def stanza_part(first, last, n, head_blocks):
    """a stanza and its explanation: the stanza's lines, 'Explanation', then paragraphs under its lines"""
    out.append(f'<div2 title="Stanza {n}" id="stanza{n.lower()}">')
    i = first
    for h in head_blocks:
        p = plain(h)
        if B[h]['kind'] == 'verse':
            pb, ls = lines_of(take(h))
            out.append(verse([re.sub(r'</?i>', '', l) for l in ls], pb))
        else:
            out.append(el('h3' if STANZA.match(p) or 'FIRST STANZA' in p else 'h4', take(h)))
        i = h + 1
    pr = Prose()
    pr.first = True
    while i <= last:
        p = plain(i)
        if B[i]['kind'] == 'centred' and LEMMA.match(p.replace('\x03', ' ')):
            pr.flush()
            out.append(el('h4', take(i).replace('\x03', ' ')))
            i += 1
            continue
        if B[i]['kind'] in ('centred',) :
            print('centred block', i, p[:60], file=sys.stderr)
        pr.add(i)
        i += 1
    pr.flush()
    out.append('</div2>')


stanza_part(144, 190, 'I', [144])
stanza_part(191, 247, 'II', [191, 192, 193])
stanza_part(248, 361, 'III', [248, 249, 250])
stanza_part(362, 388, 'IV', [362, 363, 364])
out.append('</div1>')

# instructions and precautions (pp. 131–142)
out.append('<div1 title="Instructions and Precautions" id="precautions">')
pb, _ = lead(take(389))  # the half-title, p. 131
pb2, _ = lead(take(390))
out.append(f'{pb}{pb2}<h2>INSTRUCTIONS AND PRECAUTIONS</h2>')
GROUP = {391: (391, 392, 393), 408: (408, 409), 419: (419, 420, 421)}
pr = Prose()
i = 391
while i <= 426:
    if i in GROUP:
        pr.flush()
        ls, pb = [], ''
        for j in GROUP[i]:
            pbj, l = lines_of(take(j))
            pb = pb or pbj
            ls += l
        if ls[-1] == 'FIRST PRECAUTION':  # the group's heading and the first precaution read as one block
            ls, last = ls[:-1], ls[-1]
        else:
            last = None
        out.append(pb + '<h3>' + ' '.join(ls) + '</h3>')
        if last:
            out.append(f'<h4>{last}</h4>')
        pr.first = i == 391
        i = GROUP[i][-1] + 1
        continue
    p = plain(i)
    if re.match(r'^(FIRST|SECOND|THIRD) PRECAUTION$', p):
        pr.flush()
        out.append(el('h4', take(i)))
        i += 1
        continue
    pr.add(i)
    i += 1
pr.flush()
out.append('</div1>')
print('precautions done', file=sys.stderr)


# the letters (pp. 143–181)
out.append('<div1 title="Letters" id="letters">')
pb, _ = lead(take(427))  # the half-title, p. 143
out.append(pb + el('h2', take(428)))
LETTER = re.compile(r'^LETTER ([IVXL]+)\*?$')
SIGN = re.compile(r'^F[Rr]\. JOHN OF THE CROSS\.$')
# words the address's line ends divide (the OCR lost the hyphens)
JOINS = {('CARMEL', 'ITE'): 'CARMELITE', ('BARE', 'FOOTED'): 'BAREFOOTED', ('RELI', 'GIOUS'): 'RELIGIOUS'}
joins_used = set()


def is_caps(l):
    t = re.sub(r'<[^>]+>|' + NOTE + r'\d+\x02', '', l)
    return bool(re.search('[A-Z]', t)) and t == t.upper()


def is_ital(l):
    t = re.sub(NOTE + r'\d+\x02', '', l).strip()
    return t.startswith('<i>') and t.endswith('</i>') and not re.sub(r'<i>.*?</i>', '', t).strip(' ‘’.,')


def caps_text(l):
    return re.sub(r'</?span[^>]*>', '', l)


def letter(first, last):
    n = LETTER.match(plain(first)).group(1)
    out.append(f'<div2 title="Letter {n}" id="letter{n.lower()}">')
    out.append(el('h3', take(first)))
    # the heading: the address in capitals, the summary in italics, then JESUS
    addr, summ, pb0 = [], [], ''
    i = first + 1
    body_start = None
    while True:
        pbi, ls = lines_of(inline(B[i]['segs']))
        pb0 = pb0 or pbi
        rest = []
        for k, l in enumerate(ls):
            if rest:
                rest.append(l)
            elif re.sub(r'<[^>]+>', '', l) in ('JESUS', 'JESUS, MARY'):
                summ.append(None)  # JESUS ends the heading
                rest = ls[k + 1:]
                break
            elif is_ital(l):
                summ.append(l)
            elif is_caps(l) and not summ:
                addr.append(caps_text(l))
            else:
                rest = ls[k:]
                break
        if rest and rest == ls:  # the body begins with this block
            body_start = i
            break
        used.add(i)
        if rest or (summ and summ[-1] is None):
            assert not rest, (i, rest)  # the heading ends with its block
            body_start = i + 1
            break
        i += 1
    jesus = bool(summ) and summ[-1] is None
    summ = [l for l in summ if l is not None]
    # the address, its divided words joined
    a = addr[0] if addr else ''
    for l in addr[1:]:
        w1, w2 = a.split()[-1], l.split()[0]
        key = (re.sub(r'\W', '', w1), re.sub(r'\W', '', w2))
        if key in JOINS:
            joins_used.add(key)
            a = a[:len(a) - len(w1)] + w1 + l
        else:
            a = a + ' ' + l
    if a:
        out.append(f'{pb0}<h4>{notes_in(tidy(a))}</h4>')
        pb0 = ''
    if summ:
        t = ' '.join(re.sub(r'</?i>', '', l) for l in summ)
        t = re.sub(r'^‘(?!.*’)', '', t)  # a speck read as a quotation mark
        out.append(f'{pb0}<p><i>{notes_in(tidy(t))}</i></p>')
        pb0 = ''
    if jesus:
        out.append(f'{pb0}<p>JESUS</p>' if 'MARY' not in plain(body_start - 1) else f'{pb0}<p>JESUS, MARY</p>')
        pb0 = ''
    if pb0:
        out.append(pb0)
    # the body, the closing lines, the signature, the place and date, and any note in brackets after them
    sig = next(j for j in range(body_start, last + 1) if SIGN.match(plain(j)))
    close = sig
    while B[close - 1]['kind'] in ('centred', 'odd') and len(plain(close - 1)) < 40:
        close -= 1
    pr = Prose()
    for j in range(body_start, close):
        pr.add(j)
    pr.flush()
    for j in range(close, sig):
        out.append(el('p', take(j)))
    out.append(el('p', sc_sig(take(sig))))
    pr = Prose()
    for j in range(sig + 1, last + 1):
        pr.add(j)
    pr.flush()
    out.append('</div2>')


def sc_sig(x):
    return x.replace('<span class="sc">JOHN OF THE CROSS.</span>', '<span class="sc">John of the Cross.</span>')


starts = [i for i in range(429, 602) if LETTER.match(plain(i))]
assert len(starts) == 18, starts
for a, b in zip(starts, starts[1:] + [602]):
    letter(a, b - 1)
assert joins_used == set(JOINS), set(JOINS) - joins_used
# the censure of a nun's spirit (pp. 180–181)
out.append('<div2 title="Censure and Judgment of the Blessed Father on the Spirit and Method of Prayer of One of the Nuns of His Order" id="censure">')
out.append(el('h3', take(602)))
pr = Prose()
pr.first = True
for i in (603, 604):
    pr.add(i)
pr.flush()
out.append('</div2>')
out.append('</div1>')
print('letters done', file=sys.stderr)


# the spiritual maxims (pp. 183–250): a section under each heading; the maxims numbered 1–365 in order
out.append('<div1 title="Spiritual Maxims" id="maxims">')
pb, _ = lead(take(605))  # the half-title, p. 183
out.append(pb + el('h2', take(606)))
out.append(el('h3', take(607)))
HEADFIX = {'FRUITS OF- PRAYER': 'FRUITS OF PRAYER'}
heads = [i for i in range(608, 1019) if B[i]['kind'] == 'centred']
bad_numbers = []
want = 1
opened = False
pr = Prose()
for i in range(608, 1019):
    if i in heads:
        pr.flush()
        if opened:
            out.append('</div2>')
        h = plain(i)
        h = HEADFIX.get(h, h)
        key = re.sub(r'\W+', '-', h.lower()).strip('-')
        out.append(f'<div2 title="{esc(title_case(h))}" id="maxims-{key}">')
        opened = True
        pb, _ = lead(take(i))
        out.append(f'{pb}<h3>{esc(h)}</h3>')
        pr.first = h in ('PROLOGUE', 'PRAYER OF THE ENAMOURED SOUL')
        if h in ('PROLOGUE', 'PRAYER OF THE ENAMOURED SOUL'):
            want = None  # the prologue is not numbered, and the prayer's parts are numbered from 2
        elif want is None:
            want = 1
        continue
    m = re.match(r'^‘?(\d+)[.,] ', plain(i))
    if m and want is not None:
        if int(m.group(1)) != want:
            bad_numbers.append((i, m.group(1), want))
        want = int(m.group(1)) + 1
    elif want is not None and not starts_low(plain(i)) and i not in heads:
        bad_numbers.append((i, plain(i)[:20], want))
    pr.add(i)
pr.flush()
out.append('</div2>')
out.append('</div1>')
assert not bad_numbers, bad_numbers
print('maxims done', file=sys.stderr)

# the poems (pp. 251–309), from poems.txt
TITLES = {
    'Song I': 'Song I. Si de mi baja suerte',
    'Song II': 'Song II. Mi Dios y mi Señor, tened memoria',
    'Song III': 'Song III. Decid ceilos y terra, decid mares',
    'ENTRÓ EL ALMA EN OLVIDO': 'Entró el alma en olvido',
}
for i in range(1019, 1801):
    assert B[i]['folio'] in POEM_PAGES, (i, B[i]['folio'])
    used.add(i)


def poem_inline(t):
    lang = None
    m = re.match(r'^(.*?)\{(..)\}(.*)$', t)
    if m:
        t, lang = m.group(1) + m.group(3), m.group(2)
        pre = m.group(1)
    t = esc(t)
    t = re.sub(r'\^([^^]+)\^', r'<span class="sc">\1</span>', t)
    t = re.sub(r'_([^_]+)_', r'<i>\1</i>', t)
    assert '^' not in t and '_' not in t, t
    if lang:
        k = len(esc(pre))
        t = t[:k] + f'<span lang="{lang}">' + t[k:] + '</span>'
    return t


with open(os.path.join(HERE, 'poems.txt'), encoding='utf-8') as f:
    PL = [l.rstrip('\n') for l in f]
out.append('<div1 title="Poems" id="poems">')
page = None
pbq = ''
lines = []
in_poem = False
note_left = {p: list(v) for p, v in poem_notes.items()}
n_poem = 0


def flush_verse():
    global lines
    if lines:
        out.append('<verse>' + ''.join(lines) + '</verse>')
        lines = []


def head(tag, t):
    global pbq
    flush_verse()
    x = poem_inline(t)
    while '*' in x:
        mark, text = note_left[page].pop(0)
        assert mark == '*', mark
        x = x.replace('*', note_xml(text), 1)
    out.append(f'{pbq}<{tag}>{x}</{tag}>')
    pbq = ''


k = 0
while k < len(PL):
    l = PL[k]
    k += 1
    if l.startswith('@'):
        page = l[1:]
        if lines:
            lines.append(f'<pb n="{page}"/>')
        else:
            pbq += f'<pb n="{page}"/>'
        continue
    if page == '253' and not in_poem and l.startswith('# '):
        out.append(f'{pbq}<h2>POEMS</h2>')
        pbq = ''
    if l.startswith('# '):
        flush_verse()
        if in_poem:
            out.append('</div2>')
        t = l[2:]
        extra = []
        while k < len(PL) and PL[k].startswith('#+ '):
            extra.append(PL[k][3:])
            k += 1
        plain_t = re.sub(r'\{..\}|\*|\^', '', t)
        title = TITLES.get(plain_t) or title_case(plain_t)
        if extra:
            title = TITLES[plain_t]
        n_poem += 1
        out.append(f'<div2 title="{esc(title)}" id="poem{n_poem}">')
        in_poem = True
        head('h3', t + ''.join('<br/>' + e for e in extra) if False else t)
        for e in extra:
            head('h3', e)
        continue
    if l.startswith('## '):
        head('h4', l[3:])
        continue
    if l.startswith(': '):
        head('p', l[2:])
        continue
    m = re.match(r'^([nN]) (\S+)$', l)
    if m:
        head('h4', m.group(2))
        continue
    if not l.strip():
        flush_verse()
        continue
    ind = l.startswith('> ')
    t = l[2:] if ind else l
    lines.append(pbq + ('<l class="indent">' if ind else '<l>') + poem_inline(t) + '</l>')
    pbq = ''
flush_verse()
out.append('</div2>')
out.append('</div1>')
assert not any(note_left.values()), note_left
print(n_poem, 'poems', file=sys.stderr)

# the indexes (pp. 311–317), set by hand
for i in range(1801, len(B)):
    assert B[i]['folio'] in HAND, (i, B[i]['folio'])
    used.add(i)
out.append(lf_hand.scripture_index())
out.append(lf_hand.matter_index())
out.append(lf_hand.IMPRINT)
out.append('</ThML.body></ThML>')
missing = [i for i in range(len(B)) if i not in used]
assert not missing, missing

x = '\n'.join(out)
# a page break repeated before the next block on the same page says nothing
while True:
    y = re.sub(r'(<pb n="([^"]+)"/>)((?:(?!<pb )[\s\S])*?)<pb n="\2"/>', r'\1\3', x)
    if y == x:
        break
    x = y
# the signature as printed, in capitals and small capitals
x = x.replace('<p><span class="sc">FR. JOHN OF THE CROSS.</span></p>', '<p><span class="sc">Fr. John of the Cross.</span></p>')
x = x.replace('<p>Fr. <span class="sc">John of the Cross.</span></p>', '<p><span class="sc">Fr. John of the Cross.</span></p>')
# fixes in the running text, each found exactly once
XFIX = [
    ('office of sub- prioress', 'office of sub-prioress'),
    # italics the OCR gave roman type (checked against the page images)
    ('fill <i>it.’</i>', 'fill it.’'),
    ('155. O <i>that</i> spiritual', '155. O that spiritual'),
    ('<i>(See</i> 311.)', '(<i>See</i> 311.)'),
]
for a, b in XFIX:
    assert x.count(a) == 1, (a, x.count(a))
    x = x.replace(a, b)
# a quotation mark alone in italics is the OCR's; the print's marks are roman
x = re.sub(r'<i>([‘’])</i>', r'\1', x)
# no space before a note's mark, a semicolon or a colon
x = re.sub(r' +<note>', '<note>', x)
x = re.sub(r'(\w|’|\)) +([;:])', r'\1\2', x)
assert NOTE not in x and '\x02' not in x and '\x03' not in x and '\x00' not in x
assert x.count('<note>') == sum(len(v) for v in N.values()), (x.count('<note>'), sum(len(v) for v in N.values()))
# the notes' Scripture references linked (links.json from refs_review.py, read against the KJV)
LINKS = json.load(open(sys.argv[5])) if len(sys.argv) > 5 else {}
OVERRIDE = {
    # the Vulgate numbers John vi. from verse 52 one ahead of the KJV
    (17, 'St. John vi. 64'): ['John.6.63'], (18, 'Ib. vi. 67'): ['John.6.66'], (19, 'St. John. vi. 69'): ['John.6.68'],
    (45, 'St. John vi. 64'): ['John.6.63'],
    # and Job xl. 10 to xli. 25 as the KJV's xl. 15 to xli. 34
    (157, 'Job xli. 25'): ['Job.41.34'], (158, 'Ib. xl. 18, 19'): ['Job.40.23', 'Job.40.24'], (159, 'Job xli. 21'): ['Job.41.30'],
    # Acts xiv. 21, Ezech. ii. 1, Prov. xv. 27 (the LXX's order) are the KJV's xiv. 22, i. 28, xvi. 6
    (75, 'Acts xiv. 21'): ['Acts.14.22'], (119, 'Ib. ii. 1'): ['Ezek.1.28'], (219, 'Prov. xv. 27'): ['Prov.16.6'],
    # psalms and the Canticle numbered otherwise than refs_review.py's rules (the verse the text quotes)
    (41, 'Ps. cxv. 15'): ['Ps.116.15'], (178, 'Ps. xliii. 23'): ['Ps.44.23'], (106, 'Cant. vii. 2'): ['Song.7.2'],
    # this book's Eccles. is Ecclesiastes (its Ecclesiasticus is Ecclus.), which refs_review.py leaves unlinked
    (44, 'Eccles. xii. 7'): ['Eccl.12.7'], (85, 'Eccles. x. 4'): ['Eccl.10.4'], (160, 'Eccles. ix. 17'): ['Eccl.9.17'],
}
ADDED = {41, 44, 85, 160}  # references refs_review.py could not number
for (k, c), o in OVERRIDE.items():
    if LINKS:
        assert (c in LINKS.get(str(k), {})) != (k in ADDED), (k, c)
        LINKS.setdefault(str(k), {})[c] = o
def link(m, k=[-1]):
    k[0] += 1
    body = m.group(1)
    pos = 0
    for cited, refs in LINKS.get(str(k[0]), {}).items():
        # the words as cited, with any italics in them ('<i>Ib.</i> vi. 67')
        f = re.compile(r'(?:<i>)?' + r'(?:</?i>)?'.join(re.escape(ch) for ch in cited)).search(body, pos)
        assert f.group(0).count('<i>') == f.group(0).count('</i>'), (k[0], f.group(0))
        assert f, (k[0], cited, body)
        i, seen = f.start(), f.group(0)
        tag = f'<scripRef osisRef="{" ".join("Bible:" + r for r in refs)}">{seen}</scripRef>'
        body = body[:i] + tag + body[f.end():]
        pos = i + len(tag)
    return f'<note>{body}</note>'
x = re.sub(r'<note>(.*?)</note>', link, x, flags=re.S)
if LINKS:
    print(x.count('<scripRef'), 'references linked')
open(sys.argv[4], 'w').write(x)
print(x.count('<note>'), 'notes;', len(x), 'bytes')
