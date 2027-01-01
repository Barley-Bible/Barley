"""asc_hand.py: the parts of the 1906 Ascent of Mount Carmel set by hand from the page images
(half-title, nihil obstat, title page, the essay's signature, the contents and the two indexes).
The contents and indexes are read from contents.txt, sindex.txt and mindex.txt beside this file."""
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))

FRONT = '''<div1 title="Title page" id="title">
<p>THE WORKS OF<br/>ST. JOHN OF THE CROSS.</p>
<p>NIHIL OBSTAT</p>
<p><span class="sc">Eduardus Badger</span> O.C.D.<br/><i>Censor Deputatus.</i></p>
<p>IMPRIMI POTEST</p>
<p><span class="sc">Gulielmus Praepositus Johnson</span><br/><i>Vicarius Generalis.</i></p>
<p><span class="sc">Westmonasterii</span><br/><span class="sc">Die</span> 22 <span class="sc">Feb.</span> 1906.</p>
<h1>THE<br/>ASCENT OF MOUNT CARMEL</h1>
<p>BY</p>
<p>ST. JOHN OF THE CROSS.</p>
<p>TRANSLATED BY</p>
<p>DAVID LEWIS</p>
<p>WITH CORRECTIONS AND A PREFATORY ESSAY ON<br/>THE DEVELOPMENT OF MYSTICISM<br/>IN THE<br/>CARMELITE ORDER</p>
<p>BY</p>
<p>BENEDICT ZIMMERMANN, O.C.D.</p>
<p><i>Prior of St. Luke’s, Wincanton, Somerset.</i></p>
<p>LONDON:<br/>THOMAS BAKER.<br/>MDCCCCVI.</p>
</div1>
'''

SIGNATURE = '''<p><span class="sc">Fr.</span> BENEDICT ZIMMERMAN<br/><span class="sc">Prior</span>, O.C.D.</p>
<p><span class="sc">St. Luke’s Priory,</span><br/><span class="sc">Wincanton, Somerset.</span></p>
<p><i>Feast of the Conversion of S. Paul, 1906.</i></p>
'''

IMPRINT = '<p><i>Printed by Hazell, Watson &amp; Viney, Ld., London and Aylesbury.</i></p>'


def esc(s):
    return s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


def read(name):
    with open(os.path.join(HERE, name), encoding='utf-8') as f:
        return [l.rstrip('\n') for l in f if l.strip()]


def contents_rows():
    """[(page or None, kind, fields)] from contents.txt"""
    out = []
    page = None
    for l in read('contents.txt'):
        if l.startswith('@'):
            page = l[1:]
            continue
        kind, *f = l.split('|')
        out.append((page, kind, f))
        page = None
    return out


def titles():
    """{(book, chapter numeral): description}, book '' before Book I"""
    t = {}
    book = ''
    for page, kind, f in contents_rows():
        if kind == 'B':
            book = f[0].split()[1].rstrip('.')
        elif kind == 'C':
            t[(book, f[0])] = f[1]
    return t


def contents():
    out = ['<div1 title="Contents" id="contents">']
    table = False

    def close():
        nonlocal table
        if table:
            out.append('</table>')
            table = False

    def row(cells):
        nonlocal table
        if not table:
            out.append('<table>')
            table = True
        out.append('<tr>' + ''.join(f'<td>{c}</td>' for c in cells) + '</tr>')

    for page, kind, f in contents_rows():
        if page:
            close()
            out.append(f'<pb n="{page}"/>')
        if kind == 'T':
            out.append('<h2>CONTENTS.</h2>')
            out.append(f'<h3>{esc(f[0])}</h3>')
        elif kind == 'B':
            close()
            out.append(f'<h3>{esc(f[0])}</h3>')
            out.append(f'<p>{esc(f[1])}</p>')
        elif kind == 'C':
            row([f'CHAPTER {f[0]}.', esc(f[1]), f[2]])
        elif kind == 'E':
            row(['', esc(f[0]), f[1]])
        else:
            raise SystemExit(f'contents.txt: unknown line {kind}|{"|".join(f)}')
    close()
    out.append('</div1>')
    return '\n'.join(out) + '\n'


def scripture_index():
    """Index of places in Holy Scripture (pp. 377–384): a table for each book of the Bible"""
    out = ['<div1 title="Index of places in Holy Scripture" id="index-scripture">']
    table = False
    first = True
    for l in read('sindex.txt'):
        if l.startswith('@'):
            if table:
                out.append('</table>')
                table = False
            out.append(f'<pb n="{l[1:]}"/>')
            if first:
                out.append('<h2>INDEX OF PLACES IN HOLY SCRIPTURE.</h2>')
                first = False
            continue
        if l.startswith('H|'):
            if table:
                out.append('</table>')
                table = False
            out.append(f'<h3>{esc(l[2:])}</h3>')
            continue
        cells = l.split('|')
        assert len(cells) == 3, l
        assert re.match(r'^(—|[ivxlc]+\.)$', cells[0]), l
        assert re.match(r'^(\d+(, ?\d+)*\.?)?$', cells[1]), l
        assert re.search(r'\d+\.$', cells[2]), l
        if not table:
            out.append('<table>')
            table = True
        out.append('<tr>' + ''.join(f'<td>{esc(c)}</td>' for c in cells) + '</tr>')
    if table:
        out.append('</table>')
    out.append('</div1>')
    return '\n'.join(out) + '\n'


def matter_index():
    """Index of matter (pp. 385–388): an entry to a paragraph; _…_ is italic"""
    out = ['<div1 title="Index" id="index">']
    first = True
    for l in read('mindex.txt'):
        if l.startswith('@'):
            out.append(f'<pb n="{l[1:]}"/>')
            if first:
                out.append('<h2>INDEX</h2>')
                out.append('<h3>ASCENT OF MOUNT CARMEL.</h3>')
                first = False
            continue
        if l == 'G':
            continue  # a space between the letters
        x = re.sub(r'_([^_]+)_', r'<i>\1</i>', esc(l))
        assert '_' not in x, l
        out.append(f'<p>{x}</p>')
    out.append(IMPRINT)
    out.append('</div1>')
    return '\n'.join(out) + '\n'
