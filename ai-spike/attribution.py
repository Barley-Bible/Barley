"""Check names in answers against what each sentence cites.

A sentence that names a resource ("Wesley says…", "the KJV…") must cite
that resource; naming a Bible or work that wasn't given at all (NIV,
"New King James") is an invention.

Usage: python3 -I attribution.py results/laptop-*.json
"""
import json
import re
import sys

NAMES = {
    "BARNES": [r"\bBarnes\b"],
    "JFB": [r"\bJFB\b", r"\bJamieson\b", r"\bFausset\b"],
    "Wesley": [r"\bWesley\b"],
    "MHCC": [r"\bHenry\b", r"\bMHCC\b"],
    "BSB": [r"\bBSB\b", r"\bBerean\b"],
    "KJV": [r"(?<!New )\bKJV\b", r"(?<!New )\bKing James\b"],
}
INVENTED = [r"\bNew King James\b", r"\bNKJV\b", r"\bNIV\b", r"\bESV\b", r"\bNASB\b", r"\bNew American Standard\b",
            r"\bRSV\b", r"\bNRSV\b", r"\bNew International\b", r"\bEnglish Standard\b", r"\bNLT\b", r"\bClarke\b", r"\bGill\b",
            r"\bCalvin\b", r"\bSpurgeon\b"]


def sentences(text):
    return [s for s in re.split(r"(?<=[.!?])\s+(?=[A-Z\[*\"“])|\n+", text) if s.strip()]


def check(r):
    res = {}
    for s in r["sources"]:
        m = re.match(r"\[(\d+)\] (\S+)", s)
        res[int(m.group(1))] = m.group(2)
    given = set(res.values())
    problems = []
    for s in sentences(r["answer"]):
        cites = {res.get(int(n)) for n in re.findall(r"\[(\d+)\]", s)}
        for name, pats in NAMES.items():
            if any(re.search(p, s) for p in pats):
                if name not in given:
                    problems.append(f"names {name}, not given: {s[:120]}")
                elif cites and name not in cites:
                    problems.append(f"names {name}, cites {sorted(c for c in cites if c)}: {s[:120]}")
        for p in INVENTED:
            if re.search(p, s):
                problems.append(f"invented {p}: {s[:120]}")
    return problems


for path in sys.argv[1:]:
    d = json.load(open(path))
    rs = d["results"]
    bad = [(r["id"], p) for r in rs for p in check(r)]
    named = sum(1 for r in rs if any(re.search(p, r["answer"]) for ps in NAMES.values() for p in ps))
    s = d["summary"]
    print(f"## {s['model']} v{s.get('version', 1)} {s.get('budget', 6000)}: {len({i for i, _ in bad})} answers with misattributions; {named} name a work")
    for i, p in bad:
        print(f"- {i}: {p}")
    print()
