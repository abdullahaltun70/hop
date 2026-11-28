"""Bronnen ophalen voor de catalogus van Verhuis (stroom C).

- Homebrew-cask-API: https://formulae.brew.sh/api/cask.json
- winget-index: https://cdn.winget.microsoft.com/cache/source.msix (v1, met paden naar
  manifesten) en source2.msix (v2, met de laatste versie per pakket)
- winget-manifesten (samengevoegde yaml) van dezelfde CDN, per pakket de laatste versie,
  met een cache op schijf zodat een volgende run alleen gewijzigde pakketten ophaalt.

Alles met de standaardbibliotheek. Draaien via genereer.py.
"""

import concurrent.futures
import io
import json
import os
import sqlite3
import sys
import time
import urllib.request
import zipfile

CASK_URL = "https://formulae.brew.sh/api/cask.json"
WINGET_V1 = "https://cdn.winget.microsoft.com/cache/source.msix"
WINGET_V2 = "https://cdn.winget.microsoft.com/cache/source2.msix"
CDN = "https://cdn.winget.microsoft.com/cache/"
UA = "verhuis-catalogus/1.0"


def haal(url, tijd=60, pogingen=3):
    laatste = None
    for i in range(pogingen):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA})
            with urllib.request.urlopen(req, timeout=tijd) as r:
                return r.read()
        except Exception as e:  # netwerk: opnieuw proberen
            laatste = e
            time.sleep(1 + i * 2)
    raise RuntimeError(f"ophalen mislukt: {url}: {laatste}")


def haal_naar(url, pad, vers=False):
    if os.path.exists(pad) and not vers:
        return pad
    data = haal(url, tijd=300)
    with open(pad + ".tmp", "wb") as f:
        f.write(data)
    os.replace(pad + ".tmp", pad)
    return pad


def casks(cache, vers=False):
    pad = haal_naar(CASK_URL, os.path.join(cache, "cask.json"), vers)
    with open(pad, encoding="utf-8") as f:
        return json.load(f)


def _index(msix_pad, doel):
    if not os.path.exists(doel) or os.path.getmtime(doel) < os.path.getmtime(msix_pad):
        with zipfile.ZipFile(msix_pad) as z:
            data = z.read("Public/index.db")
        with open(doel, "wb") as f:
            f.write(data)
    return doel


def winget_pakketten(cache, vers=False):
    """Lijst van dicts: id, naam, moniker, versie, uitgever (genormaliseerd), pad."""
    v1 = _index(haal_naar(WINGET_V1, os.path.join(cache, "source.msix"), vers),
                os.path.join(cache, "index-v1.db"))
    v2 = _index(haal_naar(WINGET_V2, os.path.join(cache, "source2.msix"), vers),
                os.path.join(cache, "index-v2.db"))
    c2 = sqlite3.connect(v2)
    pakketten = {}
    for rowid, pid, naam, moniker, versie in c2.execute(
            "select rowid, id, name, moniker, latest_version from packages"):
        pakketten[pid] = {"id": pid, "naam": naam, "moniker": moniker or "",
                          "versie": versie, "uitgevers": [], "_rij": rowid}
    per_rij = {p["_rij"]: p for p in pakketten.values()}
    for pub, rij in c2.execute("select norm_publisher, package from norm_publishers2"):
        if rij in per_rij:
            per_rij[rij]["uitgevers"].append(pub)
    c2.close()

    c1 = sqlite3.connect(v1)
    delen = {r: (ouder, deel) for r, ouder, deel in
             c1.execute("select rowid, parent, pathpart from pathparts")}

    def vol(r):
        stukken = []
        while r is not None and r in delen:
            ouder, deel = delen[r]
            stukken.append(deel)
            r = ouder
        return "/".join(reversed(stukken))

    for pid, versie, pp in c1.execute(
            "select i.id, v.version, m.pathpart from manifest m "
            "join ids i on m.id = i.rowid join versions v on m.version = v.rowid"):
        p = pakketten.get(pid)
        if p and versie == p["versie"] and "pad" not in p:
            p["pad"] = vol(pp)
    c1.close()
    for p in pakketten.values():
        p.pop("_rij", None)
    return pakketten


def _scalar(waarde):
    w = waarde.strip()
    if len(w) >= 2 and w[0] == "'" and w[-1] == "'":
        return w[1:-1].replace("''", "'")
    if len(w) >= 2 and w[0] == '"' and w[-1] == '"':
        try:
            return json.loads(w)
        except ValueError:
            return w[1:-1]
    return w


VELDEN = ("PackageName", "PackageUrl", "Publisher", "PublisherUrl", "Moniker")


def lees_manifest(tekst):
    """Haalt de paar velden die we nodig hebben uit een samengevoegd winget-manifest."""
    uit = {"weergavenamen": []}
    for regel in tekst.splitlines():
        if not regel:
            continue
        if regel[0] not in " -\t":
            sleutel, _, waarde = regel.partition(":")
            if sleutel in VELDEN and waarde.strip():
                uit[sleutel] = _scalar(waarde)
        else:
            s = regel.strip().lstrip("- ").strip()
            if s.startswith("DisplayName:"):
                n = _scalar(s[len("DisplayName:"):])
                if n and n not in uit["weergavenamen"]:
                    uit["weergavenamen"].append(n)
    return uit


def manifesten(cache, pakketten, draden=24):
    """Per pakket-id de velden uit het manifest van de laatste versie; met cache."""
    pad = os.path.join(cache, "manifesten.json")
    try:
        with open(pad, encoding="utf-8") as f:
            oud = json.load(f)
    except (OSError, ValueError):
        oud = {}
    nodig = [p for p in pakketten.values()
             if p.get("pad") and oud.get(p["id"], {}).get("versie") != p["versie"]]
    print(f"manifesten: {len(oud)} in cache, {len(nodig)} op te halen", file=sys.stderr)

    def een(p):
        try:
            tekst = haal(CDN + p["pad"], tijd=30).decode("utf-8", "replace")
        except RuntimeError:
            return p["id"], None
        m = lees_manifest(tekst)
        m["versie"] = p["versie"]
        return p["id"], m

    klaar = 0
    with concurrent.futures.ThreadPoolExecutor(draden) as ex:
        for pid, m in ex.map(een, nodig):
            if m is not None:
                oud[pid] = m
            klaar += 1
            if klaar % 1000 == 0:
                print(f"  {klaar}/{len(nodig)}", file=sys.stderr)
                with open(pad, "w", encoding="utf-8") as f:
                    json.dump(oud, f)
    with open(pad, "w", encoding="utf-8") as f:
        json.dump(oud, f)
    return oud


def mas_op_bundel(cache, bundel_ids):
    """Mac App Store-id per bundel-id via de openbare iTunes-lookup (met cache)."""
    pad = os.path.join(cache, "mas-bundel.json")
    try:
        with open(pad, encoding="utf-8") as f:
            oud = json.load(f)
    except (OSError, ValueError):
        oud = {}
    nodig = sorted({b for b in bundel_ids if b not in oud})
    for i in range(0, len(nodig), 50):
        groep = nodig[i:i + 50]
        url = ("https://itunes.apple.com/lookup?entity=macSoftware&country=nl&bundleId="
               + ",".join(groep))
        # Een iPhone-app die ook in de Mac App Store staat (universeel, zoals WhatsApp en
        # Pages) heeft soort "software" met "MacDesktop" bij de apparaten.
        try:
            data = json.loads(haal(url, tijd=30))
        except (RuntimeError, ValueError):
            continue
        for b in groep:
            oud[b] = None
        for r in data.get("results", []):
            b = r.get("bundleId")
            mac = r.get("kind") == "mac-software" or any(
                d.startswith("MacDesktop") for d in r.get("supportedDevices", []))
            if b in oud and mac:
                oud[b] = {"id": r.get("trackId"), "naam": r.get("trackName")}
        time.sleep(3)
    with open(pad, "w", encoding="utf-8") as f:
        json.dump(oud, f)
    return oud


def mas_op_id(cache, ids):
    """Controleert Mac App Store-id's (ook iPhone-apps die op de Mac draaien)."""
    pad = os.path.join(cache, "mas-id.json")
    try:
        with open(pad, encoding="utf-8") as f:
            oud = json.load(f)
    except (OSError, ValueError):
        oud = {}
    nodig = sorted({str(i) for i in ids if str(i) not in oud})
    for i in range(0, len(nodig), 50):
        groep = nodig[i:i + 50]
        url = "https://itunes.apple.com/lookup?country=nl&id=" + ",".join(groep)
        try:
            data = json.loads(haal(url, tijd=30))
        except (RuntimeError, ValueError):
            continue
        for g in groep:
            oud[g] = None
        for r in data.get("results", []):
            sid = str(r.get("trackId"))
            if sid in oud:
                oud[sid] = {"naam": r.get("trackName"), "bundel": r.get("bundleId"),
                            "soort": r.get("kind")}
        time.sleep(3)
    with open(pad, "w", encoding="utf-8") as f:
        json.dump(oud, f)
    return oud


def msstore_bestaat(cache, ids):
    """Controleert Microsoft Store-id's tegen de openbare store-bron die winget ook gebruikt."""
    pad = os.path.join(cache, "msstore.json")
    try:
        with open(pad, encoding="utf-8") as f:
            oud = json.load(f)
    except (OSError, ValueError):
        oud = {}
    for sid in sorted(set(ids)):
        if sid in oud:
            continue
        url = f"https://storeedgefd.dsx.mp.microsoft.com/v9.0/packageManifests/{sid}"
        try:
            data = json.loads(haal(url, tijd=30, pogingen=2))
            versies = data.get("Data", {}).get("Versions", [])
            naam = None
            if versies:
                naam = versies[0].get("DefaultLocale", {}).get("PackageName")
            oud[sid] = {"naam": naam} if data.get("Data") else None
        except (RuntimeError, ValueError):
            oud[sid] = None
    with open(pad, "w", encoding="utf-8") as f:
        json.dump(oud, f)
    return oud


if __name__ == "__main__":
    cache = sys.argv[1]
    os.makedirs(cache, exist_ok=True)
    pk = winget_pakketten(cache)
    print(len(pk), sum(1 for p in pk.values() if p.get("pad")))
    manifesten(cache, pk)
