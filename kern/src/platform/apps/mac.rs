//! Mac-inventaris: welke programma's staan er, en een app inpakken.
//! Leest alleen bestanden en draait `mdls`, `sips` en `codesign` via de Uitvoerder.
//! Compileert op elk OS (geen Mac-API's), zodat tests overal draaien.

use super::{app_id, gegevens, png_data_url, t, AppMeta, Diensten};
use crate::bundel::onderdeel_map;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort};
use crate::pak::Inpakker;
use crate::platform::Omgeving;
use crate::uitvoer::Uitvoerder;
use anyhow::Result;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Wat we van één app-bundel weten.
#[derive(Debug, Clone, Default)]
pub struct MacApp {
    pub pad: PathBuf,
    /// "Rectangle.app"
    pub bestand: String,
    pub naam: String,
    pub bundel_id: String,
    pub versie: Option<String>,
    pub uitvoerbaar: Option<String>,
    pub app_store: bool,
    pub mas_id: Option<u64>,
    pub archs: Vec<String>,
    pub grootte: u64,
    pub icoon: Option<String>,
    /// App-groepen uit de rechten (Group Containers).
    pub groepen: Vec<String>,
}

/// Bundel-ids die bij macOS horen of van een ander domein zijn.
fn overslaan(bundel_id: &str, app_store: bool) -> bool {
    let b = bundel_id.to_ascii_lowercase();
    // Apple-apps die bij macOS horen; Apple-apps uit de App Store (Pages, Xcode) wel.
    if b.starts_with("com.apple.") && !app_store {
        return true;
    }
    // Snelkoppelingen van Chrome-webapps (horen bij de browser) en Hop zelf.
    b.starts_with("com.google.chrome.app.")
        || b.starts_with("com.microsoft.edgemac.app.")
        || b.starts_with("com.brave.browser.app.")
        || b.starts_with("nl.aaltun.verhuis")
        || b == "nl.aaltun.hop"
        || b.starts_with("nl.aaltun.hop.")
}

/// Alle `.app`-bundels in `wortel` en één niveau dieper.
pub fn vind_bundels(wortel: &Path) -> Vec<PathBuf> {
    let mut uit = vec![];
    let Ok(rd) = fs::read_dir(wortel) else { return uit };
    let mut items: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    items.sort();
    for p in items {
        if is_app(&p) {
            uit.push(p);
        } else if p.is_dir() {
            if let Ok(sub) = fs::read_dir(&p) {
                let mut s: Vec<PathBuf> = sub.flatten().map(|e| e.path()).filter(|q| is_app(q)).collect();
                s.sort();
                uit.extend(s);
            }
        }
    }
    uit
}

fn is_app(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) && p.join("Contents/Info.plist").is_file()
}

fn plist_tekst(d: &plist::Dictionary, k: &str) -> Option<String> {
    d.get(k).and_then(|v| v.as_string()).map(zonder_richtingstekens).filter(|s| !s.is_empty())
}

/// Onzichtbare richtingstekens weg ("\u{200e}WhatsApp" -> "WhatsApp").
fn zonder_richtingstekens(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}'))
        .collect::<String>()
        .trim()
        .to_string()
}

/// Lees een app-bundel. None als het geen bruikbare app is of hij overgeslagen wordt.
pub fn lees_app(pad: &Path, uit: &dyn Uitvoerder, werk: &Path) -> Option<MacApp> {
    let info = plist::Value::from_file(pad.join("Contents/Info.plist")).ok()?;
    let d = info.as_dictionary()?;
    let bundel_id = plist_tekst(d, "CFBundleIdentifier")?;
    let app_store = pad.join("Contents/_MASReceipt").exists();
    if overslaan(&bundel_id, app_store) {
        return None;
    }
    let bestand = pad.file_name()?.to_string_lossy().into_owned();
    let stam = bestand.trim_end_matches(".app").to_string();
    // Een los verwijderprogramma ("... Uninstaller.app") is geen programma om te verhuizen.
    let klein = stam.to_lowercase();
    if klein.contains("uninstall") || klein.starts_with("verwijder") {
        return None;
    }
    let naam = plist_tekst(d, "CFBundleDisplayName").or_else(|| plist_tekst(d, "CFBundleName")).unwrap_or(stam);
    let versie = plist_tekst(d, "CFBundleShortVersionString").or_else(|| plist_tekst(d, "CFBundleVersion"));
    let uitvoerbaar = plist_tekst(d, "CFBundleExecutable");
    let archs = uitvoerbaar.as_ref().map(|u| archs_van(&pad.join("Contents/MacOS").join(u))).unwrap_or_default();
    let mut app = MacApp {
        pad: pad.to_path_buf(),
        bestand,
        naam,
        bundel_id,
        versie,
        uitvoerbaar,
        app_store,
        archs,
        ..Default::default()
    };
    let pad_s = pad.to_string_lossy().into_owned();
    // Spotlight: App Store-id en grootte in één keer.
    if let Ok(o) = uit.draai("mdls", &["-name", "kMDItemAppStoreAdamID", "-name", "kMDItemLogicalSize", &pad_s], None) {
        let (id, g) = lees_mdls(&o.tekst());
        app.mas_id = id;
        app.grootte = g.unwrap_or(0);
    }
    // Pictogram: icns naar png van 64 pixels.
    if let Some(icns) = icoon_bestand(pad, d) {
        let png = werk.join(format!("{}.png", super::veilig(&app.bundel_id)));
        let icns_s = icns.to_string_lossy().into_owned();
        let png_s = png.to_string_lossy().into_owned();
        if uit.draai("sips", &["-s", "format", "png", "-Z", "64", &icns_s, "--out", &png_s], None).is_ok_and(|o| o.ok()) {
            if let Ok(b) = fs::read(&png) {
                if b.starts_with(b"\x89PNG") {
                    app.icoon = Some(png_data_url(&b));
                }
            }
        }
    }
    // App-groepen, voor Group Containers.
    // `--xml` bestaat pas sinds macOS 12; op macOS 11 geeft `:-` dezelfde XML.
    match uit.draai("codesign", &["-d", "--entitlements", "-", "--xml", &pad_s], None) {
        Ok(o) if o.ok() => app.groepen = groepen_uit_rechten(&o.stdout),
        _ => {
            if let Ok(o) = uit.draai("codesign", &["-d", "--entitlements", ":-", &pad_s], None) {
                app.groepen = groepen_uit_rechten(&o.stdout);
            }
        }
    }
    Some(app)
}

fn icoon_bestand(pad: &Path, d: &plist::Dictionary) -> Option<PathBuf> {
    let res = pad.join("Contents/Resources");
    if let Some(naam) = plist_tekst(d, "CFBundleIconFile") {
        let p = res.join(&naam);
        if p.is_file() {
            return Some(p);
        }
        let p = res.join(format!("{naam}.icns"));
        if p.is_file() {
            return Some(p);
        }
    }
    let p = res.join("AppIcon.icns");
    p.is_file().then_some(p)
}

/// Uit `mdls`-uitvoer: (App Store-id, grootte).
pub fn lees_mdls(s: &str) -> (Option<u64>, Option<u64>) {
    let mut id = None;
    let mut g = None;
    for r in s.lines() {
        if let Some((k, v)) = r.split_once('=') {
            let v = v.trim().trim_matches('"');
            match k.trim() {
                "kMDItemAppStoreAdamID" => id = v.parse().ok().filter(|n| *n > 0),
                "kMDItemLogicalSize" => g = v.parse().ok(),
                _ => {}
            }
        }
    }
    (id, g)
}

/// `com.apple.security.application-groups` uit de XML van `codesign -d --entitlements - --xml`.
pub fn groepen_uit_rechten(xml: &[u8]) -> Vec<String> {
    let begin = xml.windows(6).position(|w| w == b"<?xml ").or_else(|| xml.windows(7).position(|w| w == b"<plist "));
    let Some(b) = begin else { return vec![] };
    let Ok(v) = plist::Value::from_reader_xml(&xml[b..]) else { return vec![] };
    v.as_dictionary()
        .and_then(|d| d.get("com.apple.security.application-groups"))
        .and_then(|a| a.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_string().map(String::from)).collect())
        .unwrap_or_default()
}

/// Architecturen uit de Mach-O-kop ("arm64", "x86_64").
pub fn archs_van(bestand: &Path) -> Vec<String> {
    let mut kop = vec![0u8; 4096];
    let n = match fs::File::open(bestand).and_then(|mut f| f.read(&mut kop)) {
        Ok(n) => n,
        Err(_) => return vec![],
    };
    kop.truncate(n);
    archs_uit_kop(&kop)
}

pub fn archs_uit_kop(kop: &[u8]) -> Vec<String> {
    let be = |o: usize| kop.get(o..o + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]));
    let le = |o: usize| kop.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let naam = |cpu: u32| match cpu {
        0x0100_0007 => Some("x86_64"),
        0x0100_000C => Some("arm64"),
        _ => None,
    };
    let mut uit: Vec<String> = vec![];
    match be(0) {
        Some(m @ (0xCAFE_BABE | 0xCAFE_BABF)) => {
            let aantal = be(4).unwrap_or(0).min(16) as usize;
            let stap = if m == 0xCAFE_BABF { 32 } else { 20 };
            for i in 0..aantal {
                if let Some(a) = be(8 + i * stap).and_then(naam) {
                    uit.push(a.into());
                }
            }
        }
        Some(0xFEED_FACF | 0xFEED_FACE) => uit.extend(be(4).and_then(naam).map(String::from)),
        _ => {
            if let Some(0xFEED_FACF | 0xFEED_FACE) = le(0) {
                uit.extend(le(4).and_then(naam).map(String::from));
            }
        }
    }
    uit.dedup();
    uit
}

/// Alle apps lezen, parallel (mdls, sips en codesign per app).
pub fn lees_alle(omg: &Omgeving) -> Vec<MacApp> {
    let mut paden = vind_bundels(&omg.programmas);
    paden.extend(vind_bundels(&omg.thuis.join("Applications")));
    let werk = tempfile::Builder::new().prefix("hop-iconen").tempdir().ok();
    let werk_pad = werk.as_ref().map(|w| w.path().to_path_buf()).unwrap_or_else(std::env::temp_dir);
    let volgende = AtomicUsize::new(0);
    let gevonden: Mutex<Vec<(usize, MacApp)>> = Mutex::new(vec![]);
    let draden = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 8);
    std::thread::scope(|s| {
        for _ in 0..draden {
            s.spawn(|| loop {
                let i = volgende.fetch_add(1, Ordering::Relaxed);
                let Some(p) = paden.get(i) else { break };
                if let Some(a) = lees_app(p, omg.uitvoerder.as_ref(), &werk_pad) {
                    gevonden.lock().unwrap().push((i, a));
                }
            });
        }
    });
    let mut v = gevonden.into_inner().unwrap_or_default();
    v.sort_by_key(|(i, _)| *i);
    let mut gezien = std::collections::HashSet::new();
    v.into_iter().map(|(_, a)| a).filter(|a| gezien.insert(a.bundel_id.clone())).collect()
}

pub fn scan(omg: &Omgeving, d: &Diensten) -> Result<Vec<Onderdeel>> {
    let apps = lees_alle(omg);
    let mut uit = vec![];
    let mut kernen = vec![];
    for a in &apps {
        let o = app_onderdeel(a, d);
        kernen.push(gegevens::AppKern {
            id: o.id.clone(),
            naam: a.naam.clone(),
            bundel_id: a.bundel_id.clone(),
            map_namen: vec![a.bundel_id.clone(), a.naam.clone(), a.bestand.trim_end_matches(".app").to_string()],
            groepen: a.groepen.clone(),
            proces: a.uitvoerbaar.clone().unwrap_or_else(|| a.naam.clone()),
        });
        uit.push(o);
    }
    uit.extend(gegevens::scan_mac(omg, &kernen));
    Ok(uit)
}

pub fn app_onderdeel(a: &MacApp, d: &Diensten) -> Onderdeel {
    let mut meta = AppMeta {
        os: Some(Os::Mac),
        naam: a.naam.clone(),
        bundel_id: Some(a.bundel_id.clone()),
        app_bestand: Some(a.bestand.clone()),
        pad: Some(a.pad.to_string_lossy().into_owned()),
        versie: a.versie.clone(),
        app_store: a.app_store,
        mas: a.mas_id,
        archs: a.archs.clone(),
        ..Default::default()
    };
    if let Some(c) = d.catalogus.zoek_mac(Some(&a.bundel_id), &a.bestand) {
        meta.met_catalogus(&c);
    }
    if meta.mac_apps.is_empty() {
        meta.mac_apps = vec![a.bestand.clone()];
    }
    meta.bundel_mee = !a.app_store && meta.cask.is_none();
    let mut grootte = a.grootte;
    if meta.bundel_mee && grootte == 0 {
        // Spotlight wist het niet: zelf tellen.
        grootte = walkdir::WalkDir::new(&a.pad)
            .follow_links(false)
            .into_iter()
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum();
    }
    let id = app_id(meta.sleutel.as_deref(), &a.bundel_id);
    let (naar_mac, uitleg) = if a.app_store {
        if meta.mas.is_some() {
            (Dekking::Volledig, t("Uit de App Store", "From the App Store"))
        } else {
            (
                Dekking::Deels(t("Je installeert hem zelf uit de App Store.", "You install it yourself from the App Store.")),
                t("Uit de App Store", "From the App Store"),
            )
        }
    } else if meta.cask.is_some() {
        (Dekking::Volledig, t("Wordt vers en officieel geïnstalleerd", "Installed fresh from the official source"))
    } else {
        (Dekking::Volledig, t("De app zelf gaat mee", "The app itself is copied"))
    };
    let naar_windows = if meta.winget.is_some() || meta.msstore.is_some() {
        Dekking::Volledig
    } else {
        Dekking::Niet(t(
            "Geen Windows-versie bekend. Zoek hem op de website van de maker.",
            "No Windows version known. Look for it on the maker's website.",
        ))
    };
    Onderdeel {
        id,
        soort: Soort::Apps,
        naam: t(&a.naam, &a.naam),
        uitleg: Some(uitleg),
        grootte: if meta.bundel_mee { grootte } else { 0 },
        aantal: None,
        standaard_aan: true,
        hoort_bij: None,
        naar_mac,
        naar_windows,
        icoon: a.icoon.clone(),
        vraagt: vec![],
        sluit_eerst: vec![],
        meta: meta.json(),
    }
}

/// App Store-id opzoeken via de iTunes-opzoekdienst op bundel-id.
pub fn mas_id_opzoeken(d: &Diensten, bundel_id: &str) -> Option<u64> {
    let url = format!("https://itunes.apple.com/lookup?bundleId={bundel_id}&entity=macSoftware");
    let s = d.net.tekst(&url).ok()?;
    let v: serde_json::Value = serde_json::from_str(&s).ok()?;
    v.get("results")?.as_array()?.first()?.get("trackId")?.as_u64()
}

pub fn inpakken_app(o: &Onderdeel, pak: &mut dyn Inpakker, _omg: &Omgeving, d: &Diensten) -> Result<OnderdeelInhoud> {
    let mut meta = AppMeta::van(&o.meta);
    let mut grootte = 0;
    if meta.app_store && meta.mas.is_none() {
        if let Some(b) = meta.bundel_id.clone() {
            meta.mas = mas_id_opzoeken(d, &b);
        }
    }
    if meta.bundel_mee {
        if let (Some(pad), Some(bestand)) = (&meta.pad, &meta.app_bestand) {
            // Alles van de bundel, ook mappen die "Cache" heten: anders klopt de handtekening niet.
            grootte = pak.map(&format!("bundel/{bestand}"), Path::new(pad), &|_, _| true)?;
        }
    }
    meta.pad = None;
    Ok(OnderdeelInhoud {
        id: o.id.clone(),
        soort: Soort::Apps,
        naam: o.naam.clone(),
        code: "app".into(),
        map: onderdeel_map(&o.id),
        hoort_bij: None,
        grootte,
        meta: meta.json(),
    })
}
