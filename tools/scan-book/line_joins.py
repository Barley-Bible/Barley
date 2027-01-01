"""line_joins.py BOOK2.json AMODEL.json OUT.tsv OTHER.txt...: words divided at a line's end whose hyphen the OCR
lost ("dark | ness" read as "dark ness"), as text_fix rows (page, as read, joined) for reading.

A line's last word and the next line's first word (in lower case) are proposed when joined they make a word the
other copies' OCR or the system's English word lists have. Rows where both parts are words themselves ("for |
getting", "in | sensible") are marked '# both words' and must be read in their context before they are kept."""
import sys, json, re, collections

B = json.load(open(sys.argv[1]))['blocks']
M = json.load(open(sys.argv[2]))
vocab = collections.Counter()
for p in sys.argv[4:]:
    with open(p, encoding='utf-8', errors='replace') as f:
        t = f.read()
    t = re.sub(r'(\w)[-¬]\s*\n\s*(\w)', r'\1\2', t)
    for w in re.findall(r"[A-Za-zÀ-ÿ]+", t):
        vocab[w.lower()] += 1
words = set()
for d in ('/usr/share/dict/british-english', '/usr/share/dict/american-english'):
    try:
        with open(d, encoding='utf-8') as f:
            words |= {l.strip().lower() for l in f if l.strip()}
    except OSError:
        pass


def known(w):
    w = w.lower()
    return w in words or vocab[w] >= 2


WORD = re.compile(r"[A-Za-zÀ-ÿ]+")
# the book's text by page, to check each row is found once
text = collections.defaultdict(list)
page = None
for b in B:
    for s, f in b['segs']:
        if s.startswith('\x00PB:'):
            page = s[4:]
        elif not s.startswith('\x00'):
            text[page].append(s)
rows = []
for p in M['pages']:
    ls = [l['t'] for l in p['lines']]
    for a, b in zip(ls, ls[1:]):
        wa = a.split()[-1] if a.split() else ''
        wb = b.split()[0] if b.split() else ''
        ma = re.fullmatch(r"(.*?)([A-Za-zÀ-ÿ]+)", wa)  # no stop after the line's last word
        mb = re.match(r"([a-zà-ÿ]+)(.*)$", wb)
        if not ma or not mb:
            continue
        x, y = ma.group(2), mb.group(1)
        j = x + y
        if not (vocab[j.lower()] >= 1 or j.lower() in words):
            continue
        both = known(x) and known(y)
        if both and vocab[j.lower()] == 0:
            continue  # two words, and the copies never have them joined
        old = f'{x} {y}'
        folio = p['folio']
        n = sum(s.count(old) for s in text[folio])
        if n == 0:
            continue  # already joined, or read otherwise
        flag = []
        if both:
            flag.append('both words')
        if n > 1:
            flag.append(f'found {n} times')
        rows.append((folio, old, j, '; '.join(flag)))
with open(sys.argv[3], 'w', encoding='utf-8') as out:
    for folio, old, j, flag in rows:
        out.write(f'{folio}\t{old}\t{j}' + (f'\t# {flag}' if flag else '') + '\n')
print(len(rows), 'rows,', sum(1 for r in rows if r[3]), 'marked', file=sys.stderr)
