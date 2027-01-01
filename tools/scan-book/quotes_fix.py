"""quotes_fix.py BOOK2.json OUT.tsv OTHER.txt...: closing quotes with no opening one before them in their
paragraph (as quotes_check.py finds them) that the other copies' OCR reads as opening quotes, as text_fix rows
(page, as read, mended) for a second final_text pass: 'crying:’ O living' becomes 'crying: ‘O living' where the
copies have 'crying: ‘O living'. The rest are printed for reading against the page images: those the copies
read as closing quotes too (an opening quote the scan lost, or a speck) and those they don't have ('-')."""
import sys, json, re, collections

B = json.load(open(sys.argv[1]))['blocks']
OUT = sys.argv[2]
L = r"A-Za-zÀ-ÿ"

# the other copies: for each run of six words and of four, the quote marks found before the middle one
between = collections.defaultdict(collections.Counter)
for p in sys.argv[3:]:
    with open(p, encoding='utf-8', errors='replace') as f:
        t = f.read()
    t = re.sub(r'(\w)[-¬]\s*\n\s*(\w)', r'\1\2', t)
    t = re.sub(rf"(?<=[{L}])[’'](?=[{L}])", '', t)  # apostrophes inside words
    words, marks, pend = [], [], ''
    for w in re.findall(rf"[{L}]+|[‘’']", t):
        if w in "‘’'":
            pend += '’' if w == "'" else w
        else:
            words.append(w.lower()); marks.append(pend); pend = ''
    for k in range(2, len(words) - 1):
        between[tuple(words[k - 2:k + 2])][marks[k]] += 1
        if k >= 3 and k + 3 <= len(words):
            between[tuple(words[k - 3:k + 3])][marks[k]] += 1


def mend(s, cis):
    """s with the closing quotes at cis made opening quotes before the next word"""
    for ci in sorted(cis, reverse=True):
        sp = ' ' if ci and s[ci - 1] != ' ' else ''
        s = s[:ci] + sp + '‘' + s[ci + 1:].lstrip(' ')
    return s


found, report = collections.defaultdict(list), []
for b in B:
    text, where, page = '', [], None  # the block's text, and each character's segment, place and page
    for si, (s, fl) in enumerate(b['segs']):
        if s.startswith('\x00PB:'):
            page = s[4:]; continue
        if s.startswith('\x00'):
            text += ' '; where.append((None, None, page)); continue
        for ci, c in enumerate(s):
            text += c; where.append((si, ci, page))
    open_ = False
    for k, c in enumerate(text):
        if c == '‘':
            open_ = True
        elif c == '’' and k > 0:
            after_stop = text[k - 1] in '.,;:!?—'
            mid = text[k - 1].isalpha() and text[k + 1:k + 2] == ' '
            if (after_stop or mid) and not open_:
                before = [w.lower() for w in re.findall(rf"[{L}]+", text[:k])[-3:]]
                after = [w.lower() for w in re.findall(rf"[{L}]+", text[k + 1:])[:3]]
                got = between.get(tuple(before + after)) or between.get(tuple(before[-2:] + after[:2]), collections.Counter())
                si, ci, pg = where[k]
                s = b['segs'][si][0]
                if set(got) == {'‘'} and re.match(rf'\s*[{L}]', s[ci + 1:]):
                    found[(pg, si, id(b))].append((s, ci))
                    open_ = True
                    continue
                mark = ' '.join(f'{m or "none"}×{n}' for m, n in got.items()) or '-'
                report.append(f'{pg}\t{mark}\t{text[max(0, k - 50):k + 30]}')
            if after_stop or mid:
                open_ = False

pages = collections.defaultdict(list)
page = None
for b in B:
    for s, fl in b['segs']:
        if s.startswith('\x00PB:'):
            page = s[4:]
        elif not s.startswith('\x00'):
            pages[page].append(s)
out = []
for (pg, si, _), hits in found.items():
    s = hits[0][0]
    cis = [ci for _, ci in hits]
    lo, hi = max(0, min(cis) - 12), min(len(s), max(cis) + 14)
    # widen what is replaced until it is found once on its page
    while sum(seg.count(s[lo:hi]) for seg in pages[pg]) != 1 and (lo > 0 or hi < len(s)):
        lo, hi = max(0, lo - 6), min(len(s), hi + 6)
    out.append('\t'.join([pg, s[lo:hi], mend(s[lo:hi], [ci - lo for ci in cis])]))
with open(OUT, 'w', encoding='utf-8') as f:
    f.write(''.join(r + '\n' for r in out))
print(f'{sum(len(h) for h in found.values())} quotes mended in {len(out)} rows; {len(report)} left for reading '
      '(page, the copies\' marks, context):')
print('\n'.join(report))
