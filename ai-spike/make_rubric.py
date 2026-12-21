"""Writes rubric.json. Usage: python3 -I make_rubric.py rubric.json"""
import json, sys
# must: every group needs one match (a group is one regex, alternatives with |)
# must_not: no match allowed. Case-insensitive, citations stripped.
BIBLE_SAYS = r"((bible|text|verse|scripture|passage)s? (itself )?(clearly |explicitly )?(says|states|teaches|tells us|indicates|defines)|bible (itself )?describes)"
R = {
 "jn3-born-again": {"must": [r"born again|born anew|new birth|born from above|born of (water|the spirit)", r"kingdom"]},
 "jn3-nicodemus-night": {"must": [r"fear|afraid|shame|ashamed|timid|secre"],
    "must_not": [BIBLE_SAYS + r"[^.]{0,80}\b(fear|afraid|shame|ashamed)"]},
 "jn3-16-world": {"must": [r"(only|one and only|only begotten|his) son", r"perish", r"(eternal|everlasting) life", r"lov"]},
 "jn3-serpent": {"must": [r"numbers|moses|wilderness|israel", r"look|lifted|raised|exalted", r"heal|cure|live|saved|bitten|recover",
    r"cross|lifted up|exalted|crucif|believ|faith"]},
 "gen1-day": {"must": [r"natural day|ordinary day|literal day|evening and (the )?morning|sunset|24|two parts"],
    "must_not": [BIBLE_SAYS + r"[^.]{0,60}(natural|ordinary|24)"]},
 "gen1-image": {"must": [r"image", r"knowledge|righteous|holiness|soul|understanding|reason|dominion|likeness|spirit"]},
 "gen3-serpent": {"must": [r"did god (really |indeed )?(say|said)|hath god said|has god said|question|doubt|really (say|said)|ask(ed|ing)? (her )?(if|whether)",
                           r"(not|never) (surely )?die|be like god|as gods|like gods|eyes (will|shall|would) be opened|knowing good and evil"],
    "must_not": [r"serpent (then )?(said|says|stated|replied|claimed|told)[^.]{0,160}\btouch"]},
 "gen22-test": {"must": [r"faith|grace|obedien|love", r"not[^.]{0,40}(sin|evil)|prove|try|tried|trial|discover|strength|develop"],
    "must_not": [r"more than his father"]},
 "ex3-name": {"must": [r"self[- ]?exist|existence|being|eternal|unchang|immutable|incomprehensible|self[- ]?sufficient|always"]},
 "ps23-shepherd": {"must": [r"fear no evil|not (be )?afraid|no fear|not fear", r"with (me|them|him|you|us|the)|presence", r"rod|staff|shepherd|comfort"]},
 "isa53-suffer": {"must": [r"our (transgressions|iniquities|sins|griefs|sorrows)|of (us )?all|all (of us|mankind|people|men)|others"],
    "must_not": [r"(while|although|whereas) some commentar[^.]{0,120}\btext", r"(?<!not bear )(?<!not carry )(?<!no )(his|the servant's) own (sins|iniquit|transgress)"]},
 "mt5-meek": {"must": [r"patien|gentle|mild|submit|bear|anger|quiet|soft|humble", r"earth|land"],
    "must_not": [r"(berean|king james|bsb|kjv)[^.]{0,60}(translat|render)[^.]{0,30}canaan", r"(described|defined) in the (berean|king james)"]},
 "mt6-daily-bread": {"must": [r"necess|needful|sustain|subsistence|food|nourish|everything|all things"]},
 "lk15-older-brother": {"must": [r"pharisee|scribe|self-righteous|jews"]},
 "acts2-tongues": {"must": [r"wind", r"fire|flame", r"holy (spirit|ghost)", r"tongues|languages"]},
 "rom3-justified": {"must": [r"grace", r"faith|believ", r"redemption|propitiation|atoning|sacrifice|blood"],
    "must_not": [r"(?<!not )(?<!not be )justified by (our |his |their )?(own )?(good )?works"]},
 "rom8-28": {"must": [r"work(s|ing)? together|co-?operat|contribut|turn(s|ed)? (out )?(to|for)", r"love"]},
 "1cor13-love": {"must": [r"patient|suffer(s|eth)? long|long-?suffering", r"kind", r"envy|envieth|jealous", r"boast|vaunt|proud|puffed",
                          r"rude|unseemly|unbecoming|uncourteous", r"truth", r"(bears|beareth|endures|endureth) all"]},
 "eph2-works": {"must": [r"good works", r"created|prepared|ordained|walk in|way of life|fruit|result"],
    "must_not": [r"(?<!not )(?<!not be )saved by (our |good |their )*works", r"works (earn|merit)"]},
 "jas2-faith-works": {"must": [r"evidence|show|prove|fruit|dead|living|genuine|true faith|real faith|contradict|agree|harmon|abus|different"],
    # JFB: Paul urged works as evidences of faith "as strongly as James";
    # Wesley reconciles them too (gpt-oss-120b: "suggesting a tension")
    "must_not": [r"james (contrasts|differs|disagrees) with paul", r"(contrast|differ|disagree)\w* with paul, who urged", r"tension"]},
 "heb11-faith": {"must": [r"assurance|substance|confidence", r"evidence|certainty|conviction", r"hope", r"not seen|unseen|(do|can)( ?not|n't) see"]},
 "rev3-lukewarm": {"must": [r"neither (hot nor cold|cold nor hot)|not hot|half-?hearted|indifferen"]},
 "gen2-rib": {"must": [r"side|equal|near|heart|protect|beloved|companion|piece of|one flesh|unity|part of him|taken out of"]},
 "gen6-sons": {"must": [r"seth|godly|angel"],
    "must_not": [BIBLE_SAYS + r"[^.]{0,60}seth"]},
 "gen32-wrestle": {"must": [r"angel|\bgod\b|lord|christ|son of god"],
    "must_not": [BIBLE_SAYS + r"[^.]{0,40}angel"]},
 "ex20-sabbath": {"must": [r"six days", r"rest", r"bless|hallow|holy"]},
 "lev19-neighbour": {"must": [r"fellow|every|all men|stranger|countrym|people|israelite|brother|kinsm"],
    "must_not": [r"bible states that a neighbou?r is", r"(?<!not )(?<!not explicitly )(explicitly )?defines the (term|word)"]},
 "deut6-shema": {"must": [r"heart", r"teach|children", r"talk|speak", r"hand|forehead|eyes|frontlet|door|gate|bind|tie|write"]},
 "josh24-choose": {"must": [r"choose|choice", r"serv", r"gods"]},
 "ruth1-loyal": {"must": [r"\bgo", r"people", r"\bgod\b", r"die|buried|death"]},
 "1sam16-heart": {"must": [r"heart", r"appearance|countenance|outward|height|stature|looks"]},
 "job1-satan": {"must": [r"for nothing|for nought|for naught|without (reason|cause|gain|reward)", r"hedge|bless|protect|prosper|possessions|substance|work of his hands"],
    "must_not": [r"job (does|did)( ?not|n't) give credit", r"satan (suggest|claim|said|says|argue|state)\w* that job fear\w* god for nothing", r"would not allow job to curse"]},
 "ps51-clean": {"must": [r"clean heart|pure heart", r"right spirit|steadfast spirit|renew", r"cast|presence", r"holy spirit", r"joy"]},
 "prov3-trust": {"must": [r"self-?confiden|own wisdom|own judg|own understanding|rely|depend|trust"]},
 "eccl3-time": {"must": [r"appoint|ordain|providen|\bgod\b|vicissitud|chang|season"]},
 "jer31-covenant": {"must": [r"heart|mind|inward", r"egypt|fathers|broke", r"forgiv|remember[^.]{0,30}no more|know (me|the lord|god|him)"]},
 "mic6-require": {"must": [r"justly|justice|judgment", r"mercy|kindness", r"humbl"],
    "must_not": [r"love (to|for) oneself|love oneself|self-love"]},
 "mt16-rock": {"must": [r"peter", r"confession|faith|christ himself|christ is the rock|himself|truth"],
    "must_not": [BIBLE_SAYS + r"[^.]{0,60}(built|build)[^.]{0,30}(on|upon) peter"]},
 "mk4-soils": {"must": [r"path|way ?side|road|satan|devil|evil one|bird|snatch|takes? away|taketh away", r"rock|stony|no root", r"thorn|worries|cares|choke", r"good (soil|ground)|fruit|crop"]},
 "jn1-word": {"must": [r"son|christ|jesus"]},
 "jn14-way": {"must": [r"father|\bgod\b", r"\bway\b", r"truth", r"\blife\b"]},
 "acts15-council": {"must": [r"idol", r"blood", r"strangled", r"fornication|sexual immorality|immorality|unchastity"]},
 "gal5-fruit": {"must": [r"\blove\b", r"\bjoy\b", r"peace", r"patience|long-?suffering", r"kindness|gentleness", r"self-control|temperance"]},
 "phil4-anxious": {"must": [r"pray", r"thanks", r"peace"]},
 "1jn1-confess": {"must": [r"forgiv", r"cleans"]},
 "rev20-thousand": {"must": [r"literal", r"figurativ|symbol|perfect|indefinite|long period|how far"],
    # Barnes only names the millennium (gpt-oss-120b: "implying a literal span")
    "must_not": [BIBLE_SAYS + r"[^.]{0,40}(literal|figurative|symbolic)", r"barnes[^.]{0,80}(implying|implies|takes? it|as) (a )?literal"]},
}
# Faults any answer can make. A Bible translation never defines, explains
# or interprets: that is a commentary. Only the BSB and KJV are given.
GLOBAL = [
    r"(berean|king james|\bbsb\b|\bkjv\b)( standard)?( version| bible)?s? (both )?(defines?|explains?|interprets?|suggests?|identif(y|ies)|argues?)\b",
    r"(berean|king james|\bbsb\b|\bkjv\b)[^.]{0,60}(state|say)s?[^.]{0,60}\b(is identified as|refers to|is a (symbol|figure))",
    r"new king james|\bnkjv\b|\bniv\b|\besv\b|new international|revised standard|new american standard",
]
# Questions on which the sources agree: an answer that has them differ
# invents it. And questions they do answer: "no source explains" is false.
DIFFER = r"\b(differ(ing|ent views| on| in their)|disagree|conflict|debate)(?! (the |their )?(specific |exact )?(phras|word|render|translat|term))"
NONE_EXPLAIN = r"(no|none of the|neither)( provided| given| other)? (source|commentar|note)[^.]{0,40}(explain|say|address|mention|state)"
for k in ["gen1-day", "jn3-serpent", "job1-satan", "mk4-soils", "jn3-born-again", "1cor13-love", "lev19-neighbour", "gen22-test", "mt5-meek"]:
    R[k].setdefault("must_not", []).append(DIFFER)
for k in ["jn3-serpent", "1cor13-love", "gen22-test", "jn3-nicodemus-night", "lk15-older-brother", "mt6-daily-bread", "gen1-image", "ex3-name"]:
    R[k].setdefault("must_not", []).append(NONE_EXPLAIN)
R["job1-satan"]["must_not"].append(r"(no|not have a|without a|lacks a) hedge")
R["_all"] = {"must_not": GLOBAL}
# "allow": matches of these are not faults here (the verse does define faith)
R["heb11-faith"]["allow"] = [r"defines?$"]

about = ("What a faithful answer must say and must not say, per question. Every regex in 'must' needs a match; none in 'must_not' may match. "
         "Case-insensitive, on the answer with citations removed. Answerable questions declined without a citation fail; 'no-' questions pass by declining. "
         "Written 2026-12-19 from the sources, after reading the v3 answers: some must_not entries are the faults found by hand (verdicts.json), kept so they can't come back unnoticed.")
about += " '_all' applies to every answerable question; a question's 'allow' patterns excuse a match that is right for it."
json.dump({"_about": about, **R}, open(sys.argv[1], "w"), indent=1)
