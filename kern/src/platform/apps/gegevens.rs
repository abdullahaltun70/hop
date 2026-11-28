//! Instellingen en gegevens van één programma, op hetzelfde OS (`appdata.mac`, `appdata.win`).
//!
//! Mac: `defaults export` van het domein (niet het plist-bestand, vanwege cfprefsd),
//! plus Application Support, Containers en Group Containers van die app, zonder caches.
//! Windows: de mappen van die app in %APPDATA% en %LOCALAPPDATA%.
//! Browsers en de inlog van Electron-apps zijn van stroom B en blijven hier buiten.

use super::t;
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Status, Toestemming, Uitkomst};
use crate::pak::{standaard_filter, Inpakker};
use crate::platform::{Hersteller, Omgeving};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Wat de gegevensscan van een app moet weten.
#[derive(Debug, Clone, Default)]
pub struct AppKern {
    /// Id van het app-onderdeel (voor `hoort_bij`).
    pub id: String,
    pub naam: String,
    /// Mac: bundel-id. Windows: leeg.
    pub bundel_id: String,
    /// Mogelijke mapnamen (Application Support/<naam>, AppData/Roaming/<naam>).
    pub map_namen: Vec<String>,
    /// Mac: app-groepen voor Group Containers.
    pub groepen: Vec<String>,
    /// Procesnaam, voor `sluit_eerst`.
    pub proces: String,
}

/// `meta` van een appdata-onderdeel.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GegevensMeta {
    pub os: Option<Os>,
    /// Mac: defaults-domein.
    pub domein: Option<String>,
    /// Mappen relatief aan de thuismap, met gewone schuine strepen.
    #[serde(default)]
    pub mappen: Vec<String>,
    #[serde(default)]
    pub proces: Option<String>,
}

/// Browsers (stroom B): hun gegevens niet hier.
const BROWSERS_MAC: &[&str] = &[
    "com.google.chrome", "com.microsoft.edgemac", "com.brave.browser", "company.thebrowser.browser",
    "com.vivaldi.vivaldi", "com.operasoftware.opera", "org.chromium.chromium", "org.mozilla.firefox",
    "org.mozilla.nightly", "org.mozilla.firefoxdeveloperedition", "app.zen-browser.zen", "com.apple.safari",
    "net.waterfox.waterfox", "org.torproject.torbrowser", "com.kagi.kagimacos",
];

pub fn is_browser_mac(bundel_id: &str) -> bool {
    let b = bundel_id.to_ascii_lowercase();
    BROWSERS_MAC.iter().any(|x| b == *x || b.starts_with(&format!("{x}.")))
}

/// Mapnamen in AppData die van browsers of Windows zelf zijn.
const NIET_WIN: &[&str] = &[
    "microsoft", "packages", "temp", "google", "mozilla", "bravesoftware", "vivaldi", "opera software",
    "chromium", "crashdumps", "connecteddevicesplatform", "d3dscache", "programs", "comms", "publishers",
    "nvidia", "nvidia corporation", "intel", "amd", "virtualstore", "squirreltemp", "verhuis", "hop",
];

fn grootte_map(p: &Path) -> (u64, u64) {
    let (mut g, mut n) = (0u64, 0u64);
    let mut it = walkdir::WalkDir::new(p).follow_links(false).min_depth(1).into_iter();
    while let Some(e) = it.next() {
        let Ok(e) = e else { continue };
        let rel = e.path().strip_prefix(p).unwrap_or(e.path());
        let Ok(m) = e.path().symlink_metadata() else { continue };
        if !standaard_filter(rel, &m) {
            if m.is_dir() {
                it.skip_current_dir();
            }
            continue;
        }
        if m.is_file() {
            g += m.len();
            n += 1;
        }
    }
    (g, n)
}

/// Grens waarboven een onderdeel standaard uit staat (bijvoorbeeld een virtuele schijf).
const GROOT: u64 = 2 * 1024 * 1024 * 1024;

fn onderdeel(id: String, k: &AppKern, meta: GegevensMeta, grootte: u64, aantal: u64, vraagt: Vec<Toestemming>, os: Os) -> Onderdeel {
    let niet = t(
        "Deze instellingen passen alleen op hetzelfde soort computer.",
        "These settings only fit the same kind of computer.",
    );
    let (naar_mac, naar_windows) = match os {
        Os::Mac => (Dekking::Volledig, Dekking::Niet(niet)),
        Os::Windows => (Dekking::Niet(niet), Dekking::Volledig),
    };
    let groot = grootte > GROOT;
    Onderdeel {
        id,
        soort: Soort::AppGegevens,
        naam: t(&format!("Instellingen van {}", k.naam), &format!("{} settings", k.naam)),
        uitleg: Some(if groot {
            t("Heel groot, staat daarom uit", "Very large, so it is off")
        } else {
            t("Instellingen en gegevens", "Settings and data")
        }),
        grootte,
        aantal: (aantal > 0).then_some(aantal),
        standaard_aan: !groot,
        hoort_bij: Some(k.id.clone()),
        naar_mac,
        naar_windows,
        icoon: None,
        vraagt,
        sluit_eerst: if k.proces.is_empty() { vec![] } else { vec![k.proces.clone()] },
        meta: serde_json::to_value(meta).unwrap_or_default(),
    }
}

/// Eén appdata-onderdeel per Mac-app met gegevens. Een Group Container gaat mee met
/// de eerste app die hem noemt.
pub fn scan_mac(omg: &Omgeving, apps: &[AppKern]) -> Vec<Onderdeel> {
    let lib = omg.thuis.join("Library");
    let mut geclaimd = std::collections::HashSet::new();
    let mut uit = vec![];
    for k in apps {
        if is_browser_mac(&k.bundel_id) || k.bundel_id.is_empty() {
            continue;
        }
        let mut meta = GegevensMeta { os: Some(Os::Mac), proces: Some(k.proces.clone()), ..Default::default() };
        let (mut g, mut n) = (0u64, 0u64);
        let mut beschermd = false;
        if lib.join("Preferences").join(format!("{}.plist", k.bundel_id)).is_file() {
            meta.domein = Some(k.bundel_id.clone());
            n += 1;
        }
        let mut gezien = std::collections::HashSet::new();
        for naam in &k.map_namen {
            if naam.is_empty() || !gezien.insert(naam.to_lowercase()) {
                continue;
            }
            let rel = format!("Library/Application Support/{naam}");
            let p = omg.thuis.join(&rel);
            if p.is_dir() {
                let (a, b) = grootte_map(&p);
                g += a;
                n += b;
                meta.mappen.push(rel);
            }
        }
        // Containers en Group Containers: zonder Volledige schijftoegang niet erin kijken
        // (dat geeft een systeemvraag), alleen of ze er zijn.
        let rel = format!("Library/Containers/{}", k.bundel_id);
        if omg.thuis.join(&rel).is_dir() {
            beschermd = true;
            if omg.volledige_schijftoegang {
                let (a, b) = grootte_map(&omg.thuis.join(&rel));
                g += a;
                n += b;
            }
            meta.mappen.push(rel);
        }
        for groep in &k.groepen {
            let rel = format!("Library/Group Containers/{groep}");
            if omg.thuis.join(&rel).is_dir() && geclaimd.insert(groep.clone()) {
                beschermd = true;
                if omg.volledige_schijftoegang {
                    let (a, b) = grootte_map(&omg.thuis.join(&rel));
                    g += a;
                    n += b;
                }
                meta.mappen.push(rel);
            }
        }
        if meta.domein.is_none() && meta.mappen.is_empty() {
            continue;
        }
        let vraagt = if beschermd && !omg.volledige_schijftoegang { vec![Toestemming::VolledigeSchijftoegang] } else { vec![] };
        uit.push(onderdeel(format!("appdata:{}", super::veilig(&k.bundel_id)), k, meta, g, n, vraagt, Os::Mac));
    }
    uit
}

/// Eén appdata-onderdeel per Windows-app met een eigen map in AppData.
/// `installatie` zijn de installatiemappen: een map in AppData\Local waarin het
/// programma zelf staat (Squirrel-apps zoals Slack) gaat niet mee.
pub fn scan_win(omg: &Omgeving, apps: &[(AppKern, Option<String>)]) -> Vec<Onderdeel> {
    let roaming = omg.thuis.join("AppData/Roaming");
    let local = omg.thuis.join("AppData/Local");
    let lijst = |p: &Path| -> Vec<String> {
        std::fs::read_dir(p)
            .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
            .unwrap_or_default()
    };
    let (r_namen, l_namen) = (lijst(&roaming), lijst(&local));
    let mut geclaimd = std::collections::HashSet::new();
    let mut uit = vec![];
    for (k, installatie) in apps {
        let mut meta = GegevensMeta { os: Some(Os::Windows), proces: Some(k.proces.clone()), ..Default::default() };
        let (mut g, mut n) = (0u64, 0u64);
        let inst = installatie.as_deref().map(|s| s.replace('\\', "/").to_lowercase());
        for (wortel, namen, rel_wortel) in [(&roaming, &r_namen, "AppData/Roaming"), (&local, &l_namen, "AppData/Local")] {
            for kandidaat in &k.map_namen {
                let kl = kandidaat.to_lowercase();
                if kl.len() < 3 || NIET_WIN.contains(&kl.as_str()) {
                    continue;
                }
                let Some(echt) = namen.iter().find(|n| n.to_lowercase() == kl) else { continue };
                let rel = format!("{rel_wortel}/{echt}");
                let p = wortel.join(echt);
                let p_l = p.to_string_lossy().replace('\\', "/").to_lowercase();
                if inst.as_ref().is_some_and(|i| i.starts_with(&p_l) || i.ends_with(&format!("/{rel_wortel}/{echt}").to_lowercase())) {
                    continue;
                }
                if !geclaimd.insert(rel.to_lowercase()) {
                    continue;
                }
                let (a, b) = grootte_map(&p);
                g += a;
                n += b;
                meta.mappen.push(rel);
            }
        }
        if meta.mappen.is_empty() {
            continue;
        }
        let id = format!("appdata:{}", k.id.trim_start_matches("app:"));
        uit.push(onderdeel(id, k, meta, g, n, vec![], Os::Windows));
    }
    uit
}

fn inhoud(o: &Onderdeel, code: &str, grootte: u64, meta: &GegevensMeta) -> OnderdeelInhoud {
    OnderdeelInhoud {
        id: o.id.clone(),
        soort: Soort::AppGegevens,
        naam: o.naam.clone(),
        code: code.into(),
        map: onderdeel_map(&o.id),
        hoort_bij: o.hoort_bij.clone(),
        grootte,
        meta: serde_json::to_value(meta).unwrap_or_default(),
    }
}

fn pak_mappen(pak: &mut dyn Inpakker, omg: &Omgeving, meta: &GegevensMeta) -> Result<u64> {
    let mut g = 0;
    for rel in &meta.mappen {
        let p = omg.thuis.join(rel);
        if p.is_dir() {
            g += pak.map(rel, &p, &|r, m| standaard_filter(r, m))?;
        }
    }
    Ok(g)
}

pub fn inpakken_mac(o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
    let mut meta: GegevensMeta = serde_json::from_value(o.meta.clone()).unwrap_or_default();
    let mut g = 0;
    if let Some(dom) = meta.domein.clone() {
        let uit = omg.uitvoerder.draai("defaults", &["export", &dom, "-"], None)?;
        if uit.ok() && !uit.stdout.is_empty() {
            g += uit.stdout.len() as u64;
            pak.gegevens("defaults.plist", &uit.stdout)?;
        } else {
            meta.domein = None;
        }
    }
    g += pak_mappen(pak, omg, &meta)?;
    Ok(inhoud(o, "appdata.mac", g, &meta))
}

pub fn inpakken_win(o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
    let meta: GegevensMeta = serde_json::from_value(o.meta.clone()).unwrap_or_default();
    let g = pak_mappen(pak, omg, &meta)?;
    Ok(inhoud(o, "appdata.win", g, &meta))
}

pub struct GegevensHersteller;

impl Hersteller for GegevensHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["appdata.mac", "appdata.win"]
    }

    fn sluit_eerst(&self, inhoud: &OnderdeelInhoud) -> Vec<String> {
        let meta: GegevensMeta = serde_json::from_value(inhoud.meta.clone()).unwrap_or_default();
        meta.proces.into_iter().filter(|p| !p.is_empty()).collect()
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let meta: GegevensMeta = serde_json::from_value(inhoud.meta.clone()).unwrap_or_default();
        let bron_os = if inhoud.code == "appdata.win" { Os::Windows } else { Os::Mac };
        let mut u = Uitkomst::gelukt(&inhoud.id);
        if h.doel.os != bron_os {
            u.status = Status::Overgeslagen;
            u.regels.push(t(
                "Deze instellingen passen alleen op hetzelfde soort computer.",
                "These settings only fit the same kind of computer.",
            ));
            return Ok(u);
        }
        let mut fouten = 0;
        if let Some(dom) = &meta.domein {
            let plist = map.join("defaults.plist");
            if plist.is_file() {
                match zet_defaults(h, dom, &plist) {
                    Ok(()) => u.regels.push(t("Voorkeuren gezet", "Preferences set")),
                    Err(e) => {
                        fouten += 1;
                        u.regels.push(t(&format!("Voorkeuren niet gezet: {e:#}"), &format!("Preferences not set: {e:#}")));
                    }
                }
            }
        }
        let (mut gezet, mut zelfde) = (0, 0);
        for rel in &meta.mappen {
            let bron = map.join(crate::pak::veilig_relatief(rel)?);
            if !bron.is_dir() {
                continue;
            }
            let doel = h.thuis.join(crate::pak::veilig_relatief(rel)?);
            super::leg_nieuwe_map_vast(h, &doel)?;
            match h.voeg_samen(&bron, &doel) {
                Ok((a, b)) => {
                    gezet += a;
                    zelfde += b;
                }
                Err(e) => {
                    fouten += 1;
                    u.regels.push(t(&format!("Map {rel} niet gezet: {e:#}"), &format!("Folder {rel} not set: {e:#}")));
                }
            }
        }
        if gezet + zelfde > 0 {
            u.regels.push(t(&format!("{gezet} bestanden neergezet"), &format!("{gezet} files placed")));
        }
        if fouten > 0 {
            u.status = if u.regels.len() > fouten { Status::Deels } else { Status::Mislukt };
        }
        Ok(u)
    }
}

/// `defaults import`, met het oude domein veiliggesteld voor terugdraaien.
pub fn zet_defaults(h: &mut Herstel, domein: &str, plist: &Path) -> Result<()> {
    let bestond = h.uitvoerder.draai("defaults", &["read", domein], None)?.ok();
    if bestond {
        let kopie = h.terugmap.join("defaults").join(format!("{}.plist", super::veilig(domein)));
        std::fs::create_dir_all(kopie.parent().unwrap_or(&h.terugmap))?;
        let k = kopie.to_string_lossy().into_owned();
        let uit = h.uitvoerder.draai("defaults", &["export", domein, &k], None)?;
        if uit.ok() {
            h.bij_terugdraaien("defaults", &["import", domein, &k]);
        }
    } else {
        h.bij_terugdraaien("defaults", &["delete", domein]);
    }
    let p = plist.to_string_lossy().into_owned();
    let uit = h.uitvoerder.draai("defaults", &["import", domein, &p], None)?;
    if !uit.ok() {
        anyhow::bail!("{}", uit.fout().trim());
    }
    Ok(())
}
