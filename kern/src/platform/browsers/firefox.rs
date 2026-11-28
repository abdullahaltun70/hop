//! Firefox-familie (Firefox, Zen, LibreWolf, Waterfox, Floorp) op beide OS'en.
//!
//! Het profiel is overdraagbaar tussen apparaten en OS'en: cookies staan
//! onversleuteld in `cookies.sqlite`, wachtwoorden in `logins.json` met de sleutel
//! in `key4.db` (niet aan het apparaat gebonden, tenzij er een hoofdwachtwoord is,
//! en dan reist dat wachtwoord gewoon mee). Op het doel zetten we de profielen in
//! `Profiles/` en passen `profiles.ini` (en `installs.ini`) aan zodat ons
//! hoofdprofiel het standaardprofiel is.

use super::sqlite;
use super::{bron_os, meet, meta_str, onder, os_str, t};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Uitkomst};
use crate::pak::{standaard_filter, Inpakker};
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy)]
pub struct Firefox {
    pub id: &'static str,
    pub naam: &'static str,
    pub mac_map: &'static str,
    pub win_map: &'static str,
    pub mac_proces: &'static str,
    pub win_proces: &'static str,
}

pub const FIREFOXEN: &[Firefox] = &[
    Firefox { id: "firefox", naam: "Firefox", mac_map: "Library/Application Support/Firefox", win_map: "AppData/Roaming/Mozilla/Firefox", mac_proces: "firefox", win_proces: "firefox" },
    Firefox { id: "zen", naam: "Zen", mac_map: "Library/Application Support/zen", win_map: "AppData/Roaming/zen", mac_proces: "zen", win_proces: "zen" },
    Firefox { id: "librewolf", naam: "LibreWolf", mac_map: "Library/Application Support/librewolf", win_map: "AppData/Roaming/librewolf", mac_proces: "librewolf", win_proces: "librewolf" },
    Firefox { id: "waterfox", naam: "Waterfox", mac_map: "Library/Application Support/Waterfox", win_map: "AppData/Roaming/Waterfox", mac_proces: "waterfox", win_proces: "waterfox" },
    Firefox { id: "floorp", naam: "Floorp", mac_map: "Library/Application Support/Floorp", win_map: "AppData/Roaming/Floorp", mac_proces: "floorp", win_proces: "floorp" },
];

impl Firefox {
    pub fn op_id(id: &str) -> Option<&'static Firefox> {
        FIREFOXEN.iter().find(|f| f.id == id)
    }
    pub fn map(&self, os: Os, thuis: &Path) -> PathBuf {
        onder(thuis, if os == Os::Mac { self.mac_map } else { self.win_map })
    }
}

// ── profiles.ini ──

/// Een INI-bestand met behoud van volgorde.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    pub secties: Vec<(String, Vec<(String, String)>)>,
}

impl Ini {
    pub fn lees(tekst: &str) -> Ini {
        let mut ini = Ini::default();
        for regel in tekst.lines() {
            let r = regel.trim();
            if r.is_empty() || r.starts_with(';') || r.starts_with('#') {
                continue;
            }
            if let Some(s) = r.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                ini.secties.push((s.to_string(), vec![]));
            } else if let Some((k, v)) = r.split_once('=') {
                if let Some(last) = ini.secties.last_mut() {
                    last.1.push((k.trim().to_string(), v.trim().to_string()));
                }
            }
        }
        ini
    }
    pub fn schrijf(&self) -> String {
        let mut s = String::new();
        for (naam, kv) in &self.secties {
            s.push_str(&format!("[{naam}]\n"));
            for (k, v) in kv {
                s.push_str(&format!("{k}={v}\n"));
            }
            s.push('\n');
        }
        s
    }
    pub fn waarde(&self, sectie: &str, k: &str) -> Option<&str> {
        self.secties.iter().find(|(n, _)| n == sectie)?.1.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str())
    }
    fn zet(kv: &mut Vec<(String, String)>, k: &str, v: &str) {
        match kv.iter_mut().find(|(kk, _)| kk == k) {
            Some(x) => x.1 = v.to_string(),
            None => kv.push((k.to_string(), v.to_string())),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Profiel {
    pub naam: String,
    /// Mapnaam (laatste deel van het pad).
    pub map: String,
    /// Volledig pad op de bron.
    pub pad: PathBuf,
    pub standaard: bool,
}

/// De profielen uit `profiles.ini`. Het standaardprofiel komt uit een
/// [Install...]-sectie als die er is, anders uit Default=1.
pub fn profielen(basis: &Path) -> Vec<Profiel> {
    let Ok(tekst) = fs::read_to_string(basis.join("profiles.ini")) else { return vec![] };
    let ini = Ini::lees(&tekst);
    let install_default: Option<String> = ini.secties.iter().find(|(n, _)| n.starts_with("Install")).and_then(|(n, _)| ini.waarde(n, "Default").map(String::from));
    let mut uit = vec![];
    for (n, kv) in &ini.secties {
        if !n.starts_with("Profile") {
            continue;
        }
        let get = |k: &str| kv.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.as_str());
        let Some(rel) = get("Path") else { continue };
        let relatief = get("IsRelative") != Some("0");
        let pad = if relatief { onder(basis, &rel.replace('\\', "/")) } else { PathBuf::from(rel) };
        if !pad.is_dir() {
            continue;
        }
        let map = pad.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let standaard = match &install_default {
            Some(d) => d.replace('\\', "/") == rel.replace('\\', "/"),
            None => get("Default") == Some("1"),
        };
        uit.push(Profiel { naam: get("Name").unwrap_or(&map).to_string(), map, pad, standaard });
    }
    if !uit.iter().any(|p| p.standaard) {
        if let Some(p) = uit.first_mut() {
            p.standaard = true;
        }
    }
    uit
}

const PROFIEL_WEG: &[&str] = &[
    "cache2", "startupCache", "thumbnails", "safebrowsing", "crashes", "minidumps", "datareporting", "saved-telemetry-pings",
    "shader-cache", "jumpListCache", "OfflineCache", "lock", "Telemetry.ShutdownTime.txt",
];

pub fn profiel_filter(rel: &Path, m: &std::fs::Metadata) -> bool {
    if !standaard_filter(rel, m) {
        return false;
    }
    if rel.components().any(|c| PROFIEL_WEG.iter().any(|w| c.as_os_str() == std::ffi::OsStr::new(w))) {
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

pub struct FirefoxVerzamelaar;

impl Verzamelaar for FirefoxVerzamelaar {
    fn naam(&self) -> &'static str {
        "firefox"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let os = omg.apparaat.os;
        let mut uit = vec![];
        for f in FIREFOXEN {
            let basis = f.map(os, &omg.thuis);
            let profs = profielen(&basis);
            if profs.is_empty() {
                continue;
            }
            let (mut bytes, mut n) = (0, 0);
            for p in &profs {
                let (b, c) = meet(&p.pad, &profiel_filter);
                bytes += b;
                n += c;
            }
            let (nl, en) = if profs.len() == 1 { ("1 profiel".to_string(), "1 profile".to_string()) } else { (format!("{} profielen", profs.len()), format!("{} profiles", profs.len())) };
            uit.push(Onderdeel {
                id: format!("browser:{}", f.id),
                soort: Soort::Browsers,
                naam: t(f.naam, f.naam),
                uitleg: Some(t(&format!("{nl}: bladwijzers, ingelogde sites, wachtwoorden, extensies"), &format!("{en}: bookmarks, signed-in sites, passwords, add-ons"))),
                grootte: bytes,
                aantal: Some(n),
                standaard_aan: true,
                hoort_bij: None,
                naar_mac: Dekking::Volledig,
                naar_windows: Dekking::Volledig,
                icoon: None,
                vraagt: vec![],
                sluit_eerst: vec![if os == Os::Mac { f.mac_proces } else { f.win_proces }.to_string()],
                meta: serde_json::json!({ "browser": f.id }),
            });
        }
        Ok(uit)
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let f = meta_str(&o.meta, "browser").and_then(Firefox::op_id).ok_or_else(|| anyhow!("onbekende browser"))?;
        let basis = f.map(omg.apparaat.os, &omg.thuis);
        let profs = profielen(&basis);
        let mut totaal = 0;
        for p in &profs {
            let mut it = walkdir::WalkDir::new(&p.pad).follow_links(false).min_depth(1).into_iter();
            while let Some(e) = it.next() {
                if pak.geannuleerd() {
                    bail!("geannuleerd");
                }
                let Ok(e) = e else { continue };
                let Ok(rel) = e.path().strip_prefix(&p.pad) else { continue };
                let Ok(m) = e.path().symlink_metadata() else { continue };
                if !profiel_filter(rel, &m) {
                    if m.is_dir() {
                        it.skip_current_dir();
                    }
                    continue;
                }
                if !m.is_file() {
                    continue;
                }
                let doel = format!("profielen/{}/{}", p.map, rel.to_string_lossy().replace('\\', "/"));
                if sqlite::is_sqlite(e.path()) {
                    let tmp = sqlite::tijdelijk_pad("db");
                    if sqlite::kopie(e.path(), &tmp.0).is_err() {
                        continue;
                    }
                    pak.bestand(&doel, &tmp.0)?;
                } else if pak.bestand(&doel, e.path()).is_err() {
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
            code: "browser.firefox".into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte: totaal,
            meta: serde_json::json!({ "browser": f.id, "os": os_str(omg.apparaat.os), "profielen": profs }),
        })
    }
}

pub struct FirefoxHersteller;

/// Zet onze profielen in `profiles.ini` (bestaande blijven staan) en maak
/// `standaard` het standaardprofiel, ook voor elke installatie.
pub fn werk_ini_bij(bestaand: Option<&str>, nieuw: &[(String, String)], standaard: &str) -> String {
    let mut ini = bestaand.map(Ini::lees).unwrap_or_default();
    if ini.waarde("General", "StartWithLastProfile").is_none() {
        ini.secties.retain(|(n, _)| n != "General");
        ini.secties.insert(0, ("General".into(), vec![("StartWithLastProfile".into(), "1".into()), ("Version".into(), "2".into())]));
    }
    let doel_pad = |map: &str| format!("Profiles/{map}");
    let mut volgnummer = ini.secties.iter().filter(|(n, _)| n.starts_with("Profile")).count();
    for (naam, map) in nieuw {
        let pad = doel_pad(map);
        let bestaat = ini.secties.iter().any(|(n, kv)| n.starts_with("Profile") && kv.iter().any(|(k, v)| k == "Path" && v.replace('\\', "/") == pad));
        if !bestaat {
            ini.secties.push((format!("Profile{volgnummer}"), vec![("Name".into(), naam.clone()), ("IsRelative".into(), "1".into()), ("Path".into(), pad)]));
            volgnummer += 1;
        }
    }
    let std_pad = doel_pad(standaard);
    for (n, kv) in ini.secties.iter_mut() {
        if n.starts_with("Profile") {
            let is_std = kv.iter().any(|(k, v)| k == "Path" && v.replace('\\', "/") == std_pad);
            kv.retain(|(k, _)| k != "Default");
            if is_std {
                kv.push(("Default".into(), "1".into()));
            }
        } else if n.starts_with("Install") {
            Ini::zet(kv, "Default", &std_pad);
            Ini::zet(kv, "Locked", "1");
        }
    }
    ini.schrijf()
}

impl Hersteller for FirefoxHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["browser.firefox"]
    }

    fn sluit_eerst(&self, inhoud: &OnderdeelInhoud) -> Vec<String> {
        meta_str(&inhoud.meta, "browser")
            .and_then(Firefox::op_id)
            .map(|f| vec![if Os::huidig() == Os::Mac { f.mac_proces } else { f.win_proces }.to_string()])
            .unwrap_or_default()
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let f = meta_str(&inhoud.meta, "browser").and_then(Firefox::op_id).ok_or_else(|| anyhow!("onbekende browser"))?;
        let profs: Vec<Profiel> = serde_json::from_value(inhoud.meta.get("profielen").cloned().unwrap_or_default())?;
        let basis = f.map(h.doel.os, &h.thuis);
        let mut u = Uitkomst::gelukt(&inhoud.id);
        let mut gezet = vec![];
        for p in &profs {
            let bron = map.join("profielen").join(&p.map);
            if !bron.is_dir() {
                continue;
            }
            if bron_os(&inhoud.meta) != h.doel.os {
                // Ander OS: laat Firefox zijn caches van onderdelen opnieuw opbouwen.
                let _ = fs::remove_file(bron.join("compatibility.ini"));
                let _ = fs::remove_file(bron.join("extensions.json"));
            }
            h.plaats(&bron, &basis.join("Profiles").join(&p.map))?;
            gezet.push((p.naam.clone(), p.map.clone()));
        }
        if gezet.is_empty() {
            bail!("geen profielen in de bundel");
        }
        let standaard = profs.iter().find(|p| p.standaard).map(|p| p.map.clone()).unwrap_or_else(|| gezet[0].1.clone());
        let ini_pad = basis.join("profiles.ini");
        let bestaand = fs::read_to_string(&ini_pad).ok();
        h.schrijf(&ini_pad, werk_ini_bij(bestaand.as_deref(), &gezet, &standaard).as_bytes())?;
        let installs = basis.join("installs.ini");
        if let Ok(tekst) = fs::read_to_string(&installs) {
            let mut ini = Ini::lees(&tekst);
            for (_, kv) in ini.secties.iter_mut() {
                Ini::zet(kv, "Default", &format!("Profiles/{standaard}"));
                Ini::zet(kv, "Locked", "1");
            }
            h.schrijf(&installs, ini.schrijf().as_bytes())?;
        }
        u.regels.push(t(
            &format!("{} {} neergezet, met bladwijzers, ingelogde sites en wachtwoorden", gezet.len(), if gezet.len() == 1 { "profiel" } else { "profielen" }),
            &format!("{} {} restored, with bookmarks, signed-in sites and passwords", gezet.len(), if gezet.len() == 1 { "profile" } else { "profiles" }),
        ));
        Ok(u)
    }
}
