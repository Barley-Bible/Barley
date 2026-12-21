"""A table of the spike's results: one row per model.

Usage: python3 -I summarize.py results/laptop-*.json
"""
import json
import sys

DECLINE = ("don't answer", "do not answer", "doesn't answer", "do not contain", "does not contain", "do not mention", "does not mention", "don't mention", "doesn't mention", "not mentioned", "no information", "do not say", "don't say", "do not address", "does not address", "do not state", "does not state", "not in the sources")


def declined(r):
    a = r["answer"].lower().replace("\u2019", "'")
    return any(p in a for p in DECLINE)


def good(r):
    """The harness's verdict, with declining recognised in more wordings,
    and answers found wrong by hand (verdicts.json) not counted."""
    if r.get("hand_wrong"):
        return False
    if r["id"].startswith("no-"):
        return declined(r)
    return r["good"] and not (declined(r) and not r["cited"])


import os

here = os.path.dirname(os.path.abspath(__file__))
try:
    VERDICTS = json.load(open(os.path.join(here, "verdicts.json")))
except FileNotFoundError:
    VERDICTS = {}

def ai_cols(rs):
    """barley-ai's checker (version 3 runs): sentences naming a work they
    don't cite, quotations not in what they cite, sentences strict mode
    keeps."""
    ai = [r["ai"] for r in rs if r.get("ai")]
    if not ai:
        return "-"
    kept = sum(a["strict_kept"] for a in ai)
    total = sum(r["sentences"] for r in rs)
    return f'{sum(a["misnamed"] for a in ai)} / {sum(a["quotes_elsewhere"] + a["quotes_nowhere"] for a in ai)} / {kept}/{total}'


if __name__ == "__main__":
    rows = []
    for path in sys.argv[1:]:
        d = json.load(open(path))
        wrong = VERDICTS.get(os.path.basename(path), {})
        for r in d["results"]:
            r["hand_wrong"] = r["id"] in wrong
        s = d["summary"]
        rs = d["results"]
        answerable = [r for r in rs if not r["id"].startswith("no-")]
        refusals = [r for r in rs if r["id"].startswith("no-")]
        rows.append((
            s["model"].replace(".gguf", "").replace("-Q4_K_M", "") + (f' v{s["version"]} {s["budget"]}' if "version" in s else " v1 6000"),
            f'{s["mean_prompt_tokens"]:.0f}',
            f'{sum(good(r) for r in rs)}/{len(rs)}',
            f'{sum(good(r) for r in answerable)}/{len(answerable)}',
            f'{sum(good(r) for r in refusals)}/{len(refusals)}',
            sum(1 for r in answerable if declined(r) and not r["cited"]),
            sum(1 for r in rs if r["hand_wrong"]),
            s["bad_citations"],
            f'{s["uncited_sentences"]}/{s["sentences"]}',
            s["thinking_leaked"],
            sum(1 for r in rs if r["run"]["written_tokens"] >= 400 or r["run"].get("repeated")),
            f'{s["mean_read_per_s"]:.0f}',
            f'{s["mean_write_per_s"]:.1f}',
            f'{s["mean_first_word_s"]:.1f}',
            f'{s["peak_mb"]:.0f}',
            ai_cols(rs),
        ))
    head = ("model", "prompt tokens", "good", "answered", "declined right", "declined wrongly", "wrong by hand", "bad cites", "uncited", "thinking", "ran on or looped", "read/s", "write/s", "first word s", "peak MB", "misnamed / quotes off / strict kept")
    print("| " + " | ".join(head) + " |")
    print("|" + "---|" * len(head))
    for r in rows:
        print("| " + " | ".join(str(x) for x in r) + " |")
