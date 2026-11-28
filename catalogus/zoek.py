"""Hulpje bij het bijhouden van handmatig.json: zoekt casks en winget-pakketten.

    python3 -I catalogus/zoek.py --cache <map> term [term ...]

Toont per term de casks (token, naam, homepage) en winget-pakketten (id, naam, homepage)
waarvan token, id of naam de term bevat.
"""

import argparse
import json
import os
import sqlite3


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache", default=os.path.expanduser("~/.cache/verhuis-catalogus"))
    ap.add_argument("termen", nargs="+")
    a = ap.parse_args()
    with open(os.path.join(a.cache, "cask.json"), encoding="utf-8") as f:
        casks = json.load(f)
    with open(os.path.join(a.cache, "manifesten.json"), encoding="utf-8") as f:
        man = json.load(f)
    db = sqlite3.connect(os.path.join(a.cache, "index-v2.db"))
    pk = list(db.execute("select id, name from packages"))
    for t in a.termen:
        tl = t.lower()
        print(f"== {t}")
        for c in casks:
            naam = (c.get("name") or [""])[0]
            if tl in c["token"].lower() or tl in naam.lower():
                vlag = " VEROUDERD" if c.get("deprecated") or c.get("disabled") else ""
                print(f"  cask   {c['token']:32} {naam[:30]:30} {c.get('homepage')}{vlag}")
        for pid, naam in pk:
            if tl in pid.lower() or tl in naam.lower():
                m = man.get(pid, {})
                print(f"  winget {pid:40} {naam[:30]:30} {m.get('PackageUrl')}")


if __name__ == "__main__":
    main()
