"""Zet een uitgave klaar in site/publiek: downloads, latest.json (zelf bijwerken), versie.json
en wijzigingen.json. Gebruik: python3 -I scripts/publiceer.py <versie> <map-met-windows-artefact>
Verwacht build/Hop-<versie>.dmg, .app.tar.gz en .sig (van uitbrengen-mac.sh) en in de
Windows-map Hop-setup.exe en Hop-setup.exe.sig (van de workflow uitbrengen-windows)."""
import json, shutil, sys, datetime, pathlib

versie, winmap = sys.argv[1], pathlib.Path(sys.argv[2])
wortel = pathlib.Path(__file__).resolve().parent.parent
pub = wortel / "site" / "publiek"
dl = pub / "download" / versie
dl.mkdir(parents=True, exist_ok=True)
b = wortel / "build"
shutil.copy(b / f"Hop-{versie}.dmg", dl / "Hop.dmg")
shutil.copy(b / f"Hop-{versie}.app.tar.gz", dl / "Hop.app.tar.gz")
shutil.copy(winmap / "Hop-setup.exe", dl / "Hop-setup.exe")
# De vaste adressen op de site wijzen altijd naar de nieuwste versie.
shutil.copy(dl / "Hop.dmg", pub / "download" / "Hop.dmg")
shutil.copy(dl / "Hop-setup.exe", pub / "download" / "Hop-setup.exe")

wijz = json.loads((wortel / "app" / "src" / "wijzigingen.json").read_text())
deze = next((w for w in wijz if w["versie"] == versie), None)
if deze is None:
    sys.exit(f"geen wijzigingen voor {versie} in app/src/wijzigingen.json")
datum = deze.get("datum") or datetime.date.today().isoformat()
basis = f"https://hop.aaltun.nl/download/{versie}"
mac = {"signature": (b / f"Hop-{versie}.app.tar.gz.sig").read_text().strip(), "url": f"{basis}/Hop.app.tar.gz"}
latest = {
    "version": versie,
    "notes": json.dumps(deze["punten"], ensure_ascii=False),
    "pub_date": f"{datum}T12:00:00Z",
    "platforms": {
        "darwin-aarch64": mac,
        "darwin-x86_64": mac,
        "windows-x86_64": {"signature": (winmap / "Hop-setup.exe.sig").read_text().strip(), "url": f"{basis}/Hop-setup.exe"},
    },
}
(pub / "latest.json").write_text(json.dumps(latest, ensure_ascii=False, indent=2))
(pub / "versie.json").write_text(json.dumps({"versie": versie, "datum": datum}))
shutil.copy(wortel / "app" / "src" / "wijzigingen.json", pub / "wijzigingen.json")
print(f"klaar: {versie} in {dl}")
