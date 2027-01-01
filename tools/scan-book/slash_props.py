"""slash_props.py BOOK.json OUT.tsv OTHER.txt...: copy A's OCR sometimes reads a closing quote (’, ,’ or .’), and a
note mark after it, as `/`; when both copies share the slip nothing before this step mends it. For each word of A
holding `/` this finds the same place in the other copies' or editions' OCR (context only) and writes a proposal in
text_fix.txt's form (page, as read, as printed: the word and the next, so that each is found once) with what the
others read there. Where `--glue-marks` took a mark after such a word for an opening quote (`Beloved/ ‘scattering`),
the others' mark is proposed back. Every proposal is a guide to the page image, where it is read and confirmed."""
import sys, json, re, difflib

book = json.load(open(sys.argv[1]))


def norm(w):
    return re.sub(r'[^\w]', '', w.lower())


pages = {}
order = []
folio = None
for bl in book['blocks']:
    for t, _ in bl['segs']:
        if t.startswith('\x00PB:'):
            folio = t[4:]
            if folio not in pages:
                pages[folio] = []
                order.append(folio)
        elif folio is not None:
            pages[folio].extend(re.sub(r'\x00\S*', ' ', t).split())

others = []
for f in sys.argv[3:]:
    ws = open(f, encoding='utf-8', errors='replace').read().split()
    others.append((ws, [norm(w) for w in ws]))


def counterpart(aw, an, i, ow, on):
    """the other OCR's words for A's word i (with what it has between it and the next word), or None"""
    lo, hi = max(0, i - 10), min(len(an), i + 11)
    before = [x for x in an[lo:i] if x]
    after = [x for x in an[i + 1:hi] if x]
    hits = []
    # found by the words before it, else by those after
    for key in [before[-n:] for n in (4, 6, 8)] + [after[:n] for n in (4, 6, 8)]:
        if len(key) < 3:
            continue
        m = len(key)
        hits = [j for j in range(len(on) - m) if on[j:j + m] == key]
        if len(hits) == 1:
            break
    if len(hits) != 1:
        return None
    j0 = max(0, hits[0] - 14)
    win = ow[j0:j0 + 50]
    wn = [norm(w) for w in win]
    sm = difflib.SequenceMatcher(None, an[lo:hi], wn, autojunk=False)
    for tag, i1, i2, j1, j2 in sm.get_opcodes():
        if tag == 'equal' and i1 <= i - lo < i2:
            j = j1 + (i - lo - i1)
            # the word, and lone marks after it
            got = [win[j]]
            k = j + 1
            while k < len(win) and not wn[k]:
                got.append(win[k])
                k += 1
            return ' '.join(got)
    return None


out = open(sys.argv[2], 'w', encoding='utf-8')
n = 0
for folio in order:
    aw = pages[folio]
    an = [norm(w) for w in aw]
    for i, w in enumerate(aw):
        if '/' not in w:
            continue
        nxt = aw[i + 1] if i + 1 < len(aw) else ''
        reads = []
        for ow, on in others:
            c = counterpart(aw, an, i, ow, on)
            reads.append(c or '?')
        read = f'{w} {nxt}'.strip()
        # the proposal: the first other reading with a quote in it, the opening quote on the next word
        # dropped if the others show a mark there instead
        prop = next((r for r in reads if re.search(r"[’'”\"]", r)), reads[0])
        prop = prop.replace("'", '’').replace('"', '’')
        nx = nxt
        if nxt.startswith('‘') and re.search(r'[*†‡§]|\s[tfJ+]$', prop):
            nx = nxt[1:]
        prop = re.sub(r'\s+', '', prop)  # `Beloved,’ *` → `Beloved,’*`
        out.write(f'{folio}\t{read}\t{prop} {nx}\t# ' + ' | '.join(reads) + '\n')
        n += 1
print(n, 'proposals')
