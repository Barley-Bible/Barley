#!/usr/bin/env python3
"""Write the library's web page: what it holds, each with a download link.

    python3 -I tools/library-page.py SITE URL ROOT_FINGERPRINT

SITE is a repository folder whose catalogue (index.sheafindex) has just been
verified by `sheaf repo verify` (tools/publish-library.sh does that first);
this only reads it to list what's there. The page itself isn't signed: the
packs are, and are checked by whatever installs them.
"""
import html
import json
import struct
import sys

site, url, fingerprint = sys.argv[1:4]
raw = open(f"{site}/index.sheafindex", "rb").read()
# SHEAFIX, a format byte, the catalogue's length (u32, little-endian), the
# catalogue (JSON), then its signatures
if raw[:7] != b"SHEAFIX":
    sys.exit("not a Sheaf catalogue")
(n,) = struct.unpack("<I", raw[8:12])
index = json.loads(raw[12 : 12 + n].decode("utf-8"))

groups = [
    ("bible", "Bibles"),
    ("commentary", "Commentaries"),
    ("dictionary", "Dictionaries"),
    ("lexicon", "Lexicons"),
    ("book", "Books"),
]
known = {g for g, _ in groups}
packs = sorted(index["packs"], key=lambda p: p.get("resource_title", p["resource_id"]).lower())
e = html.escape


def size(n):
    return f"{n / 1e6:.1f} MB" if n >= 1e6 else f"{(n + 999) // 1000} KB"


def licence(spdx):
    if spdx == "LicenseRef-public-domain":
        return "public domain"
    return spdx


rows = []
for g, title in groups + [(None, "Other")]:
    these = [p for p in packs if (p.get("resource_profile") == g) or (g is None and p.get("resource_profile") not in known)]
    if not these:
        continue
    rows.append(f"<h2>{title}</h2>\n<table>\n<tr><th>Title</th><th>Language</th><th>Licence</th><th>Size</th><th></th></tr>")
    for p in these:
        rid = p["resource_id"]
        name = f"{rid}.sheafpack"
        rows.append(
            f'<tr><td>{e(p.get("resource_title", rid))}<br><small>{e(rid)} · {e(p.get("resource_version", ""))}</small></td>'
            f'<td>{e(p.get("resource_language", ""))}</td><td>{e(licence(p.get("license_spdx", "")))}</td>'
            f'<td>{size(p["pack_bytes"])}</td>'
            f'<td><a href="{e(p["file"])}" download="{e(name)}">Download</a></td></tr>'
        )
    rows.append("</table>")

page = f"""<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{e(index["repo_name"])}</title>
<style>
body {{ font-family: system-ui, sans-serif; max-width: 60rem; margin: 2rem auto; padding: 0 1rem; line-height: 1.45; color: #222; }}
table {{ border-collapse: collapse; width: 100%; }}
th, td {{ text-align: left; padding: .35rem .5rem; border-bottom: 1px solid #ddd; vertical-align: top; }}
small {{ color: #666; }}
code {{ background: #f3f3f3; padding: 0 .2rem; }}
</style>
<h1>{e(index["repo_name"])}</h1>
<p>A signed <a href="https://github.com/sheafpack/Sheaf">Sheaf</a> repository of Bible resources for the Barley app.
To use it, open <b>Library</b> in Barley and add <code>{e(url)}</code> under <b>Online repositories</b>.
Every file is signed. Copies of this folder (mirrors, USB sticks) are checked the same way, so any copy is as good as this one.</p>

<h2>Downloading a single resource</h2>
<p>Each resource below is a signed <code>.sheafpack</code>. Give it to Barley with <b>Library › Choose files…</b>, keep it, or pass it on: whoever opens it checks the signature.
<a href="https://github.com/sheafpack/sheaf-convert">Sheaf Converter</a> takes a Bible's pack for its verse-numbering check; the KJV is the best one for that.
To turn a pack into a plain <code>.sheaf</code> file (an SQLite database) without Barley, use the <code>sheaf</code> tool:
<code>sheaf install PACK.sheafpack -o FILE.sheaf --trust root.pub</code>, with the project's <a href="root.pub">root key</a>
(fingerprint <code>{e(fingerprint)}</code>; Barley and Sheaf Converter have it built in, so check it against them, not only against this page).</p>

<p>Catalogue {index["sequence"]}, {len(packs)} resources.</p>
{chr(10).join(rows)}
</html>
"""
open(f"{site}/index.html", "w", encoding="utf-8").write(page)
print(f"wrote {site}/index.html ({len(packs)} resources)")
