"""Eindproef van Hop op een verse runner: nepgegevens klaarzetten en nakijken.

Alleen nepgegevens: bestanden met vaste inhoud, een cookie op een servertje op
127.0.0.1, een git-config, een nep-ssh-sleutel, VS Code-instellingen en twee
systeeminstellingen. Draait op macOS en Windows met de python van de runner.

  python e2e.py bereid <map>            oude runner: alles klaarzetten, verwacht.json
  python e2e.py voor   <map>            nieuwe runner, voor het neerzetten: stand vastleggen
  python e2e.py na     <map> <verwacht> nieuwe runner, na het neerzetten: alles nakijken
  python e2e.py terug  <map> <verwacht> nieuwe runner, na terugdraaien: alles weer weg

E2E_MAG_MISLUKKEN: id's die in het verslag mislukt mogen zijn (uitleg in verslag/e2e.md).
E2E_ZACHT: namen van controles die mogen falen zonder dat de job faalt (idem).
"""
import hashlib
import http.server
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

for _s in (sys.stdout, sys.stderr):
    try:
        _s.reconfigure(encoding="utf-8")
    except Exception:
        pass

MAC = sys.platform == "darwin"
WIN = sys.platform == "win32"
HOME = Path.home()
POORT = 18732
COOKIE = "verhuis=ingelogd-42"

if MAC:
    CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
    CHROME_DATA = HOME / "Library/Application Support/Google/Chrome"
    COOKIES = CHROME_DATA / "Default/Cookies"
    FIREFOX = "/Applications/Firefox.app/Contents/MacOS/firefox"
    FF_BASIS = HOME / "Library/Application Support/Firefox"
    VSCODE = HOME / "Library/Application Support/Code/User/settings.json"
    KEEPASS = Path("/Applications/KeePassXC.app")
else:
    CHROME = r"C:\Program Files\Google\Chrome\Application\chrome.exe"
    CHROME_DATA = Path(os.environ.get("LOCALAPPDATA", HOME / "AppData/Local")) / "Google/Chrome/User Data"
    COOKIES = CHROME_DATA / "Default/Network/Cookies"
    FIREFOX = r"C:\Program Files\Mozilla Firefox\firefox.exe"
    FF_BASIS = Path(os.environ.get("APPDATA", HOME / "AppData/Roaming")) / "Mozilla/Firefox"
    VSCODE = Path(os.environ.get("APPDATA", HOME / "AppData/Roaming")) / "Code/User/settings.json"
    KEEPASS = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "KeePassXC/KeePassXC.exe"

# Bestanden met vaste inhoud (relatief aan de thuismap, met / als scheiding).
BESTANDEN = {
    "Documents/Notities voor Hop.txt": "Hop eindproef: documenten\n".encode(),
    "Documents/Mapje met spaties/café crème déjà vu.txt": "Hop eindproef: accenten in de naam, en in de inhoud: é ü ø\n".encode(),
    "Documents/Mapje met spaties/diep/nog dieper/leeg genoeg.md": b"# Diep\n",
    "Desktop/Bureaublad bestand é.txt": "Hop eindproef: bureaublad\n".encode(),
    "Desktop/groot willekeurig.bin": None,  # 3 MB uit een vaste reeks, zie inhoud()
}
SSH_SLEUTEL = ".ssh/id_hopproef"
SSH_INHOUD = b"-----BEGIN OPENSSH PRIVATE KEY-----\nNEP-SLEUTEL-VAN-DE-HOP-EINDPROEF-GEEN-ECHTE-SLEUTEL\n-----END OPENSSH PRIVATE KEY-----\n"
SSH_PUB = ".ssh/id_hopproef.pub"
SSH_PUB_INHOUD = b"ssh-ed25519 AAAAnepnepnep hop-proef\n"
VSCODE_INST = {"editor.fontSize": 17, "files.autoSave": "afterDelay", "workbench.colorTheme": "Default Dark Modern"}
GIT = {"user.name": "Proef Persoon", "user.email": "proef@example.invalid", "alias.hopst": "status -s"}


def inhoud(rel):
    d = BESTANDEN[rel]
    if d is not None:
        return d
    h = hashlib.sha256(b"hop-eindproef").digest()
    uit = bytearray()
    while len(uit) < 3_000_000:
        h = hashlib.sha256(h).digest()
        uit += h
    return bytes(uit[:3_000_000])


def sha(p):
    p = Path(p)
    if not p.is_file():
        return None
    return hashlib.sha256(p.read_bytes()).hexdigest()


def run(args, timeout=60, check=False):
    try:
        r = subprocess.run(args, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        print(f"  tijdgrens: {args[0]}", flush=True)
        return None
    except FileNotFoundError:
        print(f"  niet gevonden: {args[0]}", flush=True)
        return None
    if check and r.returncode != 0:
        print(f"  fout {r.returncode}: {' '.join(map(str, args))}\n{r.stdout}\n{r.stderr}", flush=True)
    return r


# ── Servertje dat cookies opschrijft ──

class Server:
    def __init__(self):
        self.gezien = []
        s = self

        class H(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                c = self.headers.get("Cookie", "")
                s.gezien.append((self.path, c))
                self.send_response(200)
                if self.path.startswith("/zet"):
                    self.send_header("Set-Cookie", "verhuis=ingelogd-42; Max-Age=2592000; Path=/")
                self.send_header("Content-Type", "text/html")
                self.end_headers()
                self.wfile.write(f"<html><body>cookie=[{c}]</body></html>".encode())

            def log_message(self, *a):
                pass

        self.http = http.server.ThreadingHTTPServer(("127.0.0.1", POORT), H)
        threading.Thread(target=self.http.serve_forever, daemon=True).start()

    def cookie(self, pad):
        for p, c in self.gezien:
            if p == pad:
                return c
        return None

    def wacht(self, pad, sec):
        eind = time.time() + sec
        while time.time() < eind:
            if self.cookie(pad) is not None:
                return True
            time.sleep(0.2)
        return False


def chrome(server, pad, zet=False):
    """Laat Chrome één adres laden met het gewone profiel. Mac: met venster (zonder
    venster gebruikt Chrome een tijdelijk profiel) en --use-mock-keychain (geen vraag van
    de sleutelhanger; het wachtwoord is dan "mock_password", dat de voorbereiding ook in
    de sleutelhanger zet). Windows: zonder venster met de standaardmap."""
    url = f"http://127.0.0.1:{POORT}{pad}"
    if MAC:
        p = subprocess.Popen(
            [CHROME, "--use-mock-keychain", "--no-first-run", "--no-default-browser-check", "--disable-sync", url],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        gezien = server.wacht(pad, 90)
        # Chrome schrijft cookies uiterlijk na 30 seconden weg, en bij netjes afsluiten.
        time.sleep(32 if zet else 2)
        p.terminate()
        try:
            p.wait(40)
        except subprocess.TimeoutExpired:
            print("  chrome sloot niet netjes, hard gestopt", flush=True)
            p.kill()
            p.wait(10)
        time.sleep(2)
        if not gezien:
            print(f"  chrome laadde {pad} niet binnen 90 seconden", flush=True)
    else:
        args = [CHROME, f"--user-data-dir={CHROME_DATA}", "--headless=new", "--disable-gpu", "--no-first-run",
                "--no-default-browser-check", "--disable-sync", "--dump-dom", url]
        run(args, timeout=120)
    c = server.cookie(pad)
    print(f"  chrome {pad}: cookie [{c}]", flush=True)
    return c


def firefox(server, profiel, pad):
    env = dict(os.environ, MOZ_NO_REMOTE="1")
    schot = Path(tempfile.gettempdir()) / "hop-ff-schermafdruk.png"
    # Windows: firefox.exe is een starter die meteen terugkeert; --wait-for-browser wacht op de
    # browser zelf. Daarna nog kijken of er geen firefox.exe meer draait: een Firefox die na het
    # terugdraaien afsluit, schrijft profiles.ini opnieuw (gezien in run 46151908765).
    extra = ["--wait-for-browser"] if WIN else []
    try:
        subprocess.run([FIREFOX, *extra, "--headless", "--no-remote", "--profile", str(profiel), "--screenshot", str(schot),
                        f"http://127.0.0.1:{POORT}{pad}"], env=env, capture_output=True, timeout=120)
    except subprocess.TimeoutExpired:
        print(f"  firefox {pad}: tijdgrens", flush=True)
    if WIN:
        eind = time.time() + 60
        while time.time() < eind:
            r = run(["tasklist", "/FI", "IMAGENAME eq firefox.exe", "/NH"])
            if not r or "firefox.exe" not in r.stdout.lower():
                break
            time.sleep(1)
        else:
            print("  firefox draait na 60 seconden nog", flush=True)
    c = server.cookie(pad)
    print(f"  firefox {pad}: cookie [{c}]", flush=True)
    return c


def cookie_koppen():
    """De eerste drie bytes van elke versleutelde cookiewaarde (v10, v11, v20)."""
    pad = next((p for p in (COOKIES, CHROME_DATA / "Default/Network/Cookies", CHROME_DATA / "Default/Cookies") if p.is_file()), None)
    if pad is None:
        return f"geen cookiebestand in {CHROME_DATA / 'Default'}"
    kopie = Path(tempfile.mkdtemp()) / "Cookies"
    shutil.copy2(pad, kopie)
    try:
        c = sqlite3.connect(kopie)
        return [(h, n, bytes(v[:3]).decode("latin-1")) for h, n, v in c.execute("select host_key, name, encrypted_value from cookies")]
    except Exception as e:
        return f"cookies niet leesbaar: {e}"


def ff_profiel():
    """Ons profiel uit profiles.ini (het pad met 'proef' erin)."""
    ini = FF_BASIS / "profiles.ini"
    if not ini.is_file():
        return None
    for regel in ini.read_text(encoding="utf-8", errors="replace").splitlines():
        if regel.startswith("Path=") and "proef" in regel:
            p = regel[5:].strip()
            return FF_BASIS / p if not Path(p).is_absolute() else Path(p)
    return None


# ── Systeeminstellingen ──

def systeem_lees():
    if MAC:
        def d(sleutel):
            r = run(["defaults", "read", "-g", sleutel])
            return r.stdout.strip() if r and r.returncode == 0 else None
        return {"donker": d("AppleInterfaceStyle") == "Dark", "AppleInterfaceStyle": d("AppleInterfaceStyle"),
                "swipescrolldirection": d("com.apple.swipescrolldirection")}
    import winreg

    def w(sleutel, naam):
        try:
            with winreg.OpenKey(winreg.HKEY_CURRENT_USER, sleutel) as k:
                return winreg.QueryValueEx(k, naam)[0]
        except OSError:
            return None
    p = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
    return {"AppsUseLightTheme": w(p, "AppsUseLightTheme"), "SystemUsesLightTheme": w(p, "SystemUsesLightTheme"),
            "ScrollDirection": w(r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad", "ScrollDirection")}


def systeem_zet():
    """Donker uiterlijk en natuurlijk scrollen UIT (de standaard is aan; zo is te zien dat het overkomt)."""
    if MAC:
        run(["defaults", "write", "-g", "AppleInterfaceStyle", "-string", "Dark"], check=True)
        run(["defaults", "write", "-g", "com.apple.swipescrolldirection", "-bool", "false"], check=True)
    else:
        import winreg
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize") as k:
            winreg.SetValueEx(k, "AppsUseLightTheme", 0, winreg.REG_DWORD, 0)
            winreg.SetValueEx(k, "SystemUsesLightTheme", 0, winreg.REG_DWORD, 0)
        with winreg.CreateKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad") as k:
            winreg.SetValueEx(k, "ScrollDirection", 0, winreg.REG_DWORD, 0xFFFFFFFF)


def systeem_klopt(s):
    """Staan donker en natuurlijk scrollen uit zoals op de bron?"""
    if MAC:
        return s["AppleInterfaceStyle"] == "Dark", s["swipescrolldirection"] == "0"
    return (s["AppsUseLightTheme"] == 0 and s["SystemUsesLightTheme"] == 0), s["ScrollDirection"] == 0xFFFFFFFF


def git_lees():
    uit = {}
    for k in GIT:
        r = run(["git", "config", "--global", "--get", k])
        uit[k] = r.stdout.strip() if r and r.returncode == 0 else None
    return uit


def mac_sleutel_klaarzetten():
    """Chrome-sleutel in de inlogsleutelhanger met -A (elk programma mag hem lezen), zodat
    Hop hem zonder vraag leest. Hetzelfde wachtwoord als --use-mock-keychain gebruikt."""
    r = run(["security", "default-keychain"])
    print(f"  standaardsleutelhanger: {r.stdout.strip() if r else '?'}", flush=True)
    run(["security", "add-generic-password", "-a", "Chrome", "-s", "Chrome Safe Storage", "-l", "Chrome Safe Storage",
         "-w", "mock_password", "-A", "-U"], check=True)
    r = run(["security", "find-generic-password", "-s", "Chrome Safe Storage", "-w"], timeout=20)
    print(f"  sleutel terug te lezen zonder vraag: {bool(r and r.returncode == 0 and r.stdout.strip() == 'mock_password')}", flush=True)


# ── Standen ──

def bereid(map_):
    map_.mkdir(parents=True, exist_ok=True)
    print("bestanden", flush=True)
    for rel in BESTANDEN:
        p = HOME / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(inhoud(rel))
    print("git-config", flush=True)
    for k, v in GIT.items():
        run(["git", "config", "--global", k, v], check=True)
    print("ssh", flush=True)
    (HOME / ".ssh").mkdir(exist_ok=True)
    (HOME / SSH_SLEUTEL).write_bytes(SSH_INHOUD)
    (HOME / SSH_PUB).write_bytes(SSH_PUB_INHOUD)
    if MAC:
        os.chmod(HOME / ".ssh", 0o700)
        os.chmod(HOME / SSH_SLEUTEL, 0o600)
    with open(HOME / ".ssh/config", "a", encoding="utf-8") as f:
        f.write("\nHost hop-proef\n  HostName example.invalid\n  User proef\n")
    print("VS Code", flush=True)
    VSCODE.parent.mkdir(parents=True, exist_ok=True)
    VSCODE.write_text(json.dumps(VSCODE_INST, indent=2), encoding="utf-8")
    print("systeem", flush=True)
    systeem_zet()
    print(f"  {systeem_lees()}", flush=True)
    if MAC:
        mac_sleutel_klaarzetten()
    else:
        # Zonder app-gebonden versleuteling (v20) kan een cookie Windows niet uit; zoals bij een
        # Chrome met dat beleid uit. Met het beleid aan blijven cookies eerlijk achter (SPEC 4.2).
        import winreg
        with winreg.CreateKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Policies\Google\Chrome") as k:
            winreg.SetValueEx(k, "ApplicationBoundEncryptionEnabled", 0, winreg.REG_DWORD, 0)
    server = Server()
    print("Chrome", flush=True)
    chrome(server, "/zet-chrome", zet=True)
    bron = chrome(server, "/chrome-bron")
    print(f"  koppen: {cookie_koppen()}", flush=True)
    print("Firefox", flush=True)
    prof = FF_BASIS / "Profiles/proef.default-release"
    prof.mkdir(parents=True, exist_ok=True)
    (FF_BASIS / "profiles.ini").write_text(
        "[General]\nStartWithLastProfile=1\nVersion=2\n\n[Profile0]\nName=default-release\nIsRelative=1\n"
        "Path=Profiles/proef.default-release\nDefault=1\n", encoding="utf-8")
    firefox(server, prof, "/ff-opstart")
    firefox(server, prof, "/zet-ff")
    ff_bron = firefox(server, prof, "/ff-bron")
    verwacht = {
        "os": "mac" if MAC else "windows",
        "bestanden": {rel: hashlib.sha256(inhoud(rel)).hexdigest() for rel in BESTANDEN},
        "ssh": {SSH_SLEUTEL: hashlib.sha256(SSH_INHOUD).hexdigest(), SSH_PUB: hashlib.sha256(SSH_PUB_INHOUD).hexdigest()},
        "git": GIT,
        "vscode": VSCODE_INST,
        "chrome_bron": bron,
        "firefox_bron": ff_bron,
    }
    (map_ / "verwacht.json").write_text(json.dumps(verwacht, indent=2, ensure_ascii=False), encoding="utf-8")
    fout = []
    if not bron or COOKIE not in bron:
        fout.append("Chrome op de bron stuurt het cookie niet")
    if not ff_bron or COOKIE not in ff_bron:
        fout.append("Firefox op de bron stuurt het cookie niet")
    for f in fout:
        print(f"FOUT {f}", flush=True)
    sys.exit(1 if fout else 0)


def stand():
    v = {
        "bestanden": {rel: sha(HOME / rel) for rel in BESTANDEN},
        "ssh": {r: sha(HOME / r) for r in (SSH_SLEUTEL, SSH_PUB)},
        "ssh_config": sha(HOME / ".ssh/config"),
        "gitconfig": sha(HOME / ".gitconfig"),
        "git": git_lees(),
        "vscode": sha(VSCODE),
        "systeem": systeem_lees(),
        "ff_ini": sha(FF_BASIS / "profiles.ini"),
        "chrome_local_state": sha(CHROME_DATA / "Local State"),
        "keepass": KEEPASS.exists(),
    }
    return v


def voor(map_):
    map_.mkdir(parents=True, exist_ok=True)
    s = stand()
    print(json.dumps(s, indent=2, ensure_ascii=False), flush=True)
    (map_ / "voor.json").write_text(json.dumps(s, indent=2, ensure_ascii=False), encoding="utf-8")
    if MAC:
        # Alsof Chrome hier al eens draaide met dezelfde sleutel als de bron (zie chrome()).
        mac_sleutel_klaarzetten()


class Uitslag:
    def __init__(self):
        self.regels = []
        self.zacht = [z.strip() for z in os.environ.get("E2E_ZACHT", "").split(",") if z.strip()]

    def __call__(self, naam, goed, detail=""):
        zacht = naam in self.zacht
        self.regels.append({"naam": naam, "goed": bool(goed), "zacht": zacht, "detail": str(detail)})
        print(f"{'OK  ' if goed else ('ZACHT' if zacht else 'FOUT')} {naam}: {detail}", flush=True)

    def klaar(self, map_, stand_):
        (map_ / f"controle-{stand_}.json").write_text(json.dumps(self.regels, indent=2, ensure_ascii=False), encoding="utf-8")
        hard = [r for r in self.regels if not r["goed"] and not r["zacht"]]
        print(f"{len(self.regels)} controles, {len(hard)} fout, {sum(1 for r in self.regels if not r['goed'] and r['zacht'])} zacht fout", flush=True)
        sys.exit(1 if hard else 0)


def na(map_, verwacht_pad):
    v = json.loads(Path(verwacht_pad).read_text(encoding="utf-8"))
    ok = Uitslag()
    for rel, h in v["bestanden"].items():
        ok(f"bestand {rel}", sha(HOME / rel) == h, "zelfde inhoud" if sha(HOME / rel) == h else f"op het doel: {sha(HOME / rel)}")
    g = git_lees()
    ok("git-config", all(g[k] == w for k, w in v["git"].items()), g)
    for rel, h in v["ssh"].items():
        ok(f"ssh {rel}", sha(HOME / rel) == h, "zelfde inhoud" if sha(HOME / rel) == h else "anders of afwezig")
    sleutel = HOME / SSH_SLEUTEL
    if sleutel.is_file():
        if MAC:
            m = oct(sleutel.stat().st_mode & 0o777)
            ok("ssh-sleutel rechten 600", m == "0o600", m)
        else:
            r = run(["icacls", str(sleutel)])
            t = r.stdout if r else ""
            breed = [w for w in ("Everyone", "BUILTIN\\Users", "Authenticated Users", "Iedereen") if w in t]
            ok("ssh-sleutel alleen voor jou (icacls)", not breed and os.environ.get("USERNAME", "?").lower() in t.lower(), " | ".join(l.strip() for l in t.splitlines() if l.strip()))
    c = (HOME / ".ssh/config").read_text(encoding="utf-8", errors="replace") if (HOME / ".ssh/config").is_file() else ""
    ok("ssh config", "Host hop-proef" in c, "Host hop-proef staat erin" if "Host hop-proef" in c else c[:200])
    try:
        vs = json.loads(VSCODE.read_text(encoding="utf-8"))
        ok("VS Code-instellingen", all(vs.get(k) == w for k, w in v["vscode"].items()), vs)
    except Exception as e:
        ok("VS Code-instellingen", False, f"{VSCODE}: {e}")
    s = systeem_lees()
    donker, scrollen = systeem_klopt(s)
    ok("systeem: donker uiterlijk", donker, s)
    ok("systeem: natuurlijk scrollen uit", scrollen, s)
    ok("programma KeePassXC geïnstalleerd", KEEPASS.exists(), str(KEEPASS))
    server = Server()
    c = chrome(server, "/chrome-doel")
    ok("Chrome stuurt het cookie mee", c and COOKIE in c, f"cookie [{c}], koppen {cookie_koppen()}")
    prof = ff_profiel()
    if prof and prof.is_dir():
        c = firefox(server, prof, "/ff-doel")
        ok("Firefox stuurt het cookie mee", c and COOKIE in c, f"cookie [{c}] met profiel {prof}")
    else:
        ok("Firefox stuurt het cookie mee", False, f"geen proefprofiel in {FF_BASIS / 'profiles.ini'}")
    # Het verslag: niets mislukt buiten wat eerlijk niet kan.
    mag = [m.strip() for m in os.environ.get("E2E_MAG_MISLUKKEN", "").split(",") if m.strip()]
    verslag = json.loads((map_ / "verslag.json").read_text(encoding="utf-8"))
    for u in verslag["uitkomsten"]:
        if u["status"] == "mislukt":
            reden = " / ".join(r["nl"] for r in u["regels"])
            ok(f"verslag {u['id']}", u["id"] in mag, ("mag (verklaard): " if u["id"] in mag else "mislukt: ") + reden)
    ok("verslag: aantal onderdelen", len(verslag["uitkomsten"]) > 0, {s_: sum(1 for u in verslag["uitkomsten"] if u["status"] == s_) for s_ in ("gelukt", "deels", "mislukt", "overgeslagen")})
    ok.klaar(map_, "na")


def terug(map_, verwacht_pad):
    v = json.loads(Path(verwacht_pad).read_text(encoding="utf-8"))
    oud = json.loads((map_ / "voor.json").read_text(encoding="utf-8"))
    nu = stand()
    ok = Uitslag()
    niet = json.loads((map_ / "terug.json").read_text(encoding="utf-8"))
    ok("terugdraaien zonder fouten", not niet, niet)
    for rel in v["bestanden"]:
        ok(f"bestand weer weg {rel}", nu["bestanden"][rel] == oud["bestanden"][rel], f"nu {nu['bestanden'][rel]}, voor {oud['bestanden'][rel]}")
    for k in ("ssh", "ssh_config", "gitconfig", "git", "vscode", "systeem", "ff_ini", "keepass"):
        ok(f"terug zoals voor: {k}", nu[k] == oud[k], f"nu {nu[k]}, voor {oud[k]}")
    if nu["ff_ini"] != oud["ff_ini"]:
        # Wie schreef profiles.ini na het terugdraaien? Inhoud en draaiende Firefox-processen tonen.
        ini = FF_BASIS / "profiles.ini"
        print("--- profiles.ini na terugdraaien ---\n" + (ini.read_text(errors="replace") if ini.exists() else "(weg)"), flush=True)
        if WIN:
            r = run(["powershell", "-NoProfile", "-Command",
                     "Get-CimInstance Win32_Process -Filter \"Name='firefox.exe'\" | Select-Object ProcessId,CreationDate,CommandLine | Format-List"])
            print("--- firefox-processen ---\n" + (r.stdout if r else "?"), flush=True)
    server = Server()
    c = chrome(server, "/chrome-na-terug")
    ok("Chrome stuurt het cookie niet meer", not c or COOKIE not in c, f"cookie [{c}]")
    ok.klaar(map_, "terug")


if __name__ == "__main__":
    stand_, map_ = sys.argv[1], Path(sys.argv[2])
    if stand_ == "bereid":
        bereid(map_)
    elif stand_ == "voor":
        voor(map_)
    elif stand_ == "na":
        na(map_, sys.argv[3])
    elif stand_ == "terug":
        terug(map_, sys.argv[3])
    else:
        sys.exit(__doc__)
