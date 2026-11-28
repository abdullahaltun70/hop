//! Instellingen die ook naar het andere OS kunnen (codes `appdata.<soort>`).
//!
//! VS Code en afgeleiden (Cursor, VSCodium, Windsurf): settings.json, keybindings.json,
//! tasks.json, snippets, profielen en de lijst extensies (na het installeren met de
//! opdrachtregel van de editor geïnstalleerd). JetBrains: de instellingenmap per product.
//! Zed, Sublime Text, Obsidian (lijst kluizen, paden omgezet naar de thuismap van het doel).
//! Sneltoetsen gaan kruislings om: cmd op de Mac wordt ctrl op Windows en andersom.

use super::t;
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Uitkomst};
use crate::pak::{standaard_filter, Inpakker};
use crate::platform::{Hersteller, Omgeving};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Eén editor uit de VS Code-familie. Paden relatief aan de thuismap (of de programmamap
/// voor `mac_cli`), met gewone schuine strepen.
pub struct Editor {
    pub soort: &'static str,
    pub naam: &'static str,
    pub mac_user: &'static str,
    pub win_user: &'static str,
    /// Map met extensies in de thuismap (op beide OS'en gelijk).
    pub extensies: &'static str,
    /// Opdrachtregel in de programmamap (Mac).
    pub mac_cli: &'static str,
    /// Opdrachtregel in de thuismap (Windows, installatie per gebruiker).
    pub win_cli: &'static str,
    /// Opdrachtregel in Program Files (Windows, installatie voor iedereen).
    pub win_cli_alle: &'static str,
    pub mac_apps: &'static [&'static str],
    pub win_namen: &'static [&'static str],
}

pub const EDITORS: &[Editor] = &[
    Editor {
        soort: "vscode",
        naam: "Visual Studio Code",
        mac_user: "Library/Application Support/Code/User",
        win_user: "AppData/Roaming/Code/User",
        extensies: ".vscode/extensions",
        mac_cli: "Visual Studio Code.app/Contents/Resources/app/bin/code",
        win_cli: "AppData/Local/Programs/Microsoft VS Code/bin/code.cmd",
        win_cli_alle: "C:/Program Files/Microsoft VS Code/bin/code.cmd",
        mac_apps: &["Visual Studio Code.app"],
        win_namen: &["Microsoft Visual Studio Code", "Visual Studio Code"],
    },
    Editor {
        soort: "cursor",
        naam: "Cursor",
        mac_user: "Library/Application Support/Cursor/User",
        win_user: "AppData/Roaming/Cursor/User",
        extensies: ".cursor/extensions",
        mac_cli: "Cursor.app/Contents/Resources/app/bin/cursor",
        win_cli: "AppData/Local/Programs/cursor/resources/app/bin/cursor.cmd",
        win_cli_alle: "C:/Program Files/cursor/resources/app/bin/cursor.cmd",
        mac_apps: &["Cursor.app"],
        win_namen: &["Cursor"],
    },
    Editor {
        soort: "vscodium",
        naam: "VSCodium",
        mac_user: "Library/Application Support/VSCodium/User",
        win_user: "AppData/Roaming/VSCodium/User",
        extensies: ".vscode-oss/extensions",
        mac_cli: "VSCodium.app/Contents/Resources/app/bin/codium",
        win_cli: "AppData/Local/Programs/VSCodium/bin/codium.cmd",
        win_cli_alle: "C:/Program Files/VSCodium/bin/codium.cmd",
        mac_apps: &["VSCodium.app"],
        win_namen: &["VSCodium"],
    },
    Editor {
        soort: "windsurf",
        naam: "Windsurf",
        mac_user: "Library/Application Support/Windsurf/User",
        win_user: "AppData/Roaming/Windsurf/User",
        extensies: ".windsurf/extensions",
        mac_cli: "Windsurf.app/Contents/Resources/app/bin/windsurf",
        win_cli: "AppData/Local/Programs/Windsurf/bin/windsurf.cmd",
        win_cli_alle: "C:/Program Files/Windsurf/bin/windsurf.cmd",
        mac_apps: &["Windsurf.app"],
        win_namen: &["Windsurf"],
    },
];

/// Overige: (soort, naam, Mac-pad, Windows-pad, Mac-apps, Windows-namen).
type Overig = (&'static str, &'static str, &'static [&'static str], &'static [&'static str], &'static [&'static str], &'static [&'static str]);

pub const OVERIG: &[Overig] = &[
    ("zed", "Zed", &[".config/zed"], &["AppData/Roaming/Zed"], &["Zed.app", "Zed Preview.app"], &["Zed"]),
    (
        "sublime",
        "Sublime Text",
        &["Library/Application Support/Sublime Text", "Library/Application Support/Sublime Text 3"],
        &["AppData/Roaming/Sublime Text", "AppData/Roaming/Sublime Text 3"],
        &["Sublime Text.app"],
        &["Sublime Text"],
    ),
    (
        "obsidian",
        "Obsidian",
        &["Library/Application Support/obsidian"],
        &["AppData/Roaming/obsidian"],
        &["Obsidian.app"],
        &["Obsidian"],
    ),
];

/// JetBrains: (voorvoegsel van de map, Mac-apps, deel van de Windows-naam).
const JETBRAINS: &[(&str, &[&str], &str)] = &[
    ("IntelliJIdea", &["IntelliJ IDEA.app", "IntelliJ IDEA Ultimate.app"], "IntelliJ IDEA"),
    ("IdeaIC", &["IntelliJ IDEA CE.app", "IntelliJ IDEA Community Edition.app"], "IntelliJ IDEA Community"),
    ("PyCharmCE", &["PyCharm CE.app", "PyCharm Community Edition.app"], "PyCharm Community"),
    ("PyCharm", &["PyCharm.app", "PyCharm Professional Edition.app"], "PyCharm"),
    ("WebStorm", &["WebStorm.app"], "WebStorm"),
    ("GoLand", &["GoLand.app"], "GoLand"),
    ("PhpStorm", &["PhpStorm.app"], "PhpStorm"),
    ("CLion", &["CLion.app"], "CLion"),
    ("Rider", &["Rider.app"], "Rider"),
    ("RubyMine", &["RubyMine.app"], "RubyMine"),
    ("DataGrip", &["DataGrip.app"], "DataGrip"),
    ("RustRover", &["RustRover.app"], "RustRover"),
    ("DataSpell", &["DataSpell.app"], "DataSpell"),
    ("Aqua", &["Aqua.app"], "Aqua"),
];

fn jetbrains_basis(os: Os) -> &'static str {
    match os {
        Os::Mac => "Library/Application Support/JetBrains",
        Os::Windows => "AppData/Roaming/JetBrains",
    }
}

/// `meta` van een kruisonderdeel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KruisMeta {
    pub kruis: String,
    pub os: Option<Os>,
    /// Map op de bron, relatief aan de thuismap.
    pub map: String,
    /// JetBrains: naam van de productmap ("IntelliJIdea2025.2").
    #[serde(default)]
    pub product: Option<String>,
    /// Obsidian: de thuismap van de bron, om kluispaden om te zetten.
    #[serde(default)]
    pub bron_thuis: Option<String>,
    /// Obsidian: kluizen die zelf meegaan (relatief aan de thuismap).
    #[serde(default)]
    pub kluizen: Vec<String>,
    /// Procesnaam van het programma, om het eerst te sluiten.
    #[serde(default)]
    pub proces: Option<String>,
}

fn zoek_app(apps: &[Onderdeel], mac_apps: &[&str], win_namen: &[&str]) -> Option<String> {
    apps.iter()
        .find(|o| {
            let m = super::AppMeta::van(&o.meta);
            let bestand = m.app_bestand.unwrap_or_default();
            mac_apps.iter().any(|a| a.eq_ignore_ascii_case(&bestand))
                || (m.os == Some(Os::Windows) && win_namen.iter().any(|n| m.naam.eq_ignore_ascii_case(n)))
        })
        .map(|o| o.id.clone())
}

fn map_grootte(p: &Path) -> u64 {
    walkdir::WalkDir::new(p)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| e.metadata().is_ok_and(|m| standaard_filter(e.path().strip_prefix(p).unwrap_or(e.path()), &m)))
        .flatten()
        .filter_map(|e| e.metadata().ok())
        .filter(|m| m.is_file())
        .map(|m| m.len())
        .sum()
}

fn grootte(p: &Path) -> u64 {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => map_grootte(p),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

fn onderdeel(id: String, naam: &str, meta: KruisMeta, grootte: u64, hoort_bij: Option<String>, ander_os: Dekking, bron: Os) -> Onderdeel {
    let (naar_mac, naar_windows) = match bron {
        Os::Mac => (Dekking::Volledig, ander_os),
        Os::Windows => (ander_os, Dekking::Volledig),
    };
    Onderdeel {
        id,
        soort: Soort::AppGegevens,
        naam: t(&format!("Instellingen van {naam}"), &format!("{naam} settings")),
        uitleg: Some(t("Werkt ook op het andere soort computer", "Also works on the other kind of computer")),
        grootte,
        aantal: None,
        standaard_aan: true,
        hoort_bij,
        naar_mac,
        naar_windows,
        icoon: None,
        vraagt: vec![],
        sluit_eerst: meta.proces.clone().into_iter().collect(),
        meta: serde_json::to_value(meta).unwrap_or_default(),
    }
}

fn os_pad(os: Os, mac: &'static str, win: &'static str) -> &'static str {
    match os {
        Os::Mac => mac,
        Os::Windows => win,
    }
}

pub fn scan(omg: &Omgeving, apps: &[Onderdeel]) -> Vec<Onderdeel> {
    let os = omg.apparaat.os;
    let thuis = &omg.thuis;
    let mut uit = vec![];
    for e in EDITORS {
        let rel = os_pad(os, e.mac_user, e.win_user);
        let user = thuis.join(rel);
        if !user.is_dir() {
            continue;
        }
        let g: u64 = ["settings.json", "keybindings.json", "tasks.json", "snippets", "profiles"].iter().map(|f| grootte(&user.join(f))).sum();
        let n = extensies_lezen(&thuis.join(e.extensies)).len();
        let proces = if e.soort == "vscode" { "Code" } else { e.naam };
        let meta = KruisMeta { kruis: e.soort.into(), os: Some(os), map: rel.into(), proces: Some(proces.into()), ..Default::default() };
        let mut o = onderdeel(
            format!("appdata:{}", e.soort),
            e.naam,
            meta,
            g,
            zoek_app(apps, e.mac_apps, e.win_namen),
            Dekking::Deels(t(
                "Sneltoetsen worden omgezet; extensies worden opnieuw geïnstalleerd.",
                "Shortcuts are converted; extensions are installed again.",
            )),
            os,
        );
        if n > 0 {
            o.uitleg = Some(t(&format!("Instellingen en {n} extensies"), &format!("Settings and {n} extensions")));
        }
        uit.push(o);
    }
    for (soort, naam, mac, win, mac_apps, win_namen) in OVERIG {
        let kandidaten = if os == Os::Mac { *mac } else { *win };
        let Some(rel) = kandidaten.iter().find(|r| thuis.join(r).is_dir()) else { continue };
        let p = thuis.join(rel);
        let proces = match (*soort, os) {
            ("sublime", Os::Windows) => "sublime_text",
            _ => naam,
        };
        let mut meta = KruisMeta { kruis: soort.to_string(), os: Some(os), map: rel.to_string(), proces: Some(proces.into()), ..Default::default() };
        let (g, ander) = match *soort {
            "zed" => (
                ["settings.json", "keymap.json", "tasks.json", "themes", "snippets"].iter().map(|f| grootte(&p.join(f))).sum(),
                Dekking::Deels(t("Sneltoetsen worden omgezet.", "Shortcuts are converted.")),
            ),
            "sublime" => (grootte(&p.join("Packages")) + grootte(&p.join("Installed Packages")), Dekking::Volledig),
            _ => {
                let json = p.join("obsidian.json");
                if !json.is_file() {
                    continue;
                }
                meta.bron_thuis = Some(thuis.to_string_lossy().into_owned());
                meta.kluizen = losse_kluizen(&json, thuis);
                let g = grootte(&json) + meta.kluizen.iter().map(|k| grootte(&thuis.join(k))).sum::<u64>();
                (g, Dekking::Deels(t("Kluizen buiten je thuismap komen niet mee.", "Vaults outside your home folder do not come along.")))
            }
        };
        uit.push(onderdeel(format!("appdata:{soort}"), naam, meta, g, zoek_app(apps, mac_apps, win_namen), ander, os));
    }
    // JetBrains: per product de nieuwste versie.
    let basis = thuis.join(jetbrains_basis(os));
    if let Ok(rd) = fs::read_dir(&basis) {
        let mut namen: Vec<String> = rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        namen.sort();
        let mut per_product: Vec<(String, String)> = vec![];
        for n in namen {
            let Some((product, versie)) = jetbrains_naam(&n) else { continue };
            match per_product.iter_mut().find(|(p, _)| *p == product) {
                Some(bestaand) => {
                    if jetbrains_naam(&bestaand.1).map(|(_, v)| v) < Some(versie) {
                        bestaand.1 = n;
                    }
                }
                None => per_product.push((product, n)),
            }
        }
        for (product, map) in per_product {
            let (mac_apps, win): (&[&str], &str) =
                JETBRAINS.iter().find(|(p, _, _)| *p == product).map(|(_, m, w)| (*m, *w)).unwrap_or((&[], ""));
            let hoort = zoek_app(apps, mac_apps, &[win]).or_else(|| {
                apps.iter().find(|o| !win.is_empty() && super::AppMeta::van(&o.meta).naam.starts_with(win)).map(|o| o.id.clone())
            });
            let rel = format!("{}/{map}", jetbrains_basis(os));
            let proces = match product.as_str() {
                "IntelliJIdea" | "IdeaIC" => "idea".to_string(),
                p if p.starts_with("PyCharm") => "pycharm".to_string(),
                p => p.to_lowercase(),
            };
            let meta = KruisMeta {
                kruis: "jetbrains".into(),
                os: Some(os),
                map: rel.clone(),
                product: Some(map.clone()),
                proces: Some(proces),
                ..Default::default()
            };
            let naam = if win.is_empty() { product.clone() } else { win.to_string() };
            uit.push(onderdeel(
                format!("appdata:jetbrains.{product}"),
                &naam,
                meta,
                grootte(&thuis.join(&rel)),
                hoort,
                Dekking::Deels(t("Plugins installeer je opnieuw; paden naar SDK's stel je opnieuw in.", "You reinstall plugins and set SDK paths again.")),
                os,
            ));
        }
    }
    uit
}

/// "IntelliJIdea2025.2" -> ("IntelliJIdea", (2025, 2)).
pub fn jetbrains_naam(n: &str) -> Option<(String, (u32, u32))> {
    let i = n.find(|c: char| c.is_ascii_digit())?;
    let (product, versie) = n.split_at(i);
    if product.is_empty() || !product.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let (a, b) = versie.split_once('.')?;
    Some((product.to_string(), (a.parse().ok().filter(|j| *j >= 2015)?, b.parse().ok()?)))
}

/// Extensie-ids uit `<map>/extensions.json`, anders uit de mapnamen.
pub fn extensies_lezen(map: &Path) -> Vec<String> {
    let mut uit: Vec<String> = vec![];
    if let Ok(s) = fs::read_to_string(map.join("extensions.json")) {
        if let Ok(serde_json::Value::Array(a)) = serde_json::from_str::<serde_json::Value>(&s) {
            for e in a {
                if let Some(id) = e.pointer("/identifier/id").and_then(|i| i.as_str()) {
                    uit.push(id.to_lowercase());
                }
            }
        }
    }
    if uit.is_empty() {
        if let Ok(rd) = fs::read_dir(map) {
            for e in rd.flatten().filter(|e| e.path().is_dir()) {
                let n = e.file_name().to_string_lossy().to_lowercase();
                // "ms-python.python-2024.1.0" (plus eventueel "-darwin-arm64")
                if let Some(i) = n.find(|c: char| c.is_ascii_digit()).filter(|&i| i > 1 && n.as_bytes()[i - 1] == b'-') {
                    let id = &n[..i - 1];
                    if id.contains('.') {
                        uit.push(id.to_string());
                    }
                }
            }
        }
    }
    uit.sort();
    uit.dedup();
    uit
}

/// Zet sneltoetsen om tussen Mac en Windows in alle tekenreeksen die op een
/// toetscombinatie lijken ("cmd+shift+p", "cmd-k cmd-s"). `scheiding` is '+' (VS Code)
/// of '-' (Zed).
pub fn zet_toetsen_om(tekst: &str, scheiding: char, naar: Os) -> String {
    let (van, wordt) = match naar {
        Os::Windows => ("cmd", "ctrl"),
        Os::Mac => ("ctrl", "cmd"),
    };
    let mut uit = String::with_capacity(tekst.len());
    let mut chars = tekst.char_indices().peekable();
    let mut in_commentaar = false;
    while let Some((i, c)) = chars.next() {
        if in_commentaar {
            uit.push(c);
            if c == '\n' {
                in_commentaar = false;
            }
            continue;
        }
        if c == '/' && tekst[i + 1..].starts_with('/') {
            in_commentaar = true;
            uit.push(c);
            continue;
        }
        if c != '"' {
            uit.push(c);
            continue;
        }
        // Tekenreeks lezen tot de sluitende aanhalingstekens.
        let mut inhoud = String::new();
        let mut esc = false;
        let mut dicht = false;
        for (_, d) in chars.by_ref() {
            if esc {
                inhoud.push(d);
                esc = false;
            } else if d == '\\' {
                inhoud.push(d);
                esc = true;
            } else if d == '"' {
                dicht = true;
                break;
            } else {
                inhoud.push(d);
            }
        }
        let is_toets = inhoud.contains(scheiding)
            && inhoud.chars().all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == scheiding || x == ' ' || "[]/\\;',.=`_".contains(x))
            && inhoud.split([' ', scheiding]).any(|w| matches!(w, "cmd" | "ctrl" | "alt" | "shift" | "meta" | "win" | "super" | "fn"));
        uit.push('"');
        if is_toets {
            let akkoorden: Vec<String> = inhoud
                .split(' ')
                .map(|a| a.split(scheiding).map(|w| if w == van { wordt } else { w }).collect::<Vec<_>>().join(&scheiding.to_string()))
                .collect();
            uit.push_str(&akkoorden.join(" "));
        } else {
            uit.push_str(&inhoud);
        }
        if dicht {
            uit.push('"');
        }
    }
    uit
}

/// Kluizen uit obsidian.json die binnen de thuismap maar buiten de gewone persoonlijke
/// mappen staan: die neemt Verhuis zelf mee (de rest gaat mee met de bestanden).
fn losse_kluizen(json: &Path, thuis: &Path) -> Vec<String> {
    const GEWOON: &[&str] = &["Desktop", "Documents", "Downloads", "Pictures", "Music", "Movies", "Videos", "Library", "AppData", "OneDrive"];
    let Ok(s) = fs::read_to_string(json) else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) else { return vec![] };
    let mut uit = vec![];
    for (_, k) in v.get("vaults").and_then(|x| x.as_object()).into_iter().flatten() {
        let Some(p) = k.get("path").and_then(|x| x.as_str()) else { continue };
        let Some(rel) = relatief(p, thuis) else { continue };
        let eerste = rel.split('/').next().unwrap_or("");
        if !rel.is_empty() && !GEWOON.iter().any(|g| g.eq_ignore_ascii_case(eerste)) && thuis.join(&rel).is_dir() {
            uit.push(rel);
        }
    }
    uit.sort();
    uit.dedup();
    uit
}

/// Pad relatief aan een thuismap, met gewone schuine strepen (werkt voor beide OS'en).
pub fn relatief(pad: &str, thuis: &Path) -> Option<String> {
    let norm = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_string();
    let p = norm(pad);
    let th = norm(&thuis.to_string_lossy());
    let lp = p.to_lowercase();
    let lt = th.to_lowercase();
    if lp == lt {
        return Some(String::new());
    }
    if lp.starts_with(&format!("{lt}/")) {
        return Some(p[th.len() + 1..].to_string());
    }
    None
}

/// Pad op het doel, in de schrijfwijze van dat OS.
pub fn pad_op_doel(os: Os, thuis: &Path, rel: &str) -> String {
    let th = thuis.to_string_lossy();
    match os {
        Os::Mac => {
            if rel.is_empty() {
                th.into_owned()
            } else {
                format!("{}/{}", th.trim_end_matches('/'), rel)
            }
        }
        Os::Windows => {
            let th = th.replace('/', "\\");
            if rel.is_empty() {
                th
            } else {
                format!("{}\\{}", th.trim_end_matches('\\'), rel.replace('/', "\\"))
            }
        }
    }
}

pub fn inpakken(o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
    let meta: KruisMeta = serde_json::from_value(o.meta.clone())?;
    let bron = omg.thuis.join(&meta.map);
    let mut g = 0u64;
    let filter = |r: &Path, m: &fs::Metadata| standaard_filter(r, m);
    let mut neem = |pak: &mut dyn Inpakker, doel: &str, p: &Path| -> Result<()> {
        match fs::symlink_metadata(p) {
            Ok(m) if m.is_dir() => g += pak.map(doel, p, &filter)?,
            Ok(m) if m.is_file() => {
                pak.bestand(doel, p)?;
                g += m.len();
            }
            _ => {}
        }
        Ok(())
    };
    match meta.kruis.as_str() {
        s if EDITORS.iter().any(|e| e.soort == s) => {
            let e = EDITORS.iter().find(|e| e.soort == s).unwrap();
            for f in ["settings.json", "keybindings.json", "tasks.json", "snippets", "profiles"] {
                neem(pak, &format!("User/{f}"), &bron.join(f))?;
            }
            let ext = extensies_lezen(&omg.thuis.join(e.extensies));
            pak.gegevens("extensies.json", &serde_json::to_vec(&ext)?)?;
        }
        "zed" => {
            for f in ["settings.json", "keymap.json", "tasks.json", "themes", "snippets"] {
                neem(pak, &format!("zed/{f}"), &bron.join(f))?;
            }
        }
        "sublime" => {
            neem(pak, "sublime/Packages", &bron.join("Packages"))?;
            neem(pak, "sublime/Installed Packages", &bron.join("Installed Packages"))?;
        }
        "obsidian" => {
            neem(pak, "obsidian.json", &bron.join("obsidian.json"))?;
            for (i, k) in meta.kluizen.iter().enumerate() {
                neem(pak, &format!("kluizen/{i}"), &omg.thuis.join(k))?;
            }
        }
        "jetbrains" => {
            neem(pak, "jetbrains", &bron)?;
        }
        k => bail!("onbekende soort {k}"),
    }
    Ok(OnderdeelInhoud {
        id: o.id.clone(),
        soort: Soort::AppGegevens,
        naam: o.naam.clone(),
        code: format!("appdata.{}", meta.kruis),
        map: onderdeel_map(&o.id),
        hoort_bij: o.hoort_bij.clone(),
        grootte: g,
        meta: serde_json::to_value(&meta)?,
    })
}

pub struct KruisHersteller {
    _d: super::Diensten,
}

impl KruisHersteller {
    pub fn new(d: super::Diensten) -> KruisHersteller {
        KruisHersteller { _d: d }
    }
}

impl Hersteller for KruisHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &[
            "appdata.vscode", "appdata.cursor", "appdata.vscodium", "appdata.windsurf", "appdata.jetbrains", "appdata.zed",
            "appdata.sublime", "appdata.obsidian",
        ]
    }

    fn sluit_eerst(&self, inhoud: &OnderdeelInhoud) -> Vec<String> {
        let meta: KruisMeta = serde_json::from_value(inhoud.meta.clone()).unwrap_or_default();
        meta.proces.into_iter().collect()
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let meta: KruisMeta = serde_json::from_value(inhoud.meta.clone())?;
        let bron_os = meta.os.unwrap_or(h.bron.os);
        let doel_os = h.doel.os;
        let mut u = Uitkomst::gelukt(&inhoud.id);
        match meta.kruis.as_str() {
            s if EDITORS.iter().any(|e| e.soort == s) => {
                let e = EDITORS.iter().find(|e| e.soort == s).unwrap();
                editor_neerzetten(e, map, h, bron_os, &mut u)?;
            }
            "zed" => {
                let doel = h.thuis.join(match doel_os {
                    Os::Mac => ".config/zed",
                    Os::Windows => "AppData/Roaming/Zed",
                });
                let mut n = 0;
                for f in ["settings.json", "keymap.json", "tasks.json"] {
                    let b = map.join("zed").join(f);
                    if !b.is_file() {
                        continue;
                    }
                    if f == "keymap.json" && bron_os != doel_os {
                        let s = fs::read_to_string(&b)?;
                        schrijf(h, &doel.join(f), zet_toetsen_om(&s, '-', doel_os).as_bytes())?;
                    } else {
                        plaats(h, &b, &doel.join(f))?;
                    }
                    n += 1;
                }
                for d in ["themes", "snippets"] {
                    let b = map.join("zed").join(d);
                    if b.is_dir() {
                        n += samen(h, &b, &doel.join(d))?.0;
                    }
                }
                u.regels.push(t(&format!("{n} instellingen gezet"), &format!("{n} settings placed")));
            }
            "sublime" => {
                let doel = h.thuis.join(match doel_os {
                    Os::Mac => "Library/Application Support/Sublime Text",
                    Os::Windows => "AppData/Roaming/Sublime Text",
                });
                let mut n = 0;
                for d in ["Packages", "Installed Packages"] {
                    let b = map.join("sublime").join(d);
                    if b.is_dir() {
                        n += samen(h, &b, &doel.join(d))?.0;
                    }
                }
                u.regels.push(t(&format!("{n} bestanden neergezet"), &format!("{n} files placed")));
            }
            "obsidian" => obsidian_neerzetten(&meta, map, h, &mut u)?,
            "jetbrains" => {
                let product = meta.product.clone().unwrap_or_default();
                if product.is_empty() || product.contains(['/', '\\']) || product.contains("..") {
                    bail!("ongeldige productmap");
                }
                let b = map.join("jetbrains");
                let doel = h.thuis.join(jetbrains_basis(doel_os)).join(&product);
                if bron_os != doel_os {
                    // Plugins en paden naar SDK's horen bij het oude OS.
                    for weg in ["plugins", "options/jdk.table.xml", "options/recentProjects.xml", "options/recentSolutions.xml"] {
                        let p = b.join(weg);
                        if p.is_dir() {
                            fs::remove_dir_all(&p)?;
                        } else if p.is_file() {
                            fs::remove_file(&p)?;
                        }
                    }
                    u.status = Status::Deels;
                    u.regels.push(t("Plugins installeer je opnieuw", "Reinstall your plugins"));
                }
                let (n, _) = samen(h, &b, &doel)?;
                u.regels.push(t(&format!("{n} instellingen neergezet"), &format!("{n} settings placed")));
            }
            k => bail!("onbekende soort {k}"),
        }
        Ok(u)
    }
}

fn editor_cli(e: &Editor, h: &Herstel) -> Option<PathBuf> {
    let kandidaten = match h.doel.os {
        Os::Mac => vec![h.programmas.join(e.mac_cli)],
        Os::Windows => vec![h.thuis.join(e.win_cli), PathBuf::from(e.win_cli_alle)],
    };
    kandidaten.into_iter().find(|p| p.is_file())
}

fn editor_neerzetten(e: &Editor, map: &Path, h: &mut Herstel, bron_os: Os, u: &mut Uitkomst) -> Result<()> {
    let doel_os = h.doel.os;
    let user = h.thuis.join(os_pad(doel_os, e.mac_user, e.win_user));
    let mut n = 0;
    for f in ["settings.json", "keybindings.json", "tasks.json"] {
        let b = map.join("User").join(f);
        if !b.is_file() {
            continue;
        }
        if f == "keybindings.json" && bron_os != doel_os {
            let s = fs::read_to_string(&b)?;
            schrijf(h, &user.join(f), zet_toetsen_om(&s, '+', doel_os).as_bytes())?;
        } else {
            plaats(h, &b, &user.join(f))?;
        }
        n += 1;
    }
    for d in ["snippets", "profiles"] {
        let b = map.join("User").join(d);
        if b.is_dir() {
            n += samen(h, &b, &user.join(d))?.0;
        }
    }
    u.regels.push(t(&format!("{n} instellingen gezet"), &format!("{n} settings placed")));
    let ext: Vec<String> = fs::read(map.join("extensies.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if ext.is_empty() {
        return Ok(());
    }
    let Some(cli) = editor_cli(e, h) else {
        u.status = Status::Deels;
        u.handmatig.push(Stap {
            tekst: t(
                &format!("Installeer deze extensies in {}: {}", e.naam, ext.join(", ")),
                &format!("Install these extensions in {}: {}", e.naam, ext.join(", ")),
            ),
            open: None,
            knop: None,
        });
        return Ok(());
    };
    let cli_s = cli.to_string_lossy().into_owned();
    let (mut goed, mut fout) = (0, vec![]);
    for (i, x) in ext.iter().enumerate() {
        h.meld(crate::model::Voortgang {
            fase: "neerzetten".into(),
            onderdeel: Some(u.id.clone()),
            tekst: Some(t(&format!("Extensie {x}"), &format!("Extension {x}"))),
            gedaan: i as u64,
            totaal: ext.len() as u64,
        });
        let o = h.uitvoerder.draai(&cli_s, &["--install-extension", x, "--force"], None)?;
        if o.ok() {
            goed += 1;
            h.bij_terugdraaien(&cli_s, &["--uninstall-extension", x]);
        } else {
            fout.push(x.clone());
        }
    }
    u.regels.push(t(&format!("{goed} extensies geïnstalleerd"), &format!("{goed} extensions installed")));
    if !fout.is_empty() {
        u.status = Status::Deels;
        u.handmatig.push(Stap {
            tekst: t(
                &format!("Deze extensies lukten niet, installeer ze zelf: {}", fout.join(", ")),
                &format!("These extensions failed, install them yourself: {}", fout.join(", ")),
            ),
            open: None,
            knop: None,
        });
    }
    Ok(())
}

fn obsidian_neerzetten(meta: &KruisMeta, map: &Path, h: &mut Herstel, u: &mut Uitkomst) -> Result<()> {
    let doel_os = h.doel.os;
    let bron_thuis = PathBuf::from(meta.bron_thuis.clone().unwrap_or_default());
    // Losse kluizen eerst neerzetten op dezelfde plek in de nieuwe thuismap.
    for (i, k) in meta.kluizen.iter().enumerate() {
        let b = map.join("kluizen").join(i.to_string());
        if b.is_dir() {
            let rel = crate::pak::veilig_relatief(k)?;
            let doel = h.thuis.join(rel);
            samen(h, &b, &doel)?;
        }
    }
    let s = fs::read_to_string(map.join("obsidian.json"))?;
    let mut v: serde_json::Value = serde_json::from_str(&s)?;
    let (mut omgezet, mut weg) = (0, 0);
    if let Some(kluizen) = v.get_mut("vaults").and_then(|x| x.as_object_mut()) {
        kluizen.retain(|_, k| {
            let Some(p) = k.get("path").and_then(|x| x.as_str()).map(String::from) else { return false };
            match relatief(&p, &bron_thuis) {
                Some(rel) if doel_os == Os::Windows && rel.starts_with("Library/") => {
                    weg += 1;
                    false
                }
                Some(rel) => {
                    k["path"] = serde_json::Value::String(pad_op_doel(doel_os, &h.thuis, &rel));
                    omgezet += 1;
                    true
                }
                None if meta.os == Some(doel_os) => true,
                None => {
                    weg += 1;
                    false
                }
            }
        });
    }
    let doel = h.thuis.join(match doel_os {
        Os::Mac => "Library/Application Support/obsidian/obsidian.json",
        Os::Windows => "AppData/Roaming/obsidian/obsidian.json",
    });
    // Kluizen die op het doel al bekend zijn blijven staan.
    if let Ok(bestaand) = fs::read_to_string(&doel).map(|s| serde_json::from_str::<serde_json::Value>(&s)) {
        if let (Ok(b), Some(nieuw)) = (bestaand, v.get_mut("vaults").and_then(|x| x.as_object_mut())) {
            for (id, k) in b.get("vaults").and_then(|x| x.as_object()).into_iter().flatten() {
                nieuw.entry(id.clone()).or_insert(k.clone());
            }
        }
    }
    schrijf(h, &doel, &serde_json::to_vec_pretty(&v)?)?;
    u.regels.push(t(&format!("{omgezet} kluizen bekend gemaakt"), &format!("{omgezet} vaults registered")));
    if weg > 0 {
        u.status = Status::Deels;
        u.regels.push(t(
            &format!("{weg} kluizen stonden buiten je thuismap en komen niet mee"),
            &format!("{weg} vaults were outside your home folder and did not come along"),
        ));
    }
    Ok(())
}

fn samen(h: &mut Herstel, bron: &Path, doel: &Path) -> Result<(u64, u64)> {
    super::leg_nieuwe_map_vast(h, doel)?;
    h.voeg_samen(bron, doel)
}

fn plaats(h: &mut Herstel, bron: &Path, doel: &Path) -> Result<()> {
    if let Some(o) = doel.parent() {
        super::leg_nieuwe_map_vast(h, o)?;
    }
    h.plaats(bron, doel)
}

fn schrijf(h: &mut Herstel, doel: &Path, data: &[u8]) -> Result<()> {
    if let Some(o) = doel.parent() {
        super::leg_nieuwe_map_vast(h, o)?;
    }
    h.schrijf(doel, data)
}
