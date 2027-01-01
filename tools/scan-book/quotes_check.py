"""quotes_check.py XML: closing single quotes with no opening one before them in their paragraph, after a
stop or before a lowercase word (specks the OCR read as quotes, or opening quotes it lost), with their page.
A plural's apostrophe (`souls’ good`) is not listed. Notes are left out."""
import re, sys
x = open(sys.argv[1]).read()
x = re.sub(r'<note>.*?</note>', '', x, flags=re.S)
pg = '?'
for m in re.finditer(r'<pb n="([^"]+)"/>|<(p|l|h4)>(.*?)</\2>', x, flags=re.S):
    if m.group(1):
        pg = m.group(1); continue
    t = re.sub(r'<(?!pb)[^>]+>', '', m.group(3))
    open_ = False
    for k, c in enumerate(t):
        if c == '‘':
            open_ = True
        elif c == '’' and k > 0:
            after_stop = t[k - 1] in '.,;:!?—'
            mid = t[k - 1].isalpha() and t[k - 1] != 's' and t[k + 1:k + 3][:1] == ' ' and t[k + 2:k + 3].islower()
            if (after_stop or mid) and not open_:
                pbs = re.findall(r'<pb n="([^"]+)"/>', t[:k])
                print(pbs[-1] if pbs else pg, '|', re.sub(r'<pb[^>]+>', '', t[max(0, k - 80):k + 20]).replace('\n', ' '))
            if after_stop or mid:
                open_ = False
    last = re.findall(r'<pb n="([^"]+)"/>', m.group(3))
    if last: pg = last[-1]
