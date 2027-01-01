"""marks_hint.py BOOK2.json BM.txt OTHER.txt...: where the other copies' or editions' OCR has a note mark that
copy A's text lacks, on the pages bodymarks.py found disagreeing (BM.txt, its output). For each such page:
the notes expected, the marks found, and each place another OCR shows a mark (`*`, `†`, `‡`, `§`, `||`, `¶`, or
their usual misreadings `t`, `f`, `J`, `X`, `I`, `+`) beside A's words there. A guide to the page images, never a
reading: every mark is still read from the image."""
import sys, json, re, difflib, collections

book = json.load(open(sys.argv[1]))
pages = collections.OrderedDict()
for l in open(sys.argv[2], encoding='utf-8'):
    m = re.match(r'p\.(\S+): notes (\[.*?\]) marks (\[.*\])$', l.rstrip('\n'))
    if m:
        pages[m.group(1)] = (m.group(2), m.group(3))

MARKISH = re.compile(r"^[*†‡§¶]+$|^\|\|$|^[tfJX+]$")
ATTACHED = re.compile(r"(?<=[\w.,;:!?’”'\")\]])([*†‡§¶]|\|\|)$|(?<=[.,;:!?’”'\")\]])[tfJX+]$")


def norm(w):
    return re.sub(r'[^\w]', '', w.lower())


# copy A's words by page
apages = {}
folio = None
for bl in book['blocks']:
    for t, _ in bl['segs']:
        if t.startswith('\x00PB:'):
            folio = t[4:]
            apages.setdefault(folio, [])
        elif folio is not None:
            apages[folio].extend(re.sub(r'\x00\S*', ' ', t).split())

others = []
for f in sys.argv[3:]:
    ws = open(f, encoding='utf-8', errors='replace').read().split()
    others.append((f, ws, [norm(w) for w in ws]))


def mark_of(w):
    if MARKISH.match(w):
        return w
    m = ATTACHED.search(w)
    return m.group(0) if m else None


for folio, (notes, marks) in pages.items():
    aw = apages.get(folio)
    print(f'== p.{folio}: notes {notes} marks {marks}')
    if not aw:
        print('   (page not found in A)')
        continue
    an = [norm(w) for w in aw]
    seen = set()
    for name, ow, on in others:
        # anchor: the page's first run of five words found once in the other text
        start = None
        for k in range(0, max(1, len(an) - 5)):
            key = an[k:k + 5]
            if not all(key):
                continue
            hits = [i for i in range(len(on) - 5) if on[i:i + 5] == key]
            if len(hits) == 1:
                start = max(0, hits[0] - k - 20)
                break
        if start is None:
            continue
        win = ow[start:start + int(len(aw) * 1.4) + 60]
        wn = [norm(w) for w in win]
        sm = difflib.SequenceMatcher(None, an, wn, autojunk=False)
        for tag, i1, i2, j1, j2 in sm.get_opcodes():
            if tag == 'equal':
                continue
            for j in range(j1, j2):
                mk = mark_of(win[j])
                if not mk:
                    continue
                at = i1 - 1 if i1 else 0
                if i1 == 0 or i1 >= len(aw) - 1:
                    continue  # page ends: the other OCR's notes come in there
                if (at, mk) in seen:
                    continue
                seen.add((at, mk))
                before = ' '.join(aw[max(0, at - 5):at + 1])
                after = ' '.join(aw[at + 1:at + 5])
                print(f'   {mk!r:6} after: …{before} | {after}…   ({name.split("/")[-1][:24]}: {" ".join(win[max(j1 - 3, 0):j2 + 3])})')
