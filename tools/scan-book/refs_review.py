"""refs_review.py XML KJV.sheaf SHEAF OUT.tsv: the Scripture references in a book's notes (the Dark Night's, the Ascent's), in the
Douay's names and the Vulgate's numbers, turned into the KJV's, with the words the text quotes and the
KJV verses beside them, for reading. Columns: note, cited, osis (KJV), score, quote, KJV text."""
import sys, re, subprocess, json

XML, KJV, SHEAF, OUT = sys.argv[1:5]
x = open(XML).read()
BOOKS = {'Gen': 'Gen', 'Ex': 'Exod', 'Exod': 'Exod', 'Numb': 'Num', 'Deut': 'Deut', 'Esth': 'Esth', 'Job': 'Job', 'Ps': 'Ps', 'Prov': 'Prov',
         'Cant': 'Song', 'Is': 'Isa', 'Jerem': 'Jer', 'Lam': 'Lam', 'Lament': 'Lam', 'Ezech': 'Ezek', 'Dan': 'Dan', 'Os': 'Hos', 'Jon': 'Jonah',
         'Habac': 'Hab', 'S. Matt': 'Matt', 'St. Matt': 'Matt', 'S. Luke': 'Luke', 'St. Luke': 'Luke', 'S. John': 'John', 'St. John': 'John',
         'Acts': 'Acts', 'Rom': 'Rom', '1 Cor': '1Cor', '2 Cor': '2Cor', 'Ephes': 'Eph', 'Phil': 'Phil', 'Philipp': 'Phil', '1 Thess': '1Thess',
         'Heb': 'Heb', '1 S. Pet': '1Pet', '1 St. John': '1John', 'Apoc': 'Rev',
         # the Ascent's (the Douay's four books of Kings are the KJV's Samuel and Kings)
         'Genes': 'Gen', 'Gen': 'Gen', 'Num': 'Num', 'Levit': 'Lev', 'Deuter': 'Deut', 'Josue': 'Josh', 'Jos': 'Josh', 'Judg': 'Judg', 'Judges': 'Judg',
         '1 Kings': '1Sam', '2 Kings': '2Sam', '3 Kings': '1Kgs', '4 Kings': '2Kgs', '2 Paral': '2Chr', 'Psal': 'Ps', 'Jer': 'Jer', 'Ezek': 'Ezek',
         'Mich': 'Mic', 'S. Mark': 'Mark', 'St. Mark': 'Mark', 'St. Matth': 'Matt', '1 Co': '1Cor', 'Galat': 'Gal', 'Gal': 'Gal', 'Coloss': 'Col',
         'Hebr': 'Heb', 'S. James': 'Jas', '2 St. Pet': '2Pet', '2 S. Pet': '2Pet', 'Judith': None,
         # the Living Flame's
         'Isa': 'Isa', 'Psalm': 'Ps', 'Hab': 'Hab', 'Ruth': 'Ruth', '1 St. Pet': '1Pet', 'St. James': 'Jas', 'St. Jam': 'Jas',
         'Tobias': None, 'Bar': None, '2 Mac': None,
         # not in the KJV's numbering: cited, never linked
         'Wisd': None, 'Sap': None, 'Eccles': None, 'Ecclus': None, 'Tob': None, 'Baruch': None}
ROMAN = {'i': 1, 'v': 5, 'x': 10, 'l': 50, 'c': 100}
def roman(s):
    n = 0
    for a, b in zip(s, s[1:] + ' '):
        v = ROMAN[a]
        n += -v if b != ' ' and ROMAN.get(b, 0) > v else v
    return n
bk = '|'.join(sorted((re.escape(k) for k in BOOKS), key=len, reverse=True))
REF = re.compile(rf'\b(?P<book>{bk}|Ibid|Ib)\.? (?P<ch>[ivxlc]+)\.,?(?P<rest>(?: ?\d+(?:[—–-]\d+)?,?)*)|\b(?P<ib>Ib|Is)\. (?P<v>\d+)\.|(?<=; )(?P<ch2>[ivxlc]+)\.(?P<rest2>(?: ?\d+(?:[—–-]\d+)?,?)*)')

def vulg_ps(c, v):
    """the Vulgate's psalm and verse → the Hebrew's"""
    if c <= 8 or c >= 148: return c, v
    if c == 9: return (9, v) if v <= 21 else (10, v - 21)
    if c <= 112: return c + 1, v
    if c == 113: return (114, v) if v <= 8 else (115, v - 8)
    if c == 114: return 116, v
    if c == 115: return 116, v + 9
    if c <= 145: return c + 1, v
    if c == 146: return 147, v
    if c == 147: return 147, v  # the Douay numbers its verses 12–20, as the Hebrew's

WLC = KJV.replace('library/kjv.sheaf', 'wlc.sheaf')
def heb2kjv(book, c, v):
    r = subprocess.run([SHEAF, 'map', '--from', 'bible.wlc', '--to', 'bible.kjv', WLC, f'{book}.{c}.{v}'], capture_output=True, text=True)
    m = re.search(r'-> bible\.kjv (\w+)\.(\d+)\.(\d+)', r.stdout)
    return (int(m.group(2)), int(m.group(3))) if m else (c, None)

def kjv(osis):
    r = subprocess.run([SHEAF, 'verse', KJV, osis], capture_output=True, text=True)
    return r.stdout.split('\n', 1)[1].strip() if r.returncode == 0 else None

def words(s):
    return set(w for w in re.findall(r"[a-z]+", s.lower()) if len(w) > 2 and w not in {'the', 'and', 'that', 'thou', 'thy', 'thee', 'for', 'unto', 'with', 'his', 'him', 'which', 'shall', 'have', 'hath', 'not', 'are', 'was', 'they', 'them', 'from', 'all', 'but', 'will', 'who', 'this', 'into', 'upon'})

rows = []
prev = None  # the last book and chapter cited
for k, m in enumerate(re.finditer(r'<note>(.*?)</note>', x, re.S)):
    note = re.sub(r'<[^>]+>', '', m.group(1))
    before = re.sub(r'<note>.*?</note>', '', x[max(0, m.start() - 1500):m.start()], flags=re.S)
    before = re.sub(r'<[^>]+>', '', before)
    q = re.findall(r'‘([^‘’]{3,})’?\W*$', before) or re.findall(r'[“]([^“”]{3,})”?\W*$', before)
    quote = (q[-1] if q else before[-160:]).strip()
    cur = None
    for r in REF.finditer(note):
        if r.group('book') or r.group('ch2'):
            b = r.group('book')
            if b in ('Ib', 'Ibid') or b is None:
                # a chapter after a semicolon belongs to a book this note names ('Stanza i. 9; ii. 9' is none)
                if not (cur or prev) or (b is None and not cur): continue
                book = (cur or prev)[0]
            else:
                book = BOOKS[b]
                if book == 'Esth' and roman(r.group('ch')) > 10:
                    book = None  # the Vulgate's Esther x. 4 to xvi. are the Greek's additions, not in the KJV
            ch = roman(r.group('ch') or r.group('ch2'))
            rest = r.group('rest') if r.group('book') else r.group('rest2')
            vs = []
            for it in re.findall(r'\d+(?:[—–-]\d+)?', rest or ''):
                parts = re.split(r'[—–-]', it)
                vs.append((int(parts[0]), int(parts[1]) if len(parts) > 1 else None))
        else:
            if not (cur or prev): continue
            book, ch = (cur or prev)
            vs = [(int(r.group('v')), None)]
        cur = (book, ch)
        if book is None:
            rows.append((k, r.group(0), '', '', quote, '(not in the KJV)')); continue
        for a, z in (vs or [(None, None)]):
            cands = []
            if book in ('Ps', 'Jonah') and a:
                # the Douay numbers these as the Hebrew does (a psalm's title is its first verse)
                hc, hv = vulg_ps(ch, a) if book == 'Ps' else (ch, a)
                kc, kv = heb2kjv(book, hc, hv)
                kz = heb2kjv(book, *(vulg_ps(ch, z) if book == 'Ps' else (ch, z)))[1] if z else None
                cands = [(kc, kv, kz)] if kv else []
            elif book == 'Ps':
                cands = [(vulg_ps(ch, 1)[0], None, None)]
            elif book == 'Song' and a:
                # the Vulgate's Canticle: chapter 1 and 6 one verse behind the KJV's, chapter 7 one ahead
                d = 1 if ch in (1, 6) else -1 if ch == 7 and a >= 2 else 0
                cands = [(ch, a + d, z + d if z else None)]
            else:
                cands = [(ch, a, z)]
            best = None
            for c, v, zz in cands:
                osis = f'{book}.{c}' + (f'.{v}' if v else '') + (f'-{book}.{c}.{zz}' if zz else '')
                if book in ('Ps', 'Jonah') and v and zz and zz < v: osis = f'{book}.{c}.{v}-{book}.{c+1}.{zz}'
                t = kjv(f'{book}.{c}.{v}' if v else f'{book}.{c}.1')
                if t is None: continue
                sc = len(words(quote) & words(t)) / max(1, len(words(t)))
                if best is None or sc > best[1] + 0.05: best = (osis, sc, t)
            if best: rows.append((k, r.group(0), best[0], f'{best[1]:.2f}', quote, best[2]))
            else: rows.append((k, r.group(0), '?', '', quote, ''))
    if cur: prev = cur
links = {}
for k, cited, osis, *_ in rows:
    if osis and osis != '?':
        links.setdefault(str(k), {}).setdefault(cited, []).append(osis)
json.dump(links, open(OUT + '.json', 'w'), ensure_ascii=False, indent=0)
with open(OUT, 'w') as f:
    for r in rows: f.write('\t'.join(map(str, r)) + '\n')
print(len(rows))
