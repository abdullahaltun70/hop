"""Genereert kern/data/catalogus.json.gz voor Verhuis (stroom C).

Draaien vanuit de repo-wortel:

    python3 -I catalogus/genereer.py --cache <map voor downloads> [--vers]

--cache  map waar de ruwe downloads en caches komen (niet in git); standaard
         ~/.cache/verhuis-catalogus
--vers   haal cask.json en de winget-index opnieuw op (anders de cache gebruiken)

Stappen: casks en winget-pakketten inlezen, koppelen op naam EN homepage-domein (streng),
de handmatige lijst toepassen (gaat altijd voor), Mac App Store-id's opzoeken op bundel-id,
en het geheel gecomprimeerd wegschrijven. Een verslag van de controle komt in
<cache>/verslag.json en op het scherm.
"""

import argparse
import datetime
import gzip
import json
import os
import re
import sys
from urllib.parse import urlsplit

HIER = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HIER)
import bronnen  # noqa: E402

WORTEL = os.path.dirname(HIER)
UIT = os.path.join(WORTEL, "kern", "data", "catalogus.json.gz")
HANDMATIG = os.path.join(HIER, "handmatig.json")

# ── namen ──

ARCH = {"x64", "x86", "x86-64", "x86_64", "amd64", "arm64", "aarch64", "win64", "win32",
        "64-bit", "32-bit", "64bit", "32bit", "x64-bit", "64-bits", "32-bits"}
VERSIE = re.compile(r"^v?\d+(\.[0-9a-z\-]+)+$|^v\d+$")
TAAL = re.compile(r"^[a-z]{2}-[a-z]{2}$")


def normaliseer(naam):
    """Zelfde regels als normaliseer_naam in kern/src/catalogus.rs."""
    s, diepte = [], 0
    for ch in naam:
        if ch in "([{":
            diepte += 1
        elif ch in ")]}":
            diepte = max(0, diepte - 1)
        elif ch in "®™©":
            pass
        elif ch in "_,;:|/ ":
            if diepte == 0:
                s.append(" ")
        elif diepte == 0:
            s.append(ch.lower())
    woorden = []
    for w in "".join(s).split():
        w = w.strip("-.'\"")
        if not w or w in ARCH or VERSIE.match(w) or TAAL.match(w):
            continue
        woorden.append(w)
    while len(woorden) > 1 and woorden[-1] in ("version", "versie", "edition"):
        woorden.pop()
    return " ".join(woorden)


def compact(naam):
    return re.sub(r"[^0-9a-z+#]", "", normaliseer(naam))


# Woorden die een andere uitgave aanduiden; twee namen moeten hierin overeenkomen.
VARIANT = {"beta", "nightly", "dev", "developer", "canary", "insider", "insiders", "preview",
           "alpha", "rc", "esr", "portable", "lts", "unstable", "edge", "snapshot", "test"}


# ── domeinen ──

GEDEELD = {"github.com", "gitlab.com", "codeberg.org", "bitbucket.org", "sourceforge.net",
           "gitee.com", "sr.ht", "git.sr.ht", "launchpad.net"}
SUBDOMEIN_IS_EIGENAAR = ("github.io", "gitlab.io", "netlify.app", "vercel.app", "pages.dev",
                         "herokuapp.com", "sourceforge.io", "readthedocs.io", "itch.io",
                         "blogspot.com", "wordpress.com", "web.app", "firebaseapp.com",
                         "carrd.co", "notion.site", "substack.com", "gumroad.com",
                         "framer.website", "webflow.io", "sourceforge.net")
TWEEDE_NIVEAU = {"co", "com", "org", "net", "ac", "gov", "edu", "ne", "or", "go"}
# Domeinen waar heel veel verschillende producten onder vallen; koppelen alleen met
# een exact gelijke naam, en nooit op het domein van de uitgever alleen.
ZWAAR = {"microsoft.com", "google.com", "apple.com", "adobe.com", "amazon.com", "jetbrains.com",
         "mozilla.org", "kde.org", "gnome.org", "apache.org", "autodesk.com"}


def domein(url):
    """Sleutel voor 'dezelfde maker': registreerbaar domein, of eigenaar/project bij
    gedeelde hosts als GitHub. None als er niets bruikbaars is."""
    if not url:
        return None
    try:
        d = urlsplit(url.strip() if "://" in url else "https://" + url.strip())
    except ValueError:
        return None
    host = (d.hostname or "").lower().rstrip(".")
    if not host or "." not in host:
        return None
    if host.startswith("www."):
        host = host[4:]
    delen = [p for p in d.path.split("/") if p]
    if host in GEDEELD:
        if host == "sourceforge.net" and len(delen) >= 2 and delen[0] == "projects":
            return f"sourceforge/{delen[1].lower()}"
        if len(delen) >= 2:
            return f"{host}/{delen[0].lower()}/{delen[1].lower()}"
        return None
    for s in SUBDOMEIN_IS_EIGENAAR:
        if host.endswith("." + s):
            eigen = host[: -len(s) - 1].split(".")[-1]
            if s == "sourceforge.net" or s == "sourceforge.io":
                return f"sourceforge/{eigen}"
            return f"{eigen}.{s}"
    labels = host.split(".")
    if len(labels) >= 3 and labels[-2] in TWEEDE_NIVEAU and len(labels[-1]) == 2:
        return ".".join(labels[-3:])
    return ".".join(labels[-2:])


# ── casks ──

BUNDEL = re.compile(r"^[A-Za-z0-9][A-Za-z0-9\-_]*(\.[A-Za-z0-9\-_]+)+$")
PAD_BUNDEL = [
    re.compile(r"^~/Library/Preferences/([^/*]+)\.plist$"),
    re.compile(r"^~/Library/Containers/([^/*]+)$"),
    re.compile(r"^~/Library/Saved Application State/([^/*]+)\.savedState$"),
    re.compile(r"^~/Library/Application Scripts/([^/*]+)$"),
    re.compile(r"^~/Library/HTTPStorages/([^/*]+)$"),
    re.compile(r"^~/Library/Caches/([^/*]+)$"),
]


def _lijst(x):
    if x is None:
        return []
    if isinstance(x, list):
        return x
    return [x]


def cask_bundels(cask):
    """(soort, bundel-id): 3 = quit/signal, 2 = launchctl, 1 = pkgutil, negatief = het
    soort zap-pad (voorkeuren, container, ...), zie PAD_BUNDEL."""
    uit = []
    for art in cask.get("artifacts", []):
        for soort in ("uninstall", "zap"):
            for blok in _lijst(art.get(soort)):
                if not isinstance(blok, dict):
                    continue
                for q in _lijst(blok.get("quit")):
                    uit.append((3, q))
                sig = blok.get("signal")
                if isinstance(sig, list):
                    paren = sig if sig and isinstance(sig[0], list) else [sig]
                    for p in paren:
                        if isinstance(p, list) and len(p) == 2:
                            uit.append((3, p[1]))
                for l in _lijst(blok.get("launchctl")):
                    uit.append((2, l))
                for p in _lijst(blok.get("pkgutil")):
                    uit.append((1, p))
                for t in _lijst(blok.get("trash")) + _lijst(blok.get("delete")):
                    if isinstance(t, str):
                        for i, r in enumerate(PAD_BUNDEL):
                            m = r.match(t)
                            if m:
                                uit.append((-1 - i, m.group(1)))
    schoon = []
    for rang, b in uit:
        if isinstance(b, str) and BUNDEL.match(b) and not b.startswith("com.apple."):
            schoon.append((rang, b))
    return schoon


APP_PAD = re.compile(r"^/Applications/(?:[^/]+/)?([^/*]+\.app)/?$")


def cask_apps(cask):
    namen = []
    for art in cask.get("artifacts", []):
        # Pakketten (.pkg) noemen de app niet, maar ruimen hem wel op bij het verwijderen.
        for blok in _lijst(art.get("uninstall")):
            if isinstance(blok, dict):
                for d in _lijst(blok.get("delete")):
                    m = APP_PAD.match(d) if isinstance(d, str) else None
                    if m and m.group(1) not in namen:
                        namen.append(m.group(1))
        if "app" not in art:
            continue
        doel = art.get("target")
        for a in art["app"]:
            if isinstance(a, dict):
                a = a.get("target")
            if not isinstance(a, str):
                continue
            n = os.path.basename((doel if isinstance(doel, str) else a).rstrip("/"))
            if n.endswith(".app") and n not in namen:
                namen.append(n)
    return namen


def is_font(cask):
    arts = cask.get("artifacts", [])
    return cask["token"].startswith("font-") or (arts and all(
        set(a.keys()) <= {"font", "zap", "uninstall", "postflight_steps", "preflight_steps"}
        for a in arts) and any("font" in a for a in arts))


def familie(token):
    return token.split("@")[0]


def lees_casks(ruw):
    casks = {}
    for c in ruw:
        if c.get("deprecated") or c.get("disabled"):
            continue
        casks[c["token"]] = {
            "token": c["token"],
            "naam": (c.get("name") or [c["token"]])[0],
            "namen": c.get("name") or [],
            "homepage": c.get("homepage"),
            "apps": cask_apps(c),
            "bundels": cask_bundels(c),
            "font": is_font(c),
            "heeft_app": any(k in a for a in c.get("artifacts", [])
                             for k in ("app", "pkg", "installer", "suite")),
        }
    # Bundel-ids: wie is de eigenaar? Per familie (token zonder @-variant) tellen we het
    # bewijs: quit/signal 4, launchctl 2, pkgutil 1, elk soort zap-pad 1, en 3 als het
    # laatste deel van het id in de naam van de app zit (com.google.Chrome bij "Google
    # Chrome"). De familie met het meeste bewijs krijgt het id, maar alleen met een
    # voorsprong van minstens 2; anders is het een gedeelde helper of updater en valt het weg.
    # (Zo quit wondershare-uniconverter Chrome, maar is Chrome niet van hem.)
    per_id = {}
    for t, c in casks.items():
        namen = {compact(n) for n in c["namen"] + [a[:-4] for a in c["apps"]] + [familie(t)]}
        namen = {n for n in namen if len(n) >= 3}
        soorten = {}
        for rang, b in c["bundels"]:
            soorten.setdefault(b, set()).add(rang)
        for b, rs in soorten.items():
            punten = sum(4 if r == 3 else 2 if r == 2 else 1 for r in rs)
            staart = re.sub(r"[^0-9a-z]", "", b.rsplit(".", 1)[-1].lower())
            if len(staart) >= 3 and any(staart in n or n in staart for n in namen):
                punten += 3
            per_id.setdefault(b.lower(), {}).setdefault(familie(t), []).append((punten, t, b, max(rs)))
    for t in casks:
        casks[t]["bundel_ids"] = []
        casks[t]["_rang"] = {}
    for fams in per_id.values():
        score = sorted(((max(p for p, _, _, _ in v), f) for f, v in fams.items()), reverse=True)
        if len(score) > 1 and score[0][0] - score[1][0] < 2:
            continue
        for punten, t, b, rang in fams[score[0][1]]:
            if b not in casks[t]["bundel_ids"]:
                casks[t]["bundel_ids"].append(b)
                casks[t]["_rang"][b] = (punten, rang)
    # Volgorde: het id van de app zelf eerst (meeste bewijs).
    for c in casks.values():
        c["bundel_ids"].sort(key=lambda b: tuple(-x for x in c["_rang"][b]))
        del c["bundels"], c["_rang"]
    return casks


# ── winget ──

def lees_winget(pakketten, manifesten):
    uit = {}
    for pid, p in pakketten.items():
        m = manifesten.get(pid, {})
        naam = m.get("PackageName") or p["naam"]
        if not naam:
            continue
        namen = []
        for n in [p["naam"], naam] + m.get("weergavenamen", []):
            if n and n not in namen:
                namen.append(n)
        uit[pid] = {
            "id": pid,
            "naam": naam,
            "namen": namen,
            "moniker": p.get("moniker") or m.get("Moniker") or "",
            "uitgever": m.get("Publisher") or "",
            "homepage": m.get("PackageUrl") or m.get("PublisherUrl"),
            "domeinen": {d for d in (domein(m.get("PackageUrl")), domein(m.get("PublisherUrl"))) if d},
            "pakket_domein": domein(m.get("PackageUrl")),
        }
    return uit


# ── koppelen ──

def naamsleutels(namen, uitgever=""):
    s = set()
    for n in namen:
        c = compact(n)
        if len(c) >= 2:
            s.add(c)
        # Zonder voorgevoegde uitgever: "Microsoft Visual Studio Code" ~ "Visual Studio Code".
        if uitgever:
            u = compact(uitgever.split()[0]) if uitgever.split() else ""
            if u and c.startswith(u) and len(c) - len(u) >= 4:
                s.add(c[len(u):])
    return s


def varianten(naam):
    return {w for w in re.split(r"[^a-z]+", naam.lower()) if w in VARIANT}


def koppel(casks, winget):
    """Strenge automatische koppeling cask <-> winget.

    Eis: (1) een naam komt na normaliseren exact overeen, (2) het domein van de cask-homepage
    is gelijk aan het domein van de PackageUrl of PublisherUrl van het winget-pakket, en bij
    'zware' domeinen (microsoft.com, google.com, ...) aan de PackageUrl, (3) dezelfde
    variantwoorden (beta, nightly, ...), (4) eenduidig in beide richtingen.
    """
    index = {}
    for w in winget.values():
        for k in naamsleutels(w["namen"], w["uitgever"]):
            index.setdefault(k, set()).add(w["id"])
    voorstel = {}
    for t, c in casks.items():
        if c["font"] or not c["heeft_app"]:
            continue
        cd = domein(c["homepage"])
        if not cd:
            continue
        sleutels = naamsleutels(c["namen"] + [a[:-4] for a in c["apps"]])
        kand = set()
        for k in sleutels:
            kand |= index.get(k, set())
        goed = []
        for wid in kand:
            w = winget[wid]
            if cd in ZWAAR:
                if w["pakket_domein"] != cd:
                    continue
            elif cd not in w["domeinen"]:
                continue
            cv = set().union(*(varianten(n) for n in c["namen"] + [t.replace("@", " ")]))
            wv = set().union(*(varianten(n) for n in [w["naam"], wid.replace(".", " ")]))
            if cv != wv:
                continue
            goed.append(wid)
        if not goed:
            continue
        if len(goed) > 1:
            # De stam kiezen: het id waarvan alle andere een verlenging zijn
            # (Mozilla.Firefox boven Mozilla.Firefox.nl en Mozilla.Firefox.MSIX).
            kort = min(goed, key=len)
            if all(g == kort or g.lower().startswith(kort.lower() + ".") for g in goed):
                goed = [kort]
            else:
                continue
        voorstel[t] = goed[0]
    # Eenduidig andersom: één winget-pakket bij één cask-familie, en dan de stam.
    per_w = {}
    for t, wid in voorstel.items():
        per_w.setdefault(wid, []).append(t)
    koppelingen = {}
    for wid, ts in per_w.items():
        if len(ts) > 1:
            stam = [t for t in ts if "@" not in t]
            if len(stam) != 1 or len({familie(t) for t in ts}) > 1:
                continue
            ts = stam
        koppelingen[ts[0]] = wid
    return koppelingen


# ── handmatig ──

def lees_handmatig():
    with open(HANDMATIG, encoding="utf-8") as f:
        return json.load(f)["apps"]


def controleer_handmatig(lijst, casks, winget, cache):
    fouten = []
    store = bronnen.msstore_bestaat(cache, [h["msstore"] for h in lijst if h.get("msstore")])
    mas_ids = bronnen.mas_op_id(cache, [h["mas"] for h in lijst if h.get("mas")])
    for h in lijst:
        if h.get("mas") and not mas_ids.get(str(h["mas"])):
            fouten.append(f"{h['naam']}: mas {h['mas']} bestaat niet in de App Store")
        if not (h.get("cask") or h.get("winget") or h.get("msstore") or h.get("mas")):
            fouten.append(f"{h['naam']}: geen enkele bron")
        if h.get("cask") and h["cask"] not in casks:
            fouten.append(f"{h['naam']}: cask '{h['cask']}' bestaat niet (of is verouderd)")
        if h.get("winget") and h["winget"] not in winget:
            fouten.append(f"{h['naam']}: winget '{h['winget']}' bestaat niet")
        if h.get("msstore") and not store.get(h["msstore"]):
            fouten.append(f"{h['naam']}: msstore '{h['msstore']}' bestaat niet")
    return fouten, store


# ── samenstellen ──

def bouw(casks, winget, koppelingen, handmatig, mas, store):
    apps = []
    gebruikt_w = set()
    gebruikt_c = set()
    hand_c = {h["cask"] for h in handmatig if h.get("cask")}
    hand_w = {h["winget"] for h in handmatig if h.get("winget")}

    def mac_deel(c, extra_b=(), extra_a=(), mas_id=None):
        b = list(extra_b)
        for x in (c["bundel_ids"] if c else []):
            if x not in b:
                b.append(x)
        a = list(extra_a)
        for x in (c["apps"] if c else []):
            if x not in a:
                a.append(x)
        if mas_id is None:
            for x in b[:3]:
                if mas.get(x):
                    mas_id = mas[x]["id"]
                    break
        return {"c": c["token"] if c else None, "m": mas_id, "a": a, "b": b}

    for h in handmatig:
        c = casks.get(h.get("cask") or "")
        w = winget.get(h.get("winget") or "")
        r = {"s": h.get("sleutel") or (c["token"] if c else None) or (
            "winget:" + w["id"] if w else "msstore:" + h["msstore"]), "n": h["naam"], "p": 2}
        r["h"] = h.get("homepage") or (c["homepage"] if c else None) or (w["homepage"] if w else None)
        if c or h.get("mas") or h.get("bundel_ids") or h.get("apps"):
            r.update(mac_deel(c, h.get("bundel_ids", []), h.get("apps", []), h.get("mas")))
        wn = []
        if w:
            wn += w["namen"]
        if h.get("msstore") and store.get(h["msstore"], {}) and store[h["msstore"]].get("naam"):
            wn.append(store[h["msstore"]]["naam"])
        wn += h.get("namen", [])
        if w or h.get("msstore"):
            r["w"] = w["id"] if w else None
            r["st"] = h.get("msstore") if not w else None
            r["wn"] = list(dict.fromkeys(wn))
        if h.get("ws"):
            r["ws"] = True
        if c:
            gebruikt_c.add(c["token"])
        if w:
            gebruikt_w.add(w["id"])
        apps.append(r)

    n_auto = 0
    for t, c in casks.items():
        if t in gebruikt_c:
            continue
        r = {"s": t, "n": c["naam"], "h": c["homepage"], "p": 0}
        r.update(mac_deel(c))
        wid = koppelingen.get(t)
        if wid and wid not in hand_w and wid not in gebruikt_w:
            w = winget[wid]
            r.update({"w": wid, "wn": w["namen"], "p": 1})
            gebruikt_w.add(wid)
            n_auto += 1
        apps.append(r)

    for wid, w in winget.items():
        if wid in gebruikt_w:
            continue
        apps.append({"s": "winget:" + wid, "n": w["naam"], "h": w["homepage"], "p": 0,
                     "w": wid, "wn": w["namen"]})

    # Wat de handmatige lijst uitdrukkelijk aan een app geeft (bundel-id, app-bestand),
    # halen we bij alle andere apps weg: Word.app hoort bij microsoft-word, niet bij de
    # Office-suite die hem ook installeert.
    claim_b, claim_a = {}, {}
    for h, r in zip(handmatig, apps):
        for x in h.get("bundel_ids", []):
            claim_b[x.lower()] = r["s"]
        for x in h.get("apps", []):
            claim_a[x.lower()] = r["s"]
    for r in apps:
        if "b" in r:
            r["b"] = [x for x in r["b"] if claim_b.get(x.lower(), r["s"]) == r["s"]]
        if "a" in r:
            r["a"] = [x for x in r["a"] if claim_a.get(x.lower(), r["s"]) == r["s"]]

    # Lege velden weglaten; dat scheelt ruimte.
    schoon = []
    for r in apps:
        schoon.append({k: v for k, v in r.items() if v not in (None, [], "") or k in ("s", "n")})
    return schoon, n_auto


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--cache", default=os.path.expanduser("~/.cache/verhuis-catalogus"))
    ap.add_argument("--vers", action="store_true")
    ap.add_argument("--uit", default=UIT)
    args = ap.parse_args()
    os.makedirs(args.cache, exist_ok=True)

    casks = lees_casks(bronnen.casks(args.cache, args.vers))
    pakketten = bronnen.winget_pakketten(args.cache, args.vers)
    winget = lees_winget(pakketten, bronnen.manifesten(args.cache, pakketten))
    koppelingen = koppel(casks, winget)
    handmatig = lees_handmatig()
    fouten, store = controleer_handmatig(handmatig, casks, winget, args.cache)
    for f in fouten:
        print("FOUT handmatig:", f, file=sys.stderr)

    bundels = set()
    for c in casks.values():
        if not c["font"]:
            bundels.update(c["bundel_ids"][:3])
    for h in handmatig:
        bundels.update(h.get("bundel_ids", []))
    mas = bronnen.mas_op_bundel(args.cache, bundels)

    apps, n_auto = bouw(casks, winget, koppelingen, handmatig, mas, store)
    aantallen = {
        "apps": len(apps),
        "casks": len(casks),
        "winget": len(winget),
        "handmatig": len(handmatig),
        "automatisch_gekoppeld": n_auto,
        "gekoppeld_totaal": sum(1 for a in apps if (a.get("c") or a.get("m")) and (a.get("w") or a.get("st"))),
        "met_mas": sum(1 for a in apps if a.get("m")),
        "met_msstore": sum(1 for a in apps if a.get("st")),
    }
    data = {
        "versie": 1,
        "datum": datetime.date.today().isoformat(),
        "bronnen": [bronnen.CASK_URL, bronnen.WINGET_V1, bronnen.WINGET_V2],
        "aantallen": aantallen,
        "apps": apps,
    }
    ruw = json.dumps(data, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    with gzip.GzipFile(args.uit + ".tmp", "wb", compresslevel=9, mtime=0) as f:
        f.write(ruw)
    os.replace(args.uit + ".tmp", args.uit)
    verslag = {"aantallen": aantallen, "fouten": fouten,
               "koppelingen": {t: koppelingen[t] for t in sorted(koppelingen)},
               "bytes_gz": os.path.getsize(args.uit), "bytes_json": len(ruw)}
    with open(os.path.join(args.cache, "verslag.json"), "w", encoding="utf-8") as f:
        json.dump(verslag, f, indent=1, ensure_ascii=False)
    print(json.dumps(aantallen, indent=1))
    print(f"geschreven: {args.uit} ({os.path.getsize(args.uit)} bytes gz, {len(ruw)} json)")
    if fouten:
        print(f"{len(fouten)} fouten in de handmatige lijst", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
