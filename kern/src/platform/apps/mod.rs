//! Domein apps, van stroom A. Zie SPEC.md, secties 3.4, 3.5 en 4.1.
//!
//! - `app:<sleutel>` (soort Apps, code `app`): één programma. Op het doel vers en
//!   officieel installeren: Mac via de Homebrew-cask (zonder Homebrew) of de App Store,
//!   Windows via winget. Geen treffer en Mac naar Mac: de app-bundel zelf.
//! - `appdata:<bundel-id of naam>` (soort AppGegevens, code `appdata.mac` of
//!   `appdata.win`): instellingen en gegevens van één programma, zelfde OS.
//! - `appdata:<naam>` met een kruiscode (`appdata.vscode`, `appdata.jetbrains`, ...):
//!   instellingen die ook naar het andere OS kunnen. Zie `kruis.rs`.
//!
//! Alles wat het systeem raakt gaat via `Uitvoerder` (in tests `Opname`), het netwerk
//! via `Netwerk` en de catalogus via `Catalogus`, zodat tests nepversies meegeven.

pub mod app;
pub mod gegevens;
pub mod installeer_mac;
pub mod installeer_win;
pub mod kruis;
pub mod mac;
pub mod windows;

use super::{Hersteller, Omgeving, Verzamelaar};
use crate::catalogus::{self, CatalogusApp};
use crate::model::{Onderdeel, OnderdeelInhoud, Os, Tekst};
use crate::pak::Inpakker;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;

pub fn verzamelaars() -> Vec<Box<dyn Verzamelaar>> {
    vec![Box::new(AppsVerzamelaar::new(Diensten::standaard()))]
}

pub fn herstellers() -> Vec<Box<dyn Hersteller>> {
    let d = Diensten::standaard();
    vec![
        Box::new(AppHersteller::new(d.clone())),
        Box::new(gegevens::GegevensHersteller),
        Box::new(kruis::KruisHersteller::new(d)),
    ]
}

// ── Catalogus en netwerk achter een eigen trait ──

/// Opzoeken in de catalogus. Standaard `catalogus::zoek_*`; tests geven een nepversie.
pub trait Catalogus: Send + Sync {
    fn zoek_mac(&self, bundel_id: Option<&str>, app_bestand: &str) -> Option<CatalogusApp>;
    fn zoek_windows(&self, winget_id: Option<&str>, weergavenaam: &str) -> Option<CatalogusApp>;
    fn op_sleutel(&self, sleutel: &str) -> Option<CatalogusApp>;
}

/// De meegebakken catalogus van stroom C.
pub struct StandaardCatalogus;

impl Catalogus for StandaardCatalogus {
    fn zoek_mac(&self, bundel_id: Option<&str>, app_bestand: &str) -> Option<CatalogusApp> {
        catalogus::zoek_mac(bundel_id, app_bestand).cloned()
    }
    fn zoek_windows(&self, winget_id: Option<&str>, weergavenaam: &str) -> Option<CatalogusApp> {
        catalogus::zoek_windows(winget_id, weergavenaam).cloned()
    }
    fn op_sleutel(&self, sleutel: &str) -> Option<CatalogusApp> {
        catalogus::op_sleutel(sleutel).cloned()
    }
}

/// Internet: tekst ophalen (cask-API, iTunes-opzoekdienst) en bestanden downloaden.
pub trait Netwerk: Send + Sync {
    fn tekst(&self, url: &str) -> Result<String>;
    /// Download naar `doel`; `voortgang(gedaan, totaal)` (totaal 0 als onbekend).
    fn download(&self, url: &str, doel: &Path, voortgang: &dyn Fn(u64, u64)) -> Result<()>;
}

/// Via `curl`, dat op elke Mac en op Windows 10 en nieuwer staat.
pub struct Curl;

const AGENT: &str = "Verhuis/1.0 (+https://verhuis.aaltun.nl)";

impl Netwerk for Curl {
    fn tekst(&self, url: &str) -> Result<String> {
        let uit = Command::new("curl")
            .args(["-fsSL", "-m", "60", "--retry", "2", "-A", AGENT, url])
            .stdin(Stdio::null())
            .output()
            .context("curl starten")?;
        if !uit.status.success() {
            bail!("ophalen mislukt ({}): {}", url, String::from_utf8_lossy(&uit.stderr).trim());
        }
        Ok(String::from_utf8_lossy(&uit.stdout).into_owned())
    }

    fn download(&self, url: &str, doel: &Path, voortgang: &dyn Fn(u64, u64)) -> Result<()> {
        // Eerst de grootte (laatste Content-Length na omleidingen), dan downloaden en
        // intussen de bestandsgrootte volgen.
        let totaal = Command::new("curl")
            .args(["-sIL", "-m", "30", "-A", AGENT, url])
            .stdin(Stdio::null())
            .output()
            .ok()
            .map(|o| laatste_lengte(&String::from_utf8_lossy(&o.stdout)))
            .unwrap_or(0);
        let doel_s = doel.to_string_lossy().into_owned();
        let mut kind = Command::new("curl")
            .args(["-fsSL", "--retry", "2", "--connect-timeout", "30", "-A", AGENT, "-o", &doel_s, url])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .context("curl starten")?;
        loop {
            if let Some(st) = kind.try_wait()? {
                let mut fout = String::new();
                if let Some(mut e) = kind.stderr.take() {
                    use std::io::Read;
                    let _ = e.read_to_string(&mut fout);
                }
                if !st.success() {
                    bail!("download mislukt: {}", fout.trim());
                }
                let g = std::fs::metadata(doel).map(|m| m.len()).unwrap_or(0);
                voortgang(g, totaal.max(g));
                return Ok(());
            }
            let g = std::fs::metadata(doel).map(|m| m.len()).unwrap_or(0);
            voortgang(g, totaal);
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }
}

fn laatste_lengte(koppen: &str) -> u64 {
    koppen
        .lines()
        .filter_map(|r| {
            let (k, v) = r.split_once(':')?;
            if k.trim().eq_ignore_ascii_case("content-length") {
                v.trim().parse::<u64>().ok()
            } else {
                None
            }
        })
        .next_back()
        .unwrap_or(0)
}

/// Wat de domeincode van buiten nodig heeft.
#[derive(Clone)]
pub struct Diensten {
    pub catalogus: Arc<dyn Catalogus>,
    pub net: Arc<dyn Netwerk>,
    /// Waar `mas` (Mac App Store-opdrachtregel) kan staan. In tests leeg.
    pub mas_paden: Vec<std::path::PathBuf>,
}

impl Diensten {
    pub fn standaard() -> Diensten {
        Diensten {
            catalogus: Arc::new(StandaardCatalogus),
            net: Arc::new(Curl),
            mas_paden: vec!["/opt/homebrew/bin/mas".into(), "/usr/local/bin/mas".into()],
        }
    }
}

// ── Gegevens die van inpakken naar neerzetten gaan ──

/// `meta` van een `app:`-onderdeel (zowel in `Onderdeel` als `OnderdeelInhoud`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppMeta {
    /// OS van de bron.
    pub os: Option<Os>,
    pub naam: String,
    /// Sleutel in de catalogus, als er een treffer was.
    pub sleutel: Option<String>,
    pub cask: Option<String>,
    pub mas: Option<u64>,
    pub winget: Option<String>,
    pub msstore: Option<String>,
    pub homepage: Option<String>,
    /// Bestandsnamen van de app op een Mac volgens de catalogus.
    #[serde(default)]
    pub mac_apps: Vec<String>,
    // Mac-bron
    pub bundel_id: Option<String>,
    /// "Rectangle.app"
    pub app_bestand: Option<String>,
    /// Volledig pad op de bron (alleen voor inpakken).
    pub pad: Option<String>,
    pub versie: Option<String>,
    #[serde(default)]
    pub app_store: bool,
    /// "arm64", "x86_64"
    #[serde(default)]
    pub archs: Vec<String>,
    /// De app-bundel zelf gaat mee (geen catalogustreffer, Mac).
    #[serde(default)]
    pub bundel_mee: bool,
    // Windows-bron
    pub uitgever: Option<String>,
}

impl AppMeta {
    pub fn van(v: &serde_json::Value) -> AppMeta {
        serde_json::from_value(v.clone()).unwrap_or_default()
    }
    pub fn json(&self) -> serde_json::Value {
        serde_json::to_value(self).unwrap_or(serde_json::Value::Null)
    }
    /// Vul aan uit een catalogustreffer.
    pub fn met_catalogus(&mut self, c: &CatalogusApp) {
        self.sleutel = Some(c.sleutel.clone());
        if self.homepage.is_none() {
            self.homepage = c.homepage.clone();
        }
        if let Some(m) = &c.mac {
            self.cask = self.cask.take().or(m.cask.clone());
            self.mas = self.mas.or(m.mas);
            if self.mac_apps.is_empty() {
                self.mac_apps = m.apps.clone();
            }
        }
        if let Some(w) = &c.windows {
            self.winget = self.winget.take().or(w.winget.clone());
            self.msstore = self.msstore.take().or(w.msstore.clone());
        }
    }
}

/// Maak een id-deel veilig: alleen [A-Za-z0-9._-], de rest wordt '-'.
pub fn veilig(s: &str) -> String {
    let mut uit: String = s
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '-' })
        .collect();
    while uit.contains("--") {
        uit = uit.replace("--", "-");
    }
    uit.trim_matches('-').to_string()
}

/// Id van een app-onderdeel: `app:<catalogussleutel>`, anders afgeleid van bundel-id
/// (Mac) of winget-id of naam (Windows). Stroom B gebruikt dit voor `hoort_bij`.
pub fn app_id(sleutel: Option<&str>, terugval: &str) -> String {
    match sleutel {
        Some(s) => format!("app:{}", veilig(s)),
        None => format!("app:{}", veilig(&terugval.to_lowercase())),
    }
}

/// Png-bytes als data-URL.
pub fn png_data_url(png: &[u8]) -> String {
    use base64::Engine;
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

/// `Herstel` legt mappen die het zelf aanmaakt (de doelmap van `voeg_samen`, de
/// oudermappen bij `plaats` en `schrijf`) niet vast. Roep dit eerst aan: de hoogste
/// map onder `h.thuis` of `h.programmas` die nog niet bestaat komt in het logboek,
/// zodat Ongedaan maken hem ook weer weghaalt.
pub fn leg_nieuwe_map_vast(h: &mut crate::herstel::Herstel, map: &Path) -> Result<()> {
    if map.exists() {
        return Ok(());
    }
    let grens = [h.thuis.clone(), h.programmas.clone()];
    let mut hoogste = map.to_path_buf();
    while let Some(o) = hoogste.parent() {
        if o.exists() || grens.iter().any(|g| g == o) || !grens.iter().any(|g| o.starts_with(g)) {
            break;
        }
        hoogste = o.to_path_buf();
    }
    if grens.contains(&hoogste) {
        return Ok(());
    }
    h.bewaar(&hoogste)
}

pub(crate) fn t(nl: &str, en: &str) -> Tekst {
    Tekst::new(nl, en)
}

// ── Verzamelaar ──

pub struct AppsVerzamelaar {
    pub d: Diensten,
}

impl AppsVerzamelaar {
    pub fn new(d: Diensten) -> AppsVerzamelaar {
        AppsVerzamelaar { d }
    }
}

impl Verzamelaar for AppsVerzamelaar {
    fn naam(&self) -> &'static str {
        "apps"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let mut uit = match omg.apparaat.os {
            Os::Mac => mac::scan(omg, &self.d)?,
            Os::Windows => windows::scan(omg, &self.d)?,
        };
        let apps: Vec<Onderdeel> = uit.iter().filter(|o| o.id.starts_with("app:")).cloned().collect();
        uit.extend(kruis::scan(omg, &apps));
        // Een kruisonderdeel vervangt het gewone appdata-onderdeel van die app.
        let kruis_bij: Vec<String> = uit
            .iter()
            .filter(|o| o.meta.get("kruis").is_some())
            .filter_map(|o| o.hoort_bij.clone())
            .collect();
        uit.retain(|o| {
            o.meta.get("kruis").is_some()
                || !o.id.starts_with("appdata:")
                || !o.hoort_bij.as_ref().is_some_and(|h| kruis_bij.contains(h))
        });
        let mut gezien = std::collections::HashSet::new();
        uit.retain(|o| gezien.insert(o.id.clone()));
        Ok(uit)
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        if o.id.starts_with("app:") {
            return match omg.apparaat.os {
                Os::Mac => mac::inpakken_app(o, pak, omg, &self.d),
                Os::Windows => windows::inpakken_app(o, pak, omg),
            };
        }
        if o.meta.get("kruis").is_some() {
            return kruis::inpakken(o, pak, omg);
        }
        if o.id.starts_with("appdata:") {
            return match omg.apparaat.os {
                Os::Mac => gegevens::inpakken_mac(o, pak, omg),
                Os::Windows => gegevens::inpakken_win(o, pak, omg),
            };
        }
        bail!("onbekend onderdeel voor apps: {}", o.id)
    }
}

pub use app::AppHersteller;
