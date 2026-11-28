//! Chromium-familie: Chrome, Edge, Brave, Arc, Vivaldi, Opera, Chromium.
//!
//! Inpakken: `Local State`, `First Run` en alle profielmappen zonder caches;
//! SQLite-bestanden via de backup-API. Plus `geheim.json` met de sleutel van de
//! bron (Mac: wachtwoord van "<Browser> Safe Storage"; Windows: de os_crypt-sleutel
//! na DPAPI). De bundel zelf is versleuteld (stroom K).
//!
//! Neerzetten: als de sleutel van het doel anders is dan die van de bron, worden
//! cookies, wachtwoorden en kaarten in de ontvangen kopie omgezet naar de sleutel
//! van het doel, in het formaat van het doel-OS. Daarna gaan `Local State` en de
//! profielen op hun plek. Mac: bestaat "<Browser> Safe Storage" nog niet, dan
//! zetten we het wachtwoord van de bron terug met toegang voor de browser (dan
//! hoeft er niets omgezet te worden). Windows: de sleutel gaat opnieuw door DPAPI
//! in `Local State`. App-gebonden cookies (v20) kunnen niet mee.

use super::dpapi_win::{sleutel_in_local_state, sleutel_uit_local_state};
use super::sleutelhanger_mac::Sleutelhanger;
use super::sqlite::{self, Telling};
use super::versleuteling::{nieuw_mac_wachtwoord, BrowserSleutel};
use super::{bron_os, meet, meta_str, onder, os_str, t, Diensten};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Toestemming, Uitkomst};
use crate::pak::{standaard_filter, Inpakker};
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Eén browser uit de Chromium-familie.
#[derive(Debug, Clone, Copy)]
pub struct Browser {
    pub id: &'static str,
    pub naam: &'static str,
    /// Map met gebruikersgegevens, relatief aan de thuismap.
    pub mac_map: Option<&'static str>,
    pub win_map: Option<&'static str>,
    /// Sleutelhangeritem op de Mac.
    pub mac_dienst: &'static str,
    pub mac_account: &'static str,
    /// Naam van de app-bundel in de programmamap.
    pub mac_app: &'static str,
    pub mac_proces: &'static str,
    pub win_proces: &'static str,
}

pub const BROWSERS: &[Browser] = &[
    Browser {
        id: "chrome",
        naam: "Google Chrome",
        mac_map: Some("Library/Application Support/Google/Chrome"),
        win_map: Some("AppData/Local/Google/Chrome/User Data"),
        mac_dienst: "Chrome Safe Storage",
        mac_account: "Chrome",
        mac_app: "Google Chrome.app",
        mac_proces: "Google Chrome",
        win_proces: "chrome",
    },
    Browser {
        id: "edge",
        naam: "Microsoft Edge",
        mac_map: Some("Library/Application Support/Microsoft Edge"),
        win_map: Some("AppData/Local/Microsoft/Edge/User Data"),
        mac_dienst: "Microsoft Edge Safe Storage",
        mac_account: "Microsoft Edge",
        mac_app: "Microsoft Edge.app",
        mac_proces: "Microsoft Edge",
        win_proces: "msedge",
    },
    Browser {
        id: "brave",
        naam: "Brave",
        mac_map: Some("Library/Application Support/BraveSoftware/Brave-Browser"),
        win_map: Some("AppData/Local/BraveSoftware/Brave-Browser/User Data"),
        mac_dienst: "Brave Safe Storage",
        mac_account: "Brave",
        mac_app: "Brave Browser.app",
        mac_proces: "Brave Browser",
        win_proces: "brave",
    },
    Browser {
        id: "arc",
        naam: "Arc",
        mac_map: Some("Library/Application Support/Arc/User Data"),
        // Arc voor Windows is een Store-pakket; de naam van de pakketmap eindigt op
        // een uitgeversdeel. Is Arc er (nog) niet, dan gaan alleen de bladwijzers mee.
        win_map: Some("AppData/Local/Packages/TheBrowserCompany.Arc_*/LocalCache/Local/Arc/User Data"),
        mac_dienst: "Arc Safe Storage",
        mac_account: "Arc",
        mac_app: "Arc.app",
        mac_proces: "Arc",
        win_proces: "Arc",
    },
    Browser {
        id: "vivaldi",
        naam: "Vivaldi",
        mac_map: Some("Library/Application Support/Vivaldi"),
        win_map: Some("AppData/Local/Vivaldi/User Data"),
        mac_dienst: "Vivaldi Safe Storage",
        mac_account: "Vivaldi",
        mac_app: "Vivaldi.app",
        mac_proces: "Vivaldi",
        win_proces: "vivaldi",
    },
    Browser {
        id: "opera",
        naam: "Opera",
        mac_map: Some("Library/Application Support/com.operasoftware.Opera"),
        win_map: Some("AppData/Roaming/Opera Software/Opera Stable"),
        mac_dienst: "Opera Safe Storage",
        mac_account: "Opera",
        mac_app: "Opera.app",
        mac_proces: "Opera",
        win_proces: "opera",
    },
    Browser {
        id: "chromium",
        naam: "Chromium",
        mac_map: Some("Library/Application Support/Chromium"),
        win_map: Some("AppData/Local/Chromium/User Data"),
        mac_dienst: "Chromium Safe Storage",
        mac_account: "Chromium",
        mac_app: "Chromium.app",
        mac_proces: "Chromium",
        win_proces: "chromium",
    },
];

impl Browser {
    pub fn op_id(id: &str) -> Option<&'static Browser> {
        BROWSERS.iter().find(|b| b.id == id)
    }
    /// De gebruikersmap onder `thuis`. Een deel dat op `*` eindigt is een voorvoegsel
    /// van een bestaande map (pakketmappen op Windows); is die er niet, dan None.
    pub fn map(&self, os: Os, thuis: &Path) -> Option<PathBuf> {
        let rel = match os {
            Os::Mac => self.mac_map?,
            Os::Windows => self.win_map?,
        };
        let mut p = thuis.to_path_buf();
        for deel in rel.split('/') {
            match deel.strip_suffix('*') {
                Some(voor) => {
                    let mut namen: Vec<String> = fs::read_dir(&p).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(voor)).collect();
                    namen.sort();
                    p.push(namen.into_iter().next()?);
                }
                None => p.push(deel),
            }
        }
        Some(p)
    }
    /// Bestaat deze browser op dit OS (los van of hij geïnstalleerd is)?
    pub fn bestaat_op(&self, os: Os) -> bool {
        match os {
            Os::Mac => self.mac_map.is_some(),
            Os::Windows => self.win_map.is_some(),
        }
    }
    pub fn proces(&self, os: Os) -> &'static str {
        match os {
            Os::Mac => self.mac_proces,
            Os::Windows => self.win_proces,
        }
    }
}

/// Databases met versleutelde velden, relatief aan een profielmap.
pub const DATABASES: &[&str] = &["Cookies", "Network/Cookies", "Login Data", "Login Data For Account", "Web Data", "Account Web Data"];

/// Mappen in de wortel van de gebruikersmap die het meenemen waard zijn.
/// De rest (onderdelen die de browser zelf ophaalt) blijft achter.
fn wortel_bestanden() -> &'static [&'static str] {
    &["Local State", "First Run"]
}

/// Extra weg te laten mappen binnen een profiel, naast `standaard_filter`.
const PROFIEL_WEG: &[&str] = &[
    "GPUPersistentCache", "GraphiteDawnCache", "Download Service", "Site Characteristics Database",
    "Segmentation Platform", "optimization_guide_hint_cache_store", "optimization_guide_prediction_model_downloads",
    "BudgetDatabase", "VideoDecodeStats", "heavy_ad_intervention_opt_out.db", "Thumbnails",
];

pub fn profiel_filter(rel: &Path, m: &std::fs::Metadata) -> bool {
    if !standaard_filter(rel, m) {
        return false;
    }
    let weg = rel.components().any(|c| PROFIEL_WEG.iter().any(|w| c.as_os_str() == std::ffi::OsStr::new(w)));
    if weg {
        return false;
    }
    if m.is_file() {
        if let Some(n) = rel.file_name().and_then(|n| n.to_str()) {
            if sqlite::is_bijbestand(n) {
                return false;
            }
        }
    }
    true
}

/// De profielmappen (namen) in een gebruikersmap. Uit `Local State`, anders wat er staat.
/// Een lege naam betekent: de gebruikersmap is zelf het profiel (Opera).
pub fn profielen(map: &Path) -> Vec<(String, String)> {
    let mut uit = vec![];
    if let Ok(data) = fs::read(map.join("Local State")) {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&data) {
            if let Some(cache) = v.pointer("/profile/info_cache").and_then(|c| c.as_object()) {
                for (dir, info) in cache {
                    if map.join(dir).is_dir() {
                        let naam = info.get("name").and_then(|n| n.as_str()).unwrap_or(dir).to_string();
                        uit.push((dir.clone(), naam));
                    }
                }
            }
        }
    }
    if uit.is_empty() {
        if let Ok(rd) = fs::read_dir(map) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if (n == "Default" || n.starts_with("Profile ")) && e.path().join("Preferences").is_file() {
                    uit.push((n.clone(), n));
                }
            }
        }
    }
    if uit.is_empty() && map.join("Preferences").is_file() {
        uit.push((String::new(), "Opera".into()));
    }
    uit.sort();
    uit
}

/// Telt de bladwijzers (url-knopen) in een `Bookmarks`-bestand.
fn tel_bladwijzers(pad: &Path) -> u64 {
    fn tel(v: &serde_json::Value) -> u64 {
        match v {
            serde_json::Value::Object(o) => {
                let eigen = u64::from(o.get("type").and_then(|t| t.as_str()) == Some("url"));
                eigen + o.values().map(tel).sum::<u64>()
            }
            serde_json::Value::Array(a) => a.iter().map(tel).sum(),
            _ => 0,
        }
    }
    fs::read(pad).ok().and_then(|d| serde_json::from_slice(&d).ok()).map(|v: serde_json::Value| tel(&v)).unwrap_or(0)
}

/// Wat er in `geheim.json` staat.
#[derive(Serialize, Deserialize)]
#[serde(tag = "soort", rename_all = "snake_case")]
pub enum Geheim {
    /// Mac: wachtwoord van "<Browser> Safe Storage" (zoals het in de sleutelhanger staat).
    Mac { dienst: String, account: String, wachtwoord: String },
    /// Windows: de os_crypt-sleutel, base64.
    Windows { sleutel: String },
}

impl Geheim {
    pub fn sleutel(&self) -> Result<BrowserSleutel> {
        use base64::Engine;
        match self {
            Geheim::Mac { wachtwoord, .. } => Ok(BrowserSleutel::mac(wachtwoord.as_bytes())),
            Geheim::Windows { sleutel } => {
                let b = base64::engine::general_purpose::STANDARD.decode(sleutel)?;
                let arr: [u8; 32] = b.as_slice().try_into().map_err(|_| anyhow!("sleutel heeft niet 32 bytes"))?;
                Ok(BrowserSleutel::Gcm(arr))
            }
        }
    }
}

fn dekking(bron: Os, doel: Os, b: &Browser) -> Dekking {
    let google = t(
        "Sommige sites, zoals je Google-account, kunnen vragen om opnieuw in te loggen.",
        "Some sites, like your Google account, may ask you to sign in again.",
    );
    if !b.bestaat_op(doel) {
        return Dekking::Deels(t(
            &format!("Alleen je bladwijzers, in je standaardbrowser. {} bestaat hier niet op dezelfde manier.", b.naam),
            &format!("Only your bookmarks, in your default browser. {} does not exist here in the same way.", b.naam),
        ));
    }
    match (bron, doel) {
        (Os::Mac, Os::Mac) => Dekking::Volledig,
        (Os::Windows, Os::Windows) => Dekking::Deels(t(
            "Sites die aan dit apparaat gebonden zijn (zoals Google) vragen om opnieuw in te loggen.",
            "Sites that are tied to this device (like Google) will ask you to sign in again.",
        )),
        _ => Dekking::Deels(google),
    }
}

pub struct ChromiumVerzamelaar {
    pub d: Diensten,
}

impl Verzamelaar for ChromiumVerzamelaar {
    fn naam(&self) -> &'static str {
        "chromium"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let os = omg.apparaat.os;
        let mut uit = vec![];
        for b in BROWSERS {
            let Some(map) = b.map(os, &omg.thuis) else { continue };
            if !map.join("Local State").is_file() {
                continue;
            }
            let profs = profielen(&map);
            if profs.is_empty() {
                continue;
            }
            let (mut bytes, mut n, mut bladw) = (0u64, 0u64, 0u64);
            for (dir, _) in &profs {
                let (b2, n2) = meet(&map.join(dir), &profiel_filter);
                bytes += b2;
                n += n2;
                bladw += tel_bladwijzers(&map.join(dir).join("Bookmarks"));
            }
            let prof_nl = if profs.len() == 1 { "1 profiel".to_string() } else { format!("{} profielen", profs.len()) };
            let prof_en = if profs.len() == 1 { "1 profile".to_string() } else { format!("{} profiles", profs.len()) };
            uit.push(Onderdeel {
                id: format!("browser:{}", b.id),
                soort: Soort::Browsers,
                naam: t(b.naam, b.naam),
                uitleg: Some(t(
                    &format!("{prof_nl}, {bladw} bladwijzers, ingelogde sites en wachtwoorden"),
                    &format!("{prof_en}, {bladw} bookmarks, signed-in sites and passwords"),
                )),
                grootte: bytes,
                aantal: Some(n),
                standaard_aan: true,
                hoort_bij: None,
                naar_mac: dekking(os, Os::Mac, b),
                naar_windows: dekking(os, Os::Windows, b),
                icoon: None,
                vraagt: if os == Os::Mac { vec![Toestemming::Sleutelhanger { aantal: 1 }] } else { vec![] },
                sluit_eerst: vec![b.proces(os).to_string()],
                meta: serde_json::json!({ "browser": b.id, "map": map, "profielen": profs.iter().map(|p| &p.0).collect::<Vec<_>>() }),
            });
        }
        Ok(uit)
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let id = meta_str(&o.meta, "browser").ok_or_else(|| anyhow!("onbekende browser"))?;
        let b = Browser::op_id(id).ok_or_else(|| anyhow!("onbekende browser {id}"))?;
        let os = omg.apparaat.os;
        let map = b.map(os, &omg.thuis).ok_or_else(|| anyhow!("{} niet gevonden", b.naam))?;

        // Eerst de sleutel: zonder sleutel gaan ingelogde sites en wachtwoorden niet mee.
        let mut geen_sleutel: Option<String> = None;
        let geheim: Option<Geheim> = match os {
            Os::Mac if omg.proef => None,
            Os::Mac => {
                let kc = Sleutelhanger::new(omg.uitvoerder.as_ref(), self.d.sleutelhanger.clone());
                // Het echte account uit de lijst (vraagt niets); de tabel is alleen terugval.
                let account = kc
                    .lijst()
                    .ok()
                    .and_then(|l| l.into_iter().find(|i| i.dienst == b.mac_dienst).map(|i| i.account))
                    .unwrap_or_else(|| b.mac_account.to_string());
                match kc.lees(b.mac_dienst, None) {
                    Ok(w) => Some(Geheim::Mac {
                        dienst: b.mac_dienst.into(),
                        account,
                        wachtwoord: String::from_utf8_lossy(&w).into_owned(),
                    }),
                    Err(e) => {
                        geen_sleutel = Some(format!("{e:#}"));
                        None
                    }
                }
            }
            Os::Windows => {
                let ls: serde_json::Value = serde_json::from_slice(&fs::read(map.join("Local State"))?)?;
                match sleutel_uit_local_state(&ls, self.d.dpapi.as_ref()) {
                    Ok(Some(k)) => {
                        use base64::Engine;
                        Some(Geheim::Windows { sleutel: base64::engine::general_purpose::STANDARD.encode(k) })
                    }
                    // Oude Chrome (van voor versie 80): geen os_crypt-sleutel, alles is een
                    // rauwe DPAPI-waarde. Wij maken hier een sleutel en zetten die waarden
                    // er hieronder mee om, zodat ze buiten dit apparaat leesbaar zijn.
                    Ok(None) => match BrowserSleutel::nieuw_gcm()? {
                        BrowserSleutel::Gcm(k) => {
                            use base64::Engine;
                            Some(Geheim::Windows { sleutel: base64::engine::general_purpose::STANDARD.encode(k) })
                        }
                        _ => None,
                    },
                    Err(e) => {
                        geen_sleutel = Some(format!("{e:#}"));
                        None
                    }
                }
            }
        };
        if let Some(g) = &geheim {
            pak.gegevens("geheim.json", &serde_json::to_vec(g)?)?;
        }

        // Wortelbestanden.
        let mut totaal = 0u64;
        for n in wortel_bestanden() {
            let p = map.join(n);
            if p.is_file() {
                pak.bestand(&format!("data/{n}"), &p)?;
                totaal += p.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
        // Profielen.
        let profs = profielen(&map);
        let mut overgeslagen: Vec<String> = vec![];
        let win_sleutel = match (&geheim, os) {
            (Some(g @ Geheim::Windows { .. }), Os::Windows) => g.sleutel().ok(),
            _ => None,
        };
        for (dir, _) in &profs {
            if pak.geannuleerd() {
                bail!("geannuleerd");
            }
            let bron = if dir.is_empty() { map.clone() } else { map.join(dir) };
            let doel_basis = if dir.is_empty() { "data".to_string() } else { format!("data/{dir}") };
            let mut it = walkdir::WalkDir::new(&bron).follow_links(false).min_depth(1).into_iter();
            while let Some(e) = it.next() {
                let Ok(e) = e else { continue };
                let Ok(rel) = e.path().strip_prefix(&bron) else { continue };
                let Ok(m) = e.path().symlink_metadata() else { continue };
                // Opera: de wortel is het profiel; Local State staat al in de bundel.
                let in_wortel_al = dir.is_empty() && rel.components().count() == 1 && wortel_bestanden().iter().any(|w| rel == Path::new(w));
                if !profiel_filter(rel, &m) || in_wortel_al {
                    if m.is_dir() {
                        it.skip_current_dir();
                    }
                    continue;
                }
                if !m.is_file() {
                    continue;
                }
                let rel_s = rel.to_string_lossy().replace('\\', "/");
                let doel = format!("{doel_basis}/{rel_s}");
                if sqlite::is_sqlite(e.path()) {
                    let tmp = sqlite::tijdelijk_pad("db");
                    if let Err(err) = sqlite::kopie(e.path(), &tmp.0) {
                        overgeslagen.push(format!("{rel_s}: {err:#}"));
                        continue;
                    }
                    if let Some(k) = &win_sleutel {
                        if DATABASES.contains(&rel_s.as_str()) {
                            let _ = sqlite::normaliseer_dpapi(&tmp.0, k, self.d.dpapi.as_ref());
                        }
                    }
                    pak.bestand(&doel, &tmp.0)?;
                } else if let Err(err) = pak.bestand(&doel, e.path()) {
                    // In gebruik of onleesbaar: dat ene bestand overslaan.
                    overgeslagen.push(format!("{rel_s}: {err:#}"));
                    continue;
                }
                totaal += m.len();
                pak.gedaan(m.len());
            }
        }

        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: Soort::Browsers,
            naam: o.naam.clone(),
            code: "browser.chromium".into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte: totaal,
            meta: serde_json::json!({
                "browser": b.id,
                "os": os_str(os),
                "profielen": profs.iter().map(|p| &p.0).collect::<Vec<_>>(),
                "sleutel": geheim.is_some(),
                "geen_sleutel": geen_sleutel,
                "overgeslagen": overgeslagen.len(),
            }),
        })
    }
}

pub struct ChromiumHersteller {
    pub d: Diensten,
}

/// Wat de sleutelstap op het doel opleverde.
struct DoelSleutel {
    sleutel: Option<BrowserSleutel>,
    kop: [u8; 3],
    regels: Vec<crate::model::Tekst>,
    handmatig: Vec<Stap>,
}

impl ChromiumHersteller {
    fn sleutel_mac(&self, b: &Browser, geheim: Option<&Geheim>, h: &mut Herstel) -> Result<DoelSleutel> {
        let kc = Sleutelhanger::new(h.uitvoerder.as_ref(), self.d.sleutelhanger.clone());
        let mut ds = DoelSleutel { sleutel: None, kop: self.d.mac_kop, regels: vec![], handmatig: vec![] };
        if kc.bestaat(b.mac_dienst, None)? {
            // Er staat al een sleutel (de browser draaide hier al): die blijft, wij zetten om.
            match kc.lees(b.mac_dienst, None) {
                Ok(w) => ds.sleutel = Some(BrowserSleutel::mac(&w)),
                Err(_) => ds.regels.push(t(
                    "De sleutelhanger gaf de sleutel van deze browser niet vrij; ingelogde sites en wachtwoorden zijn niet overgezet.",
                    "The keychain did not release this browser's key; signed-in sites and passwords were not moved.",
                )),
            }
            return Ok(ds);
        }
        let (wachtwoord, account) = match geheim {
            Some(Geheim::Mac { wachtwoord, account, .. }) => (wachtwoord.clone(), account.clone()),
            _ => (nieuw_mac_wachtwoord()?, b.mac_account.to_string()),
        };
        let app = h.programmas.join(b.mac_app);
        let apps: Vec<&Path> = if app.exists() { vec![app.as_path()] } else { vec![] };
        kc.schrijf(b.mac_dienst, &account, Some(b.mac_dienst), wachtwoord.as_bytes(), &apps)?;
        let tegen = kc.verwijder_opdracht(b.mac_dienst, &account);
        let tegen_ref: Vec<&str> = tegen.iter().map(|s| s.as_str()).collect();
        h.bij_terugdraaien("security", &tegen_ref);
        ds.sleutel = Some(BrowserSleutel::mac(wachtwoord.as_bytes()));
        ds.handmatig.push(Stap {
            tekst: t(
                &format!("Vraagt je Mac bij de eerste start van {} om je wachtwoord voor \"{}\"? Typ het en kies Altijd toestaan.", b.naam, b.mac_dienst),
                &format!("If your Mac asks for your password for \"{}\" when {} first starts, enter it and choose Always Allow.", b.mac_dienst, b.naam),
            ),
            open: None,
            knop: None,
        });
        Ok(ds)
    }

    fn sleutel_windows(&self, geheim: Option<&Geheim>, data: &Path) -> Result<DoelSleutel> {
        let sleutel = match geheim {
            Some(g @ Geheim::Windows { .. }) => g.sleutel()?,
            _ => BrowserSleutel::nieuw_gcm()?,
        };
        let BrowserSleutel::Gcm(k) = &sleutel else { bail!("geen Windows-sleutel") };
        let ls_pad = data.join("Local State");
        let mut ls: serde_json::Value = match fs::read(&ls_pad) {
            Ok(d) => serde_json::from_slice(&d).unwrap_or_else(|_| serde_json::json!({})),
            Err(_) => serde_json::json!({}),
        };
        sleutel_in_local_state(&mut ls, k, self.d.dpapi.as_ref())?;
        fs::write(&ls_pad, serde_json::to_vec(&ls)?)?;
        Ok(DoelSleutel { sleutel: Some(sleutel), kop: *b"v10", regels: vec![], handmatig: vec![] })
    }
}

/// Mac-doel: de Windows-sleutel uit `Local State` heeft daar geen zin.
fn local_state_voor_mac(data: &Path) -> Result<()> {
    let p = data.join("Local State");
    let Ok(d) = fs::read(&p) else { return Ok(()) };
    let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&d) else { return Ok(()) };
    if let Some(o) = v.as_object_mut() {
        o.remove("os_crypt");
    }
    fs::write(p, serde_json::to_vec(&v)?)?;
    Ok(())
}

/// Kruislings: paden van het oude OS in de voorkeuren laten vallen.
fn voorkeuren_kruislings(profiel: &Path) {
    let p = profiel.join("Preferences");
    let Ok(d) = fs::read(&p) else { return };
    let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&d) else { return };
    for (groep, sleutel) in [("download", "default_directory"), ("savefile", "default_directory"), ("selectfile", "last_directory")] {
        if let Some(g) = v.get_mut(groep).and_then(|g| g.as_object_mut()) {
            g.remove(sleutel);
        }
    }
    if let Ok(nieuw) = serde_json::to_vec(&v) {
        let _ = fs::write(p, nieuw);
    }
}

impl Hersteller for ChromiumHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["browser.chromium"]
    }

    fn sluit_eerst(&self, inhoud: &OnderdeelInhoud) -> Vec<String> {
        meta_str(&inhoud.meta, "browser")
            .and_then(Browser::op_id)
            .map(|b| vec![b.proces(Os::huidig()).to_string()])
            .unwrap_or_default()
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let id = meta_str(&inhoud.meta, "browser").ok_or_else(|| anyhow!("onbekende browser"))?;
        let b = Browser::op_id(id).ok_or_else(|| anyhow!("onbekende browser {id}"))?;
        let bron = bron_os(&inhoud.meta);
        let doel_os = h.doel.os;
        let data = map.join("data");
        let mut u = Uitkomst::gelukt(&inhoud.id);

        let Some(doel_map) = b.map(doel_os, &h.thuis) else {
            // Bestaat hier niet: alleen de bladwijzers naar de standaardbrowser.
            return super::bladwijzers::chromium_naar_standaard(inhoud, &data, b.naam, h);
        };

        let geheim: Option<Geheim> = fs::read(map.join("geheim.json")).ok().and_then(|d| serde_json::from_slice(&d).ok());
        let bron_sleutel = geheim.as_ref().map(|g| g.sleutel()).transpose()?;

        let ds = match doel_os {
            Os::Mac => {
                local_state_voor_mac(&data)?;
                if geheim.is_some() || bron == Os::Windows {
                    self.sleutel_mac(b, geheim.as_ref(), h)?
                } else {
                    DoelSleutel { sleutel: None, kop: self.d.mac_kop, regels: vec![], handmatig: vec![] }
                }
            }
            Os::Windows => self.sleutel_windows(geheim.as_ref(), &data)?,
        };
        u.regels.extend(ds.regels.clone());
        u.handmatig.extend(ds.handmatig.clone());

        // Omzetten in de ontvangen kopie, vóór het neerzetten.
        let profs: Vec<String> = inhoud
            .meta
            .get("profielen")
            .and_then(|p| p.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let (mut cookies, mut wachtwoorden) = (Telling::default(), Telling::default());
        let zelfde = bron == doel_os && bron_sleutel.is_some() && bron_sleutel == ds.sleutel;
        for p in &profs {
            let pm = if p.is_empty() { data.clone() } else { data.join(p) };
            if bron != doel_os {
                voorkeuren_kruislings(&pm);
            }
            for db in DATABASES {
                let pad = onder(&pm, db);
                if !pad.is_file() {
                    continue;
                }
                let tel = match (&bron_sleutel, &ds.sleutel) {
                    // Windows-bron: ook bij dezelfde sleutel, om app-gebonden cookies (v20) weg te halen.
                    (Some(van), Some(naar)) if !zelfde || bron == Os::Windows => sqlite::zet_om(&pad, van, naar, &ds.kop)
                        .with_context(|| format!("{db} omzetten"))?,
                    (_, Some(naar)) => sqlite::tel(&pad, naar).unwrap_or_default(),
                    _ => Telling::default(),
                };
                if db.ends_with("Cookies") {
                    cookies.plus(tel);
                } else if db.starts_with("Login Data") {
                    wachtwoorden.plus(tel);
                }
            }
        }

        // Neerzetten: wortelbestanden en profielen, elk apart (bestaande gaan naar de terugzetmap).
        let rd = fs::read_dir(&data).with_context(|| format!("{} ontbreekt in de bundel", b.naam))?;
        let mut namen: Vec<_> = rd.flatten().map(|e| e.file_name()).collect();
        namen.sort();
        for n in namen {
            if h.geannuleerd() {
                bail!("geannuleerd");
            }
            h.plaats(&data.join(&n), &doel_map.join(&n))?;
        }

        let n_prof = profs.len();
        u.regels.push(t(
            &format!("{} {} neergezet", n_prof, if n_prof == 1 { "profiel" } else { "profielen" }),
            &format!("{} {} restored", n_prof, if n_prof == 1 { "profile" } else { "profiles" }),
        ));
        if cookies.omgezet > 0 {
            u.regels.push(t(&format!("{} cookies (ingelogde sites)", cookies.omgezet), &format!("{} cookies (signed-in sites)", cookies.omgezet)));
        }
        if wachtwoorden.omgezet > 0 {
            u.regels.push(t(&format!("{} opgeslagen wachtwoorden", wachtwoorden.omgezet), &format!("{} saved passwords", wachtwoorden.omgezet)));
        }
        let verloren = cookies.gebonden + cookies.kapot + wachtwoorden.gebonden + wachtwoorden.kapot;
        if verloren > 0 {
            u.status = Status::Deels;
            u.regels.push(t(
                &format!("{verloren} inloggegevens waren aan het oude apparaat gebonden en kwamen niet mee"),
                &format!("{verloren} sign-ins were tied to the old device and could not be moved"),
            ));
        }
        if geheim.is_none() {
            u.status = Status::Deels;
            u.regels.push(t(
                "Zonder de sleutel van het oude apparaat komen ingelogde sites en wachtwoorden niet mee",
                "Without the old device's key, signed-in sites and passwords could not be moved",
            ));
        }
        if u.status == Status::Deels || bron != doel_os {
            u.handmatig.push(Stap {
                tekst: t(
                    &format!("Open {} en log opnieuw in waar dat gevraagd wordt. Zet synchronisatie aan, dan blijft alles ook in de toekomst bewaard.", b.naam),
                    &format!("Open {} and sign in again where asked. Turn on sync so everything stays saved in the future.", b.naam),
                ),
                open: None,
                knop: None,
            });
        }
        Ok(u)
    }
}
