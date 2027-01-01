"""lf_hand.py: the parts of the 1912 Living Flame of Love (1919 reprint) set by hand from the page images
(half-title, nihil obstat, title page and its verso, the contents, the two indexes and the imprint).
The indexes are read from sindex.txt and mindex.txt beside this file."""
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__))

FRONT = '''<div1 title="Title page" id="title">
<pb n="iii"/>
<p>THE WORKS OF<br/>ST. JOHN OF THE CROSS</p>
<pb n="iv"/>
<p>NIHIL OBSTAT</p>
<p>H. <span class="sc">Ahaus</span>, S.T.D.<br/><i>Censor Deputatus.</i></p>
<p>IMPRIMATUR</p>
<p>E. <span class="sc">Can. Surmont</span><br/><i>Vicarius Generalis.</i></p>
<p><span class="sc">Westmonasterii</span><br/><span class="sc">Die</span> 29 <span class="sc">Aprilis</span> 1912.</p>
<pb n="v"/>
<h1>THE LIVING FLAME OF<br/>LOVE</h1>
<p>BY</p>
<p>ST. JOHN OF THE CROSS</p>
<p>WITH HIS</p>
<p>LETTERS, POEMS, AND MINOR WRITINGS</p>
<p>TRANSLATED BY</p>
<p>DAVID LEWIS</p>
<p>WITH AN ESSAY BY CARDINAL WISEMAN</p>
<p>AND ADDITIONS AND AN INTRODUCTION<br/>BY</p>
<p>BENEDICT ZIMMERMAN, O.C.D.</p>
<p><i>Prior of St. Luke’s, Wincanton</i></p>
<p>LONDON<br/>THOMAS BAKER<br/>MCMXIX</p>
<pb n="vi"/>
<p><i>First Revised Edition</i> 1912<br/><i>Reprinted</i> 1919</p>
</div1>
'''

# (title, page); None for the heading of the Living Flame itself
CONTENTS = [
    ('AN ESSAY ON ST. JOHN OF THE CROSS, <span class="sc">by Cardinal Wiseman</span>', 'ix'),
    ('INTRODUCTION, <span class="sc">by Rev. Benedict Zimmerman</span>', 'xliii'),
    (None, 'THE LIVING FLAME OF LOVE'),
    ('<span class="sc">Prologue</span>', '1'),
    ('<span class="sc">Stanzas</span>', '3'),
    ('<span class="sc">Stanza</span> I', '4'),
    ('<span class="sc">Stanza</span> II', '31'),
    ('<span class="sc">Stanza</span> III', '56'),
    ('<span class="sc">Stanza</span> IV', '118'),
    ('<span class="sc">Instructions and Precautions</span>', '131'),
    ('<span class="sc">Letters</span>', '143'),
    ('<span class="sc">Spiritual Maxims</span>', '183'),
    ('<span class="sc">Poems</span>', '251'),
    ('<span class="sc">Index to Passages from Holy Scriptures</span>', '311'),
    ('<span class="sc">Index</span>', '315'),
]

IMPRINT = '<p><i>Printed by Hazell, Watson &amp; Viney, Ld., London and Aylesbury.</i></p>'


def esc(s):
    return s.replace('&', '&amp;').replace('<', '&lt;').replace('>', '&gt;')


def ital(s):
    x = re.sub(r'_([^_]+)_', r'<i>\1</i>', esc(s))
    assert '_' not in x, s
    return x


def read(name):
    with open(os.path.join(HERE, name), encoding='utf-8') as f:
        return [l.rstrip('\n') for l in f if l.strip()]


def contents():
    out = ['<div1 title="Contents" id="contents">', '<pb n="vii"/>', '<h2>CONTENTS</h2>', '<table>',
           '<tr><td></td><td>PAGE</td></tr>']
    for title, page in CONTENTS:
        if title is None:
            out.append('</table>')
            out.append(f'<h3>{page}</h3>')
            out.append('<table>')
        else:
            out.append(f'<tr><td>{title}</td><td>{page}</td></tr>')
    out.append('</table>')
    out.append('</div1>')
    return '\n'.join(out) + '\n'


def scripture_index():
    """Index to passages from Holy Scripture (pp. 311–314): a table for each book of the Bible"""
    out = ['<div1 title="Index to passages from Holy Scripture" id="index-scripture">']
    table = False
    first = True

    def close():
        nonlocal table
        if table:
            out.append('</table>')
            table = False

    for l in read('sindex.txt'):
        if l.startswith('@'):
            close()
            out.append(f'<pb n="{l[1:]}"/>')
            if first:
                out.append('<h2>INDEX TO PASSAGES FROM HOLY<br/>SCRIPTURE</h2>')
                first = False
            continue
        if l.startswith('N|'):
            close()
            out.append(f'<p>{ital(l[2:])}</p>')
            continue
        if l.startswith('H|'):
            close()
            out.append(f'<h3>{esc(l[2:])}</h3>')
            continue
        cells = l.split('|')
        assert len(cells) == 2, l
        assert re.match(r'^(([ivxlc]+\. )?\d+([–-]\d+)?(, ?\d+([–-]\d+)?)*\.?)?$', cells[0]), l
        assert re.search(r'[,?!] ((I|II|III|IV|P|L|M)\. |_Poems?\.?_|Prologue$)', cells[1]), l
        if not table:
            out.append('<table>')
            table = True
        out.append('<tr>' + ''.join(f'<td>{ital(c)}</td>' for c in cells) + '</tr>')
    close()
    out.append('</div1>')
    return '\n'.join(out) + '\n'


def matter_index():
    """Index (pp. 315–317): an entry to a paragraph; _…_ is italic"""
    out = ['<div1 title="Index" id="index">']
    first = True
    for l in read('mindex.txt'):
        if l.startswith('@'):
            out.append(f'<pb n="{l[1:]}"/>')
            if first:
                out.append('<h2>INDEX</h2>')
                first = False
            continue
        if l == 'G':
            continue  # a space between the letters
        out.append(f'<p>{ital(l)}</p>')
    out.append(IMPRINT)
    out.append('</div1>')
    return '\n'.join(out) + '\n'


if __name__ == '__main__':
    print(FRONT + contents() + scripture_index() + matter_index())
