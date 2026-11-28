//! App-catalogus: welke app is welke, en waar haal je hem officieel vandaan.
//! Van stroom C. De gegevens staan in `kern/data/catalogus.json.gz` (gegenereerd door
//! `catalogus/genereer.py`), worden meegebakken en kunnen ververst worden van
//! https://hop.aaltun.nl/catalogus.json.gz met [`ververs`]. Zie SPEC.md, sectie Catalogus.
//!
//! Opzoeken gaat via indexen die bij het eerste gebruik worden opgebouwd. Een naam die bij
//! meer dan één app hoort en waarbij geen app duidelijk voorgaat, geeft `None`: liever geen
//! treffer dan een verkeerde app installeren.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::sync::{OnceLock, RwLock};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MacBron {
    /// Homebrew-cask-token ("google-chrome"); downloadadres en sha256 haal je bij
    /// het installeren vers op bij https://formulae.brew.sh/api/cask/<token>.json
    pub cask: Option<String>,
    /// Mac App Store-id (adam id), als de app (ook) in de App Store staat.
    pub mas: Option<u64>,
    /// Bestandsnamen van de app ("Google Chrome.app").
    pub apps: Vec<String>,
    /// Bundel-ids ("com.google.Chrome").
    pub bundel_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WinBron {
    /// winget-id ("Google.Chrome").
    pub winget: Option<String>,
    /// Microsoft Store-id ("9NBLGGH4NNS1"), als er geen winget-id is.
    pub msstore: Option<String>,
    /// Weergavenamen zoals in "Apps en onderdelen" ("Google Chrome").
    pub namen: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CatalogusApp {
    /// Vaste sleutel, gelijk aan de cask-token als die er is ("google-chrome").
    pub sleutel: String,
    pub naam: String,
    pub homepage: Option<String>,
    pub mac: Option<MacBron>,
    pub windows: Option<WinBron>,
}

/// Zoek een Mac-app op bundel-id (eerst) of bestandsnaam ("Slack.app").
pub fn zoek_mac(bundel_id: Option<&str>, app_bestand: &str) -> Option<&'static CatalogusApp> {
    let c = huidig();
    if let Some(b) = bundel_id.map(str::trim).filter(|b| !b.is_empty()) {
        if let Some(&i) = c.bundel.get(&b.to_lowercase()) {
            return Some(&c.apps[i]);
        }
    }
    let bestand = app_sleutel(app_bestand)?;
    c.app_bestand.get(&bestand).map(|&i| &c.apps[i])
}

/// Zoek een Windows-app op winget-id (eerst) of weergavenaam.
pub fn zoek_windows(winget_id: Option<&str>, weergavenaam: &str) -> Option<&'static CatalogusApp> {
    let c = huidig();
    if let Some(w) = winget_id.map(str::trim).filter(|w| !w.is_empty()) {
        let w = w.to_lowercase();
        if let Some(&i) = c.winget.get(&w).or_else(|| c.msstore.get(&w)) {
            return Some(&c.apps[i]);
        }
    }
    let n = normaliseer_naam(weergavenaam);
    if n.is_empty() {
        return None;
    }
    c.win_naam.get(&n).map(|&i| &c.apps[i])
}

/// Op vaste sleutel.
pub fn op_sleutel(sleutel: &str) -> Option<&'static CatalogusApp> {
    let c = huidig();
    c.sleutel.get(sleutel).map(|&i| &c.apps[i])
}

/// Aantallen en datum van de catalogus die nu in gebruik is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stand {
    /// Datum van genereren, "2026-11-28".
    pub datum: String,
    pub apps: usize,
    /// Apps met zowel een Mac- als een Windows-bron.
    pub gekoppeld: usize,
}

/// Datum en aantallen van de catalogus in gebruik.
pub fn stand() -> Stand {
    let c = huidig();
    Stand {
        datum: c.datum.clone(),
        apps: c.apps.len(),
        gekoppeld: c.apps.iter().filter(|a| a.mac.is_some() && a.windows.is_some()).count(),
    }
}

/// Vervang de catalogus door een nieuwere (bijvoorbeeld van de site). Neemt gewone of
/// gzip-gecomprimeerde JSON in hetzelfde formaat als `kern/data/catalogus.json.gz`.
/// Een kapot of leeg bestand laat de huidige catalogus staan en geeft een fout.
/// Eerder teruggegeven verwijzingen blijven geldig (de oude catalogus blijft bestaan).
pub fn ververs(json: &[u8]) -> anyhow::Result<Stand> {
    let nieuw = Catalogus::laad(json)?;
    if nieuw.apps.is_empty() {
        anyhow::bail!("catalogus is leeg");
    }
    let nieuw: &'static Catalogus = Box::leak(Box::new(nieuw));
    let slot = slot();
    match slot.write() {
        Ok(mut s) => *s = nieuw,
        Err(vergiftigd) => *vergiftigd.into_inner() = nieuw,
    }
    Ok(stand())
}

/// Maakt van een weergavenaam een vergelijkbare sleutel: kleine letters, zonder wat tussen
/// haakjes staat, zonder versienummers, architectuur en taalcode.
/// "Mozilla Firefox (x64 nl)" en "Mozilla Firefox 131.0" worden allebei "mozilla firefox";
/// "7-Zip 24.08 (x64)" wordt "7-zip".
pub fn normaliseer_naam(naam: &str) -> String {
    let mut zonder = String::with_capacity(naam.len());
    let mut diepte = 0usize;
    for ch in naam.chars() {
        match ch {
            '(' | '[' | '{' => diepte += 1,
            ')' | ']' | '}' => diepte = diepte.saturating_sub(1),
            '®' | '™' | '©' => {}
            '_' | ',' | ';' | ':' | '|' | '/' | '\u{a0}' => {
                if diepte == 0 {
                    zonder.push(' ')
                }
            }
            c if diepte == 0 => zonder.extend(c.to_lowercase()),
            _ => {}
        }
    }
    let mut woorden: Vec<&str> = Vec::new();
    for w in zonder.split_whitespace() {
        let w = w.trim_matches(|c: char| c == '-' || c == '.' || c == '\'' || c == '"');
        if w.is_empty() || is_ruis(w) {
            continue;
        }
        woorden.push(w);
    }
    // Een losse afsluitende "version" of "versie" na het weghalen van het nummer.
    while matches!(woorden.last(), Some(&("version" | "versie" | "edition"))) && woorden.len() > 1 {
        woorden.pop();
    }
    woorden.join(" ")
}

fn is_ruis(w: &str) -> bool {
    const ARCH: &[&str] = &[
        "x64", "x86", "x86-64", "x86_64", "amd64", "arm64", "aarch64", "win64", "win32", "64-bit",
        "32-bit", "64bit", "32bit", "(x64)", "x64-bit", "64-bits", "32-bits",
    ];
    if ARCH.contains(&w) {
        return true;
    }
    // Versie: 24.08, 1.2.3, v2, v1.2, 2024.1.3-beta, build-achtige 10.0.19041.1
    let v = w.strip_prefix('v').unwrap_or(w);
    let mut tekens = v.chars();
    if let Some(eerste) = tekens.next() {
        if eerste.is_ascii_digit() {
            let punten = v.matches('.').count();
            let rest_ok = v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
            if rest_ok && (punten >= 1 || (w.starts_with('v') && v.chars().all(|c| c.is_ascii_digit()))) {
                // "1.2.3" of "v2"; maar "7-zip" valt hier niet onder (geen punt, geen v).
                return v.split('.').next().is_some_and(|d| d.chars().all(|c| c.is_ascii_digit()));
            }
        }
    }
    // Taalcode als losse "en-us" of "nl-nl".
    let b = w.as_bytes();
    b.len() == 5 && b[2] == b'-' && b.iter().enumerate().all(|(i, c)| i == 2 || c.is_ascii_lowercase())
}

fn app_sleutel(bestand: &str) -> Option<String> {
    let laatste = bestand
        .trim()
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()?
        .trim();
    if laatste.is_empty() {
        return None;
    }
    let l = laatste.to_lowercase();
    Some(if l.ends_with(".app") { l } else { format!("{l}.app") })
}

// ── gegevens ──

static INGEBAKKEN: &[u8] = include_bytes!("../data/catalogus.json.gz");

#[derive(Deserialize)]
struct Bestand {
    datum: String,
    apps: Vec<Ruw>,
}

/// Compacte vorm in het gegevensbestand; zie catalogus/genereer.py.
#[derive(Deserialize)]
struct Ruw {
    s: String,
    n: String,
    #[serde(default)]
    h: Option<String>,
    /// 2 = handmatige lijst, 1 = automatisch gekoppeld, 0 = de rest.
    #[serde(default)]
    p: u8,
    #[serde(default)]
    c: Option<String>,
    #[serde(default)]
    m: Option<u64>,
    #[serde(default)]
    a: Vec<String>,
    #[serde(default)]
    b: Vec<String>,
    #[serde(default)]
    w: Option<String>,
    #[serde(default)]
    st: Option<String>,
    #[serde(default)]
    wn: Vec<String>,
    /// De Windows-kant is gedeeld met een regel die voorgaat (Word en Excel delen
    /// Microsoft.Office met de Office-regel); telt op Windows een rang lager.
    #[serde(default)]
    ws: bool,
}

struct Catalogus {
    datum: String,
    apps: Vec<CatalogusApp>,
    sleutel: HashMap<String, usize>,
    bundel: HashMap<String, usize>,
    app_bestand: HashMap<String, usize>,
    winget: HashMap<String, usize>,
    msstore: HashMap<String, usize>,
    win_naam: HashMap<String, usize>,
}

fn slot() -> &'static RwLock<&'static Catalogus> {
    static SLOT: OnceLock<RwLock<&'static Catalogus>> = OnceLock::new();
    SLOT.get_or_init(|| {
        let c = Catalogus::laad(INGEBAKKEN).unwrap_or_else(|_| Catalogus::bouw(String::new(), Vec::new()));
        RwLock::new(Box::leak(Box::new(c)))
    })
}

fn huidig() -> &'static Catalogus {
    match slot().read() {
        Ok(s) => *s,
        Err(v) => *v.into_inner(),
    }
}

/// Kandidaat voor een sleutel in een index, met rang om tussen gelijke namen te kiezen.
struct Kandidaten(HashMap<String, Vec<usize>>);

impl Kandidaten {
    fn new() -> Self {
        Kandidaten(HashMap::new())
    }
    fn voeg(&mut self, sleutel: String, i: usize) {
        if sleutel.is_empty() {
            return;
        }
        let v = self.0.entry(sleutel).or_default();
        if !v.contains(&i) {
            v.push(i);
        }
    }
    /// Kiest per sleutel één app, of laat de sleutel weg als het niet eenduidig is.
    fn beslis(self, rang: &[u8], apps: &[CatalogusApp], win: bool) -> HashMap<String, usize> {
        let mut uit = HashMap::with_capacity(self.0.len());
        for (k, v) in self.0 {
            if v.len() == 1 {
                uit.insert(k, v[0]);
                continue;
            }
            let beste = v.iter().map(|&i| rang[i]).max().unwrap_or(0);
            let top: Vec<usize> = v.into_iter().filter(|&i| rang[i] == beste).collect();
            if top.len() == 1 {
                uit.insert(k, top[0]);
                continue;
            }
            if let Some(i) = kies_stam(&top, apps, win) {
                uit.insert(k, i);
            }
        }
        uit
    }
}

/// Bij gelijke rang: kies de "stam" als die er eenduidig is. Op de Mac de cask zonder '@'
/// (firefox boven firefox@esr), op Windows het winget-id waarvan alle andere een
/// verlenging zijn (Mozilla.Firefox boven Mozilla.Firefox.nl).
fn kies_stam(top: &[usize], apps: &[CatalogusApp], win: bool) -> Option<usize> {
    if win {
        let ids: Vec<(usize, String)> = top
            .iter()
            .filter_map(|&i| {
                let w = apps[i].windows.as_ref()?;
                let id = w.winget.clone().or_else(|| w.msstore.clone())?;
                Some((i, id.to_lowercase()))
            })
            .collect();
        if ids.len() != top.len() {
            return None;
        }
        let (i, kort) = ids.iter().min_by_key(|(_, id)| id.len())?;
        let alle = ids.iter().all(|(j, id)| j == i || id.starts_with(&format!("{kort}.")));
        alle.then_some(*i)
    } else {
        let zonder: Vec<usize> = top.iter().copied().filter(|&i| !apps[i].sleutel.contains('@')).collect();
        (zonder.len() == 1).then(|| zonder[0])
    }
}

impl Catalogus {
    fn laad(bytes: &[u8]) -> anyhow::Result<Catalogus> {
        let mut tekst = Vec::new();
        let bron: &[u8] = if bytes.starts_with(&[0x1f, 0x8b]) {
            flate2::read::GzDecoder::new(bytes).read_to_end(&mut tekst)?;
            &tekst
        } else {
            bytes
        };
        let b: Bestand = serde_json::from_slice(bron)?;
        let mut apps = Vec::with_capacity(b.apps.len());
        let mut rangen = Vec::with_capacity(b.apps.len());
        let mut rangen_win = Vec::with_capacity(b.apps.len());
        for r in b.apps {
            let mac = (r.c.is_some() || r.m.is_some() || !r.a.is_empty() || !r.b.is_empty()).then_some(MacBron {
                cask: r.c,
                mas: r.m,
                apps: r.a,
                bundel_ids: r.b,
            });
            let windows = (r.w.is_some() || r.st.is_some() || !r.wn.is_empty()).then_some(WinBron {
                winget: r.w,
                msstore: r.st,
                namen: r.wn,
            });
            rangen.push(r.p);
            rangen_win.push(if r.ws { r.p.saturating_sub(1) } else { r.p });
            apps.push(CatalogusApp { sleutel: r.s, naam: r.n, homepage: r.h, mac, windows });
        }
        let mut c = Catalogus::bouw(b.datum, apps);
        c.herindex(&rangen, &rangen_win);
        Ok(c)
    }

    fn bouw(datum: String, apps: Vec<CatalogusApp>) -> Catalogus {
        Catalogus {
            datum,
            apps,
            sleutel: HashMap::new(),
            bundel: HashMap::new(),
            app_bestand: HashMap::new(),
            winget: HashMap::new(),
            msstore: HashMap::new(),
            win_naam: HashMap::new(),
        }
    }

    fn herindex(&mut self, rangen: &[u8], rangen_win: &[u8]) {
        let mut bundel = Kandidaten::new();
        let mut bestand = Kandidaten::new();
        let mut winget = Kandidaten::new();
        let mut msstore = Kandidaten::new();
        let mut namen = Kandidaten::new();
        let mut sleutel = HashMap::with_capacity(self.apps.len());
        for (i, a) in self.apps.iter().enumerate() {
            sleutel.entry(a.sleutel.clone()).or_insert(i);
            if let Some(m) = &a.mac {
                for b in &m.bundel_ids {
                    bundel.voeg(b.to_lowercase(), i);
                }
                for f in &m.apps {
                    if let Some(k) = app_sleutel(f) {
                        bestand.voeg(k, i);
                    }
                }
            }
            if let Some(w) = &a.windows {
                if let Some(id) = &w.winget {
                    winget.voeg(id.to_lowercase(), i);
                }
                if let Some(id) = &w.msstore {
                    msstore.voeg(id.to_lowercase(), i);
                }
                for n in &w.namen {
                    namen.voeg(normaliseer_naam(n), i);
                }
            }
        }
        self.sleutel = sleutel;
        self.bundel = bundel.beslis(rangen, &self.apps, false);
        self.app_bestand = bestand.beslis(rangen, &self.apps, false);
        self.winget = winget.beslis(rangen_win, &self.apps, true);
        self.msstore = msstore.beslis(rangen_win, &self.apps, true);
        self.win_naam = namen.beslis(rangen_win, &self.apps, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliseren() {
        assert_eq!(normaliseer_naam("Mozilla Firefox (x64 nl)"), "mozilla firefox");
        assert_eq!(normaliseer_naam("7-Zip 24.08 (x64)"), "7-zip");
        assert_eq!(normaliseer_naam("Zoom Workplace"), "zoom workplace");
        assert_eq!(normaliseer_naam("Python 3.12.4 (64-bit)"), "python");
        assert_eq!(normaliseer_naam("Microsoft 365 Apps for enterprise - en-us"), "microsoft 365 apps for enterprise");
        assert_eq!(normaliseer_naam("Notepad++ (64-bit x64)"), "notepad++");
        assert_eq!(normaliseer_naam("VLC media player"), "vlc media player");
        assert_eq!(normaliseer_naam("Git version 2.47.1"), "git");
        assert_eq!(normaliseer_naam("Adobe Acrobat Reader DC v24"), "adobe acrobat reader dc");
        assert_eq!(normaliseer_naam("   "), "");
    }

    #[test]
    fn app_bestandsnaam() {
        assert_eq!(app_sleutel("Slack.app").as_deref(), Some("slack.app"));
        assert_eq!(app_sleutel("/Applications/Google Chrome.app/").as_deref(), Some("google chrome.app"));
        assert_eq!(app_sleutel("Slack").as_deref(), Some("slack.app"));
        assert_eq!(app_sleutel(""), None);
    }
}

/// Adres van de nieuwste catalogus op de site (gzip-JSON, zelfde formaat als ingebakken).
pub const SITE_ADRES: &str = "https://hop.aaltun.nl/catalogus.json.gz";

/// Haal de nieuwste catalogus van de site en gebruik hem. Lukt het niet (geen
/// internet), dan blijft de ingebakken catalogus gewoon staan.
pub fn ververs_van_site() -> anyhow::Result<Stand> {
    let adres = std::env::var("HOP_CATALOGUS").unwrap_or_else(|_| SITE_ADRES.to_string());
    let data = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(concat!("Hop/", env!("CARGO_PKG_VERSION")))
        .build()?
        .get(adres)
        .send()?
        .error_for_status()?
        .bytes()?;
    ververs(&data)
}
