"""split_words.py BOOK2.json OUT.tsv OTHER.txt...: words the OCR divided at a line's end ("neces sary"), as
text_fix rows (page, as read, joined) for reading: a part the other copies' OCR never has, beside a word
whose two parts joined (or joined by a hyphen) they do have, where no copy has the two side by side on a line. Each row's text is found once on its page."""
import sys, json, re, collections

B = json.load(open(sys.argv[1]))['blocks']
vocab = collections.Counter()
pairs = set()  # two words side by side on one line of another copy: printed apart
for p in sys.argv[3:]:
    with open(p, encoding='utf-8', errors='replace') as f:
        t = f.read()
    # the other copies' own line-end hyphens joined first
    t = re.sub(r'(\w)[-¬]\s*\n\s*(\w)', r'\1\2', t)
    for w in re.findall(r"[A-Za-zÀ-ÿ]+(?:[-’'][A-Za-zÀ-ÿ]+)*", t):
        vocab[w.lower()] += 1
    for line in t.split('\n'):
        ws = re.findall(r"[A-Za-zÀ-ÿ]+", line.lower())
        pairs.update(zip(ws, ws[1:]))

W = re.compile(r"[A-Za-zÀ-ÿ]+")
rows = []
page = None
for b in B:
    for s, f in b['segs']:
        if s.startswith('\x00PB:'):
            page = s[4:]
            continue
        if s.startswith('\x00'):
            continue
        for m in re.finditer(r"([A-Za-zÀ-ÿ]+) ([a-zà-ÿ]+)", s):
            a, c = m.group(1), m.group(2)
            j = (a + c).lower()
            if (a.lower(), c.lower()) in pairs:
                continue  # the copies have the two words apart
            if vocab[j] >= 1:
                rows.append((page, m.group(0), a + c, s))
            elif vocab[(a + '-' + c).lower()] >= 1:
                rows.append((page, m.group(0), a + '-' + c, s))
# each row found once on its page (segments of a page together)
count = collections.Counter()
page = None
for b in B:
    for s, f in b['segs']:
        if s.startswith('\x00PB:'):
            page = s[4:]
            continue
        for p, old, new, _ in rows:
            if p == page:
                count[(p, old)] += s.count(old)
with open(sys.argv[2], 'w', encoding='utf-8') as out:
    seen = set()
    for p, old, new, s in rows:
        if (p, old) in seen:
            continue
        seen.add((p, old))
        flag = '' if count[(p, old)] == 1 else f'\t# found {count[(p, old)]} times'
        out.write(f'{p}\t{old}\t{new}{flag}\n')
print(len(seen), 'rows', file=sys.stderr)
