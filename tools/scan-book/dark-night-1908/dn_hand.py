"""dn_hand.py: the parts of the 1908 Dark Night set by hand from the page images
(half-title, imprimatur, title page, contents, index, imprint)."""

FRONT = '''<div1 title="Title page" id="title">
<p>THE WORKS OF<br/>ST. JOHN OF THE CROSS.</p>
<p>NIHIL OBSTAT</p>
<p><span class="sc">Henricus S. Bowden</span><br/><i>Censor Deputatus.</i></p>
<p>IMPRIMATUR</p>
<p>✠ <span class="sc">Gulielmus</span><br/><i>Episcopus Arindelensis</i><br/><i>Vicarius Generalis.</i></p>
<p><span class="sc">Westmonasterii</span><br/><span class="sc">Die</span> 2 <span class="sc">Martii</span>, 1908.</p>
<h1>THE<br/>DARK NIGHT OF THE SOUL</h1>
<p>BY</p>
<p>ST. JOHN OF THE CROSS</p>
<p>TRANSLATED BY</p>
<p>DAVID LEWIS</p>
<p>WITH CORRECTIONS AND INTRODUCTORY ESSAY<br/>BY</p>
<p>BENEDICT ZIMMERMANN, O.C.D.</p>
<p><i>Of St. Luke’s, Wincanton.</i></p>
<p>LONDON:<br/>THOMAS BAKER.<br/>MCMVIII.</p>
</div1>
'''

SIGNATURE = '''<p><span class="sc">Fr. Benedict Zimmerman</span>, O.C.D.</p>
<p><i>St. Luke’s Priory, Wincanton,</i><br/><i>May 1st, 1907.</i></p>
'''

# (page of the contents, book heading or None, [(chapter, description, page)])
CONTENTS = [
    ('xxi', 'I', [
        ('CHAPTER I.', 'Of the imperfections of beginners', '5'),
        ('CHAPTER II.', 'Of some spiritual imperfections to which beginners are liable in the matter of pride', '7'),
        ('CHAPTER III.', 'Of the imperfections of avarice, in the spiritual sense', '13'),
        ('CHAPTER IV.', 'Of the imperfection of luxury, spiritually understood', '16'),
        ('CHAPTER V.', 'Of the imperfections of anger', '21'),
        ('CHAPTER VI.', 'Of the imperfections of spiritual gluttony', '22'),
        ('CHAPTER VII.', 'Of the imperfections of envy and spiritual sloth', '27'),
        ('CHAPTER VIII.', 'Explanation of the dark night', '30'),
        ('CHAPTER IX.', 'Of the signs by which it may be known that the spiritual man is walking in the way of this night or purgation of sense', '34'),
    ]),
    ('xxii', None, [
        ('CHAPTER X.', 'How they are to conduct themselves who have entered the dark night', '41'),
        ('CHAPTER XI.', 'Explanation of the second line of the first stanza', '45'),
        ('CHAPTER XII.', 'Of the benefits of the night of sense', '49'),
        ('CHAPTER XIII.', 'Of other benefits of the night of sense', '57'),
        ('CHAPTER XIV.', 'The last line of the first stanza explained', '64'),
    ]),
    (None, 'II', [
        ('CHAPTER I.', 'The second night; that of the spirit. When it begins', '68'),
        ('CHAPTER II.', 'Of certain imperfections of proficients', '71'),
        ('CHAPTER III.', 'Introduction', '74'),
        ('CHAPTER IV.', 'The explanation of the first stanza', '77'),
        ('CHAPTER V', 'The dim contemplation is not a night only, but pain and torment also for the soul', '78'),
        ('CHAPTER VI.', 'Of other sufferings of the soul in this night', '83'),
        ('CHAPTER VII', 'The same subject continued. Other afflictions and trials of the will', '88'),
    ]),
    ('xxiii', None, [
        ('CHAPTER VIII.', 'Other trials of the soul in this state', '95'),
        ('CHAPTER IX.', 'How this night enlightens the mind, though it brings darkness over it', '100'),
        ('CHAPTER X.', 'Explanation of this purgation by a comparison', '108'),
        ('CHAPTER XI.', 'A vehement passion of divine love the fruit of these sharp afflictions of the soul', '113'),
        ('CHAPTER XII.', 'How this awful night is like purgatory. How the divine wisdom illuminates men on earth with that light in which the angels are purified and enlightened in heaven', '118'),
        ('CHAPTER XIII.', 'Other sweet effects of the dark night of contemplation', '122'),
        ('CHAPTER XIV.', 'The last lines of the first stanza explained', '129'),
        ('CHAPTER XV.', 'Explanation of the second stanza', '132'),
        ('CHAPTER XVI.', 'How the soul journeys securely in darkness', '133'),
        ('CHAPTER XVII.', 'The dim contemplation is secret', '142'),
        ('CHAPTER XVIII.', 'How this secret wisdom is also a ladder', '149'),
        ('CHAPTER XIX.', 'The mystic ladder has ten degrees', '152'),
        ('CHAPTER XX.', 'Of the other degrees', '158'),
        ('CHAPTER XXI.', 'The meaning of ‘disguised.’ The colours in which the soul disguises itself in this night', '162'),
    ]),
    ('xxiv', None, [
        ('CHAPTER XXII.', 'The third line of the second stanza', '169'),
        ('CHAPTER XXIII.', 'The wonderful hiding-place of the soul, which the devil cannot enter', '170'),
        ('CHAPTER XXIV.', 'The last line of the second stanza', '178'),
        ('CHAPTER XXV.', 'Third stanza', '181'),
    ]),
]

BOOKS = {'I': ('BOOK I.', 'OF THE NIGHT OF SENSE.'), 'II': ('BOOK II.', 'OF THE NIGHT OF THE SPIRIT.')}


def contents():
    out = ['<div1 title="Contents" id="contents">']
    first = True
    for page, book, rows in CONTENTS:
        if page:
            out.append(f'<pb n="{page}"/>')
        if first:
            out.append('<h2>CONTENTS.</h2>')
            out.append('<h3>THE DARK NIGHT OF THE SOUL.</h3>')
            first = False
        if book:
            a, b = BOOKS[book]
            out.append(f'<h3>{a}<br/>{b}</h3>')
        out.append('<table>')
        if page:
            out.append('<tr><th></th><th></th><th>PAGE</th></tr>')
        for ch, desc, pg in rows:
            out.append(f'<tr><td>{ch}</td><td>{desc}</td><td>{pg}</td></tr>')
        out.append('</table>')
    out.append('</div1>')
    return '\n'.join(out) + '\n'


# the index as printed (pp. 185–187); "——" lines repeat the heading above
INDEX = {
    '185': '''Angels, the ministry of, 119.
Anger, imperfections of, 21.
Aridity, the purgative, 35; cause of, 36; benefit of, 59, 62, 86.
Attachment to trifles, 14.
Avarice, spiritual, 13; imperfections of, 13, 57.
Beginners, state of, 5; weak in virtue, 7; subject to pride, 8; imperfections of, 9; readiness of, to teach others, 12; childishness of, 12; impatience of, 22; disobedient to their directors, 23 delusions of, in the matter of prayer, 26.
Blasphemy, spirit of, 65.
Blessedness, 118.
Blessings, three, of the spiritual night, 181.
Burning of the soul, 109, 114; effects of, 116; not always felt, 121.
Charity, robe of, 166; effects of, 168.
Contemplation, commencement of, 37; effects of, 40, 76, 78, 80, 86, 122, 138; not granted to all spiritual persons, 119; nature of, 44; dark night of, 69; a ray of darkness, 80, 139; painfulness of, 80; light of, 100, 101; secret, 146; called a ladder, 151.
Devotion, sensible, 22–27.
Dionysius, St., 80.
Disguise of the soul, 162.
Disturbances, caused by the evil spirit, 173.
Ecstasies, source of, 70.
Egypt, fleshpots of, 101.
Envy, holy, 27.
Escape of the soul, 131.
Faith, robe of, 164; effects of, 167.
Fear of God, 59, 73.''',
    '186': '''Fervour of Beginners, 10.
Fire of contemplation, 108.
Friendship, spiritual, 19.
Giddiness, spirit of, 65.
Gluttony, spiritual, 22, 58.
Hope, robe of, 165; effects of, 167.
Humility, effects of, 56.
Illumination of the angels, 120.
Imperfections of beginners, 5.
Job, trials of, 53.
Knowledge of self, 51, 55.
Ladder, the secret, 132, 149; the ten steps of, 152–162.
Love, two kinds of, 20; reverential, 124; degrees of contemplation, 152.
Lukewarmness, 35.
Luxury, spiritual, 16; effects of, 19; correction of, 58.
Mary Magdalene, 125.
Meditation, when to be abandoned, 43; on the Life of Christ, 44.
Melancholy, 19, 35.
Miracles, false, 174.
Mortification, fruits of, 63.
Neighbour, love of, 56.
Night, the dark, effects of, 20, 30; two kinds of, 31.
—— of sense, 33; tests of, 34; troubles of, 41; benefits of, 47, 59;
—— entered by few, 48; brings with it the knowledge of God, 54;
—— duration of, 66.
Night of the spirit, 31, 32; entered by few, 64; beginnings of, 68; effects of, 76, 117, 135; pains of, 83; misery of the soul in, 92; duration of, 93; pains of, greater than those of the night of sense, 123; blessings of, 131, 137, 169, 181.
Obedience, 23.
Pains of the soul in contemplation, 96, 105.
Patience, 59.''',
    '187': '''Perfection, true, 15; conditions of, 150.
Presence of God, 122.
Proficients, sweetness of, 69; certain imperfections of, 71, 75; why spiritual sweetness was granted to, 74.
Purgation, distress of the soul in its, 94.
Purgatory in this life, 87, 161; how the souls suffer in, 110.
Rachel, 126.
Recollection, interior effects of, on the memory, 97.
Reverence, 52.
Satan, buffetings of, 18; delusions of, 72; works through the senses, 170, 171; why allowed to disquiet souls, 172–175.
Self-delusion of beginners, 8, 23.
Sloth, spiritual, 27.
Soul, the cause of the errors of, 133.
Spirit, liberty of, 62, 63, 70.
Strong, the trials of, 66.
Submission of the will, 28.
Sufferings, advantages of, 138.
Sweetness, spiritual, 21; how corrected, 57; from God, 61.
Teresa, St., writings of, 12.
Theology, mystic, 78; enlightens the understanding, 121; infused by love, 143; hides the soul, 146.
Thirst, the living, 46.
Tobias, 103.
Touches, divine, 82, 176.
Union, the divine, requisites for, 103; effects of, 179.
Vexation, 53.
Waters, the dark, 139, 141.
Way, the illuminative, 64.
Weak, the trials of, 66.
Wisdom, the divine, 79, 119; secret, 143; effects of, 144; inexplicable, 144, 147; a ladder, 149.
Zeal, indiscreet, 21.''',
}


def index():
    out = ['<div1 title="Index" id="index">', '<pb n="183"/>', '<h2>INDEX.</h2>']
    for pg, text in INDEX.items():
        out.append(f'<pb n="{pg}"/>')
        for line in text.split('\n'):
            out.append(f'<p>{line}</p>')
    out.append('<p>W. C. Hemmons, Central Printing Works, Bristol.</p>')
    out.append('</div1>')
    return '\n'.join(out) + '\n'
