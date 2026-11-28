//! Windows-inventaris: register (uninstall-sleutels) en winget.
//! Alles via de Uitvoerder (PowerShell en winget), zodat de leeslogica ook op de Mac
//! te testen is met vastgelegde voorbeelden. Draait echt alleen op Windows.

use super::{app_id, gegevens, t, AppMeta, Diensten};
use crate::bundel::onderdeel_map;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort};
use crate::pak::Inpakker;
use crate::platform::Omgeving;
use anyhow::Result;
use serde::Deserialize;
use std::collections::HashMap;

/// PowerShell die de drie uninstall-sleutels als JSON (UTF-8) geeft.
pub const REGISTER_PS: &str = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; \
$p='HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKLM:\\Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*','HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*'; \
@(Get-ItemProperty $p -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName } | \
Select-Object PSChildName,DisplayName,DisplayVersion,Publisher,InstallLocation,SystemComponent,ParentKeyName,ReleaseType,URLInfoAbout,DisplayIcon) | ConvertTo-Json -Compress -Depth 2";

#[derive(Debug, Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct RegItem {
    #[serde(rename = "PSChildName")]
    pub sleutel: Option<String>,
    #[serde(rename = "DisplayName")]
    pub naam: Option<String>,
    #[serde(rename = "DisplayVersion")]
    pub versie: Option<String>,
    #[serde(rename = "Publisher")]
    pub uitgever: Option<String>,
    #[serde(rename = "InstallLocation")]
    pub installatie: Option<String>,
    #[serde(rename = "SystemComponent")]
    pub systeem: Option<serde_json::Value>,
    #[serde(rename = "ParentKeyName")]
    pub ouder: Option<String>,
    #[serde(rename = "ReleaseType")]
    pub soort: Option<String>,
    #[serde(rename = "URLInfoAbout")]
    pub website: Option<String>,
    #[serde(rename = "DisplayIcon")]
    pub icoon: Option<String>,
}

/// Lees de JSON van `REGISTER_PS` (één object of een lijst).
pub fn lees_register(json: &str) -> Vec<RegItem> {
    let json = json.trim_start_matches('\u{feff}').trim();
    if json.is_empty() {
        return vec![];
    }
    if let Ok(v) = serde_json::from_str::<Vec<RegItem>>(json) {
        return v;
    }
    serde_json::from_str::<RegItem>(json).map(|i| vec![i]).unwrap_or_default()
}

const NIET_TONEN: &[&str] = &[
    "microsoft visual c++", "microsoft .net", ".net runtime", ".net framework", ".net desktop runtime",
    "asp.net core", "windows desktop runtime", "windows sdk", "windows software development kit",
    "microsoft update health", "update for ", "security update", "hotfix", "service pack",
    "microsoft edge update", "microsoft edge webview", "webview2 runtime", "driver", "chipset",
    "realtek", "intel(r) ", "nvidia ", "amd software", "vcredist", "redistributable", "directx",
    "microsoft gameinput", "windows pc health check", "kits configuration installer",
    "msi development tools", "universal crt", "windows app certification kit", "winrt intellisense",
    "application verifier", "microsoft visual studio installer", "vs_", "icecap_", "windows subsystem for linux update",
    "microsoft windows desktop runtime", "verhuis", "maintenance service", "compatibility fix database",
    "update helper", "windows app runtime", "microsoft update health tools", "microsoft.ui.xaml",
    "microsoft.vclibs", "microsoft.windowsappruntime", "microsoft.net.native", "microsoft.directx",
];

/// Systeemonderdelen, updates, runtimes en stuurprogramma's eruit.
pub fn tonen(i: &RegItem) -> bool {
    let Some(naam) = i.naam.as_deref().map(str::trim).filter(|n| !n.is_empty()) else { return false };
    let sys = match &i.systeem {
        Some(serde_json::Value::Number(n)) => n.as_u64() == Some(1),
        Some(serde_json::Value::String(s)) => s == "1",
        _ => false,
    };
    if sys || i.ouder.as_deref().is_some_and(|s| !s.is_empty()) {
        return false;
    }
    if i.soort.as_deref().is_some_and(|s| {
        let s = s.to_lowercase();
        s.contains("update") || s.contains("hotfix") || s.contains("service pack")
    }) {
        return false;
    }
    let l = naam.to_lowercase();
    // "App Installer" is winget zelf en hoort bij Windows.
    if l == "hop" || l.starts_with("hop ") || l == "app installer" || l.contains("(kb") || l == "microsoft edge" || l.starts_with("kb") && l[2..].chars().take(6).all(|c| c.is_ascii_digit()) {
        return false;
    }
    !NIET_TONEN.iter().any(|w| l.contains(w))
}

/// Eén regel uit `winget list`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WingetRegel {
    pub naam: String,
    pub id: String,
    pub versie: String,
    /// "winget", "msstore" of leeg (niet uit een bron).
    pub bron: String,
}

/// Lees de tabel van `winget list` (kolommen op de plek van de kop, in elke taal).
pub fn lees_winget_list(tekst: &str) -> Vec<WingetRegel> {
    let regels: Vec<&str> = tekst.split(['\n', '\r']).collect();
    // De voortgangsdraaier laat regels met alleen spaties achter: die tellen niet.
    let Some(streep) = regels.iter().position(|r| r.trim().len() > 10 && r.trim().chars().all(|c| c == '-')) else { return vec![] };
    let Some(kop) = regels[..streep].iter().rev().find(|r| !r.trim().is_empty()) else { return vec![] };
    let kop: Vec<char> = kop.chars().collect();
    let mut starts = vec![];
    for (i, c) in kop.iter().enumerate() {
        if !c.is_whitespace() && (i == 0 || kop[i - 1].is_whitespace()) {
            starts.push(i);
        }
    }
    if starts.len() < 3 {
        return vec![];
    }
    let mut uit = vec![];
    for r in &regels[streep + 1..] {
        let c: Vec<char> = r.chars().collect();
        if c.iter().all(|x| x.is_whitespace()) {
            continue;
        }
        let veld = |k: usize| -> String {
            let b = starts[k].min(c.len());
            let e = starts.get(k + 1).copied().unwrap_or(c.len()).min(c.len());
            c[b..e].iter().collect::<String>().trim().to_string()
        };
        let naam = veld(0);
        let id = veld(1);
        if naam.is_empty() || id.is_empty() {
            continue;
        }
        let laatste = veld(starts.len() - 1);
        let bron = if matches!(laatste.as_str(), "winget" | "msstore") { laatste } else { String::new() };
        uit.push(WingetRegel { naam, id, versie: veld(2), bron });
    }
    uit
}

/// Pakketten uit het bestand van `winget export`: (id, bron).
pub fn lees_winget_export(json: &str) -> Vec<(String, String)> {
    let v: serde_json::Value = match serde_json::from_str(json.trim_start_matches('\u{feff}')) {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    let mut uit = vec![];
    for s in v.get("Sources").and_then(|s| s.as_array()).into_iter().flatten() {
        let naam = s.pointer("/SourceDetails/Name").and_then(|n| n.as_str()).unwrap_or("winget").to_string();
        for p in s.get("Packages").and_then(|p| p.as_array()).into_iter().flatten() {
            if let Some(id) = p.get("PackageIdentifier").and_then(|i| i.as_str()) {
                uit.push((id.to_string(), naam.clone()));
            }
        }
    }
    uit
}

/// Naam zonder versie, architectuur of haakjes: "Notepad++ (64-bit x64)" -> "Notepad++".
pub fn kale_naam(naam: &str) -> String {
    let mut s = String::new();
    let mut diepte = 0;
    for c in naam.chars() {
        match c {
            '(' | '[' => diepte += 1,
            ')' | ']' => diepte = (diepte - 1).max(0),
            _ if diepte == 0 => s.push(c),
            _ => {}
        }
    }
    let mut woorden: Vec<&str> = s.split_whitespace().map(|w| w.trim_end_matches('…')).filter(|w| !w.is_empty()).collect();
    // Vanaf het eerste woord met een versienummer ("7.1.2-25", "py314_26.9.4-1", "v2") weg.
    if let Some(i) = woorden.iter().skip(1).position(|w| is_versie(w)) {
        woorden.truncate(i + 1);
    }
    while let Some(w) = woorden.last() {
        let l = w.to_lowercase();
        let versie = l.starts_with(|c: char| c.is_ascii_digit()) || (l.starts_with('v') && l[1..].starts_with(|c: char| c.is_ascii_digit()));
        if woorden.len() > 1 && (versie || matches!(l.as_str(), "x64" | "x86" | "arm64" | "64-bit" | "32-bit" | "-" | "version" | "versie")) {
            woorden.pop();
        } else {
            break;
        }
    }
    woorden.join(" ")
}

/// Lijkt dit woord op een versie? Cijfer-punt-cijfer ergens erin, of "v" plus cijfer.
fn is_versie(w: &str) -> bool {
    let b = w.as_bytes();
    let punt = b.windows(3).any(|x| x[0].is_ascii_digit() && x[1] == b'.' && x[2].is_ascii_digit());
    let v = b.len() > 1 && (b[0] == b'v' || b[0] == b'V') && b[1].is_ascii_digit();
    punt || v
}

/// Een gevonden Windows-programma.
#[derive(Debug, Clone, Default)]
pub struct WinApp {
    pub naam: String,
    pub versie: Option<String>,
    pub uitgever: Option<String>,
    pub installatie: Option<String>,
    pub website: Option<String>,
    pub proces: Option<String>,
    pub winget: Option<String>,
    pub msstore: Option<String>,
}

fn proces_uit_icoon(icoon: &str) -> Option<String> {
    let pad = icoon.split(',').next()?.trim().trim_matches('"');
    let naam = pad.rsplit(['\\', '/']).next()?;
    let l = naam.to_lowercase();
    if l.ends_with(".exe") && !l.starts_with("unins") && !l.contains("setup") && !l.contains("install") {
        Some(naam[..naam.len() - 4].to_string())
    } else {
        None
    }
}

/// Register en winget samenvoegen tot één lijst.
pub fn voeg_samen(reg: &[RegItem], lijst: &[WingetRegel], export: &[(String, String)]) -> Vec<WinApp> {
    // Ids uit `winget list` kunnen afgekapt zijn ("Microsoft.VisualStudioCode…"): vul aan uit export.
    let volledig = |id: &str| -> Option<(String, String)> {
        if let Some(e) = export.iter().find(|(e, _)| e.eq_ignore_ascii_case(id)) {
            return Some(e.clone());
        }
        let stam = id.trim_end_matches('…');
        if stam.len() < id.len() {
            return export.iter().find(|(e, _)| e.starts_with(stam)).cloned();
        }
        None
    };
    let mut per_naam: HashMap<String, &WingetRegel> = HashMap::new();
    for r in lijst {
        per_naam.entry(r.naam.trim_end_matches('…').to_lowercase()).or_insert(r);
    }
    let zoek = |naam: &str| -> Option<&WingetRegel> {
        let l = naam.to_lowercase();
        per_naam.get(&l).copied().or_else(|| {
            lijst.iter().find(|r| {
                let rn = r.naam.trim_end_matches('…').to_lowercase();
                r.naam.ends_with('…') && l.starts_with(&rn)
            })
        })
    };
    let mut uit: Vec<WinApp> = vec![];
    let mut gebruikt = std::collections::HashSet::new();
    for i in reg.iter().filter(|i| tonen(i)) {
        let naam = i.naam.clone().unwrap_or_default().trim().to_string();
        let mut a = WinApp {
            naam: naam.clone(),
            versie: i.versie.clone(),
            uitgever: i.uitgever.clone(),
            installatie: i.installatie.clone().filter(|s| !s.is_empty()),
            website: i.website.clone().filter(|s| s.starts_with("http")),
            proces: i.icoon.as_deref().and_then(proces_uit_icoon),
            ..Default::default()
        };
        if let Some(r) = zoek(&naam) {
            gebruikt.insert(r.id.clone());
            if !r.bron.is_empty() {
                let (id, bron) = volledig(&r.id).unwrap_or((r.id.clone(), r.bron.clone()));
                if bron == "msstore" {
                    a.msstore = Some(id);
                } else {
                    a.winget = Some(id);
                }
            }
        }
        if uit.iter().any(|b| b.naam.eq_ignore_ascii_case(&a.naam)) {
            continue;
        }
        uit.push(a);
    }
    // Store-apps (MSIX) staan niet in het register, wel in winget.
    for r in lijst {
        if gebruikt.contains(&r.id) || r.bron.is_empty() || r.id.starts_with("MSIX\\") || r.id.starts_with("ARP\\") {
            continue;
        }
        let item = RegItem { naam: Some(r.naam.clone()), ..Default::default() };
        if !tonen(&item) || uit.iter().any(|b| b.naam.eq_ignore_ascii_case(&r.naam)) {
            continue;
        }
        let (id, bron) = volledig(&r.id).unwrap_or((r.id.clone(), r.bron.clone()));
        let mut a = WinApp { naam: r.naam.trim_end_matches('…').to_string(), versie: Some(r.versie.clone()), ..Default::default() };
        if bron == "msstore" {
            a.msstore = Some(id);
        } else {
            a.winget = Some(id);
        }
        uit.push(a);
    }
    uit
}

/// winget geeft deze code bij een onbekende optie (oude winget op Windows 10).
pub const WINGET_ONBEKENDE_OPTIE: i32 = -1978335230;

/// winget draaien; kent deze (oudere) winget `--disable-interactivity` niet, dan
/// nog een keer zonder.
pub fn winget(u: &dyn crate::uitvoer::Uitvoerder, args: &[&str]) -> Result<crate::uitvoer::Uitvoer> {
    let o = u.draai("winget", args, None)?;
    if o.code == WINGET_ONBEKENDE_OPTIE && args.contains(&"--disable-interactivity") {
        let zonder: Vec<&str> = args.iter().copied().filter(|a| *a != "--disable-interactivity").collect();
        return u.draai("winget", &zonder, None);
    }
    Ok(o)
}

/// Is winget er? (`winget --version`)
pub fn heeft_winget(u: &dyn crate::uitvoer::Uitvoerder) -> bool {
    u.draai("winget", &["--version"], None).is_ok_and(|o| o.ok() && !o.stdout.is_empty())
}

pub fn lees_alle(omg: &Omgeving) -> Vec<WinApp> {
    let u = omg.uitvoerder.as_ref();
    // Register, `winget list` en `winget export` tegelijk: winget is traag.
    let met_winget = heeft_winget(u);
    let (reg, lijst, export) = std::thread::scope(|s| {
        let reg = s.spawn(|| {
            u.draai("powershell", &["-NoProfile", "-NonInteractive", "-Command", REGISTER_PS], None)
                .map(|o| lees_register(&o.tekst()))
                .unwrap_or_default()
        });
        let lijst = s.spawn(|| {
            if !met_winget {
                return vec![];
            }
            winget(u, &["list", "--accept-source-agreements", "--disable-interactivity"])
                .map(|o| lees_winget_list(&o.tekst()))
                .unwrap_or_default()
        });
        let export = s.spawn(|| {
            if !met_winget {
                return vec![];
            }
            let Ok(dir) = tempfile::tempdir() else { return vec![] };
            let f = dir.path().join("winget.json");
            let fs_ = f.to_string_lossy().into_owned();
            let _ = winget(u, &["export", "-o", &fs_, "--accept-source-agreements", "--disable-interactivity"]);
            std::fs::read_to_string(&f).map(|s| lees_winget_export(&s)).unwrap_or_default()
        });
        (reg.join().unwrap_or_default(), lijst.join().unwrap_or_default(), export.join().unwrap_or_default())
    });
    voeg_samen(&reg, &lijst, &export)
}

pub fn scan(omg: &Omgeving, d: &Diensten) -> Result<Vec<Onderdeel>> {
    let apps = lees_alle(omg);
    let mut uit = vec![];
    let mut kernen = vec![];
    for a in &apps {
        let o = app_onderdeel(a, d);
        let kaal = kale_naam(&a.naam);
        let mut namen = vec![kaal.clone(), kaal.replace(' ', "")];
        if let Some(p) = &a.proces {
            namen.push(p.clone());
        }
        kernen.push((
            gegevens::AppKern {
                id: o.id.clone(),
                naam: kaal,
                bundel_id: String::new(),
                map_namen: namen,
                groepen: vec![],
                proces: a.proces.clone().unwrap_or_default(),
            },
            a.installatie.clone(),
        ));
        uit.push(o);
    }
    uit.extend(gegevens::scan_win(omg, &kernen));
    Ok(uit)
}

pub fn app_onderdeel(a: &WinApp, d: &Diensten) -> Onderdeel {
    let kaal = kale_naam(&a.naam);
    let mut meta = AppMeta {
        os: Some(Os::Windows),
        naam: kaal.clone(),
        winget: a.winget.clone(),
        msstore: a.msstore.clone(),
        homepage: a.website.clone(),
        versie: a.versie.clone(),
        uitgever: a.uitgever.clone(),
        ..Default::default()
    };
    if let Some(c) = d.catalogus.zoek_windows(a.winget.as_deref(), &a.naam).or_else(|| d.catalogus.zoek_windows(None, &kaal)) {
        meta.met_catalogus(&c);
    }
    let terugval = a.winget.clone().or(a.msstore.clone()).unwrap_or_else(|| kaal.clone());
    let id = app_id(meta.sleutel.as_deref(), &terugval);
    let naar_windows = if meta.winget.is_some() || meta.msstore.is_some() {
        Dekking::Volledig
    } else {
        Dekking::Deels(t(
            "Je installeert hem zelf; Hop geeft je de link.",
            "You install it yourself; Hop gives you the link.",
        ))
    };
    let naar_mac = if meta.cask.is_some() || meta.mas.is_some() {
        Dekking::Volledig
    } else {
        Dekking::Niet(t(
            "Geen Mac-versie bekend. Zoek hem op de website van de maker.",
            "No Mac version known. Look for it on the maker's website.",
        ))
    };
    Onderdeel {
        id,
        soort: Soort::Apps,
        naam: t(&kaal, &kaal),
        uitleg: Some(if meta.winget.is_some() || meta.msstore.is_some() {
            t("Wordt vers en officieel geïnstalleerd", "Installed fresh from the official source")
        } else {
            t("Installeer je zelf", "You install it yourself")
        }),
        grootte: 0,
        aantal: None,
        standaard_aan: true,
        hoort_bij: None,
        naar_mac,
        naar_windows,
        icoon: None,
        vraagt: vec![],
        sluit_eerst: vec![],
        meta: meta.json(),
    }
}

pub fn inpakken_app(o: &Onderdeel, _pak: &mut dyn Inpakker, _omg: &Omgeving) -> Result<OnderdeelInhoud> {
    Ok(OnderdeelInhoud {
        id: o.id.clone(),
        soort: Soort::Apps,
        naam: o.naam.clone(),
        code: "app".into(),
        map: onderdeel_map(&o.id),
        hoort_bij: None,
        grootte: 0,
        meta: o.meta.clone(),
    })
}
