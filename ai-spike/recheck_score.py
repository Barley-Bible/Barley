"""Scores `ai-spike recheck --model` runs against the hand verdicts.
Usage: python3 -I recheck_score.py verdicts.json results/"""
import json, sys
v = json.load(open(sys.argv[1]))
for m in ["gemma-4-E2B-it", "Qwen3.5-4B", "Qwen3.5-2B"]:
    wrong = set(v.get(f"v3-3000-{m}-Q4_K_M.json", {}))
    try: r = json.load(open(f"{sys.argv[2]}/recheck-judge-{m}.json"))
    except FileNotFoundError: continue
    rules = {
        "judge NO": lambda s: s["judged"] and s["verdict"] is False,
        "judge unclear": lambda s: s["judged"] and s["verdict"] is None,
        "words <0.4 or gap>0.3": lambda s: s["support"] is not None and (s["support"] < 0.4 or (s["elsewhere"] and s["elsewhere"][1] - s["support"] > 0.3)),
        "words <0.6, then judge NO": lambda s: s["judged"] and s["verdict"] is False and s["support"] < 0.6,
        "judge NO or words <0.3": lambda s: s["judged"] and (s["verdict"] is False or s["support"] < 0.3),
    }
    n = sum(s["judged"] for a in r["answers"] for s in a["sentences"])
    print(f"{m}: {n} sentences judged, {r['summary']['mean_judge_s']:.1f} s each")
    for name, f in rules.items():
        fl = {a["id"] for a in r["answers"] if any(f(s) for s in a["sentences"])}
        ns = sum(f(s) for a in r["answers"] for s in a["sentences"])
        print(f"   {name:26} answers {len(fl):2}/53 sentences {ns:3}  caught {len(wrong & fl)}/{len(wrong)}  missed {sorted(wrong - fl)}")
    for a in r["answers"]:
        if a["id"] in wrong:
            for s in a["sentences"]:
                if s["judged"]: print("      ", a["id"], "YES" if s["verdict"] else "NO " if s["verdict"] is False else "?  ", s["text"][:100])
