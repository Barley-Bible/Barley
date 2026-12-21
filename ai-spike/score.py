"""Scores answers against rubric.json (what each must and must not say),
and compares the scores with the hand verdicts where a run has them.

Usage: python3 -I score.py [-v] results/v3-3000-*.json
  -v  print why each answer failed
"""
import json
import os
import re
import sys

here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here)
from summarize import declined  # noqa: E402

RUBRIC = {k: v for k, v in json.load(open(os.path.join(here, "rubric.json"))).items() if not k.startswith("_")}
VERDICTS = json.load(open(os.path.join(here, "verdicts.json")))
ALL = json.load(open(os.path.join(here, "rubric.json")))["_all"]["must_not"]
CITE = re.compile(r"\[\d+(?:\s*[-–,]\s*\d+)*\](?:\s*[-–]\s*\[\d+\])?")


def plain(answer):
    a = CITE.sub("", answer).replace("’", "'").replace("‘", "'").replace("“", '"').replace("”", '"')
    return re.sub(r"\s+", " ", a).lower()


def score(r):
    """(what it says that it must not, what it leaves out), or None for
    questions the harness already scores (declining)."""
    if r["id"].startswith("no-") or (declined(r) and not r.get("cited")):
        return None
    rule = RUBRIC.get(r["id"])
    if rule is None:
        raise SystemExit(f"{r['id']}: no rubric")
    a = plain(r["answer"])
    allow = rule.get("allow", [])
    said = [m.group(0) for p in rule.get("must_not", []) + ALL if (m := re.search(p, a)) and not any(re.search(x, m.group(0)) for x in allow)]
    missing = [p for p in rule.get("must", []) if not re.search(p, a)]
    return said, missing


def main():
    args = [a for a in sys.argv[1:] if a != "-v"]
    verbose = "-v" in sys.argv
    print("| run | answers scored | wrong (says what it must not) | incomplete (leaves out what it must say) | wrong by hand | of those, rubric: wrong / incomplete / passed |")
    print("|---|---|---|---|---|---|")
    for path in args:
        d = json.load(open(path))
        name = os.path.basename(path)
        hand = VERDICTS.get(name)
        scored = {r["id"]: s for r in d["results"] if (s := score(r)) is not None}
        wrong = {k for k, (said, _) in scored.items() if said}
        incomplete = {k for k, (said, missing) in scored.items() if missing and not said}
        if hand is None:
            h = ("-", "-")
        else:
            hs = set(hand) & set(scored)
            h = (len(hs), f"{len(hs & wrong)} / {len(hs & incomplete)} / {len(hs - wrong - incomplete)}")
        print(f"| {name.replace('-Q4_K_M.json', '')} | {len(scored)} | {len(wrong)} | {len(incomplete)} | {h[0]} | {h[1]} |")
        if verbose:
            for k, (said, missing) in scored.items():
                if said or missing:
                    tag = " (hand: wrong)" if hand and k in hand else ""
                    why = "; ".join([f"says {x!r}" for x in said] + [f"leaves out /{x}/" for x in missing])
                    print(f"    {k}{tag}: {why}")


if __name__ == "__main__":
    main()
