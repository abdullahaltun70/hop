//! Domein browsers, van stroom B. Zie SPEC.md 4.2.
//!
//! Onderdelen:
//! - `browser:<naam>`: Chromium-familie (`chromium`), Firefox-familie (`firefox`), Safari (`safari`).
//! - `sleutels:<app>`: inlog van Electron-apps (`electron`), hoort bij `app:<cask-token>`.
//! - `sleutels:sleutelhanger`: overige generieke items van de Mac-sleutelhanger.
//! - `sleutels:referenties`: Windows-referentiebeheer.
//! - `wifi`: bekende wifi-netwerken met wachtwoord.
//! - `sleutels:certificaten` (stroom M): certificaten met privésleutel (`certificaten`).
//! - `sleutels:passkeys` (stroom M): waar passkeys en wachtwoorden wonen, met stappen (`wachtwoordbeheer`).

pub mod bladwijzers;
pub mod certificaten;
pub mod chromium;
pub mod dpapi_win;
pub mod electron;
pub mod firefox;
pub mod generiek;
pub mod referenties_win;
pub mod safari;
pub mod sleutelhanger_mac;
pub mod sqlite;
pub mod versleuteling;
pub mod wachtwoordbeheer;
pub mod wifi;

use super::{Hersteller, Verzamelaar};
use crate::model::{Os, Tekst};
use dpapi_win::{Dpapi, EchtDpapi};
use referenties_win::{EchtReferenties, Referenties};
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Wat de verzamelaars en herstellers van dit domein van het systeem gebruiken
/// naast de `Uitvoerder`. Tests geven nagemaakte versies mee.
#[derive(Clone)]
pub struct Diensten {
    pub dpapi: Arc<dyn Dpapi>,
    pub referenties: Arc<dyn Referenties>,
    /// Mac: een andere sleutelhanger dan de standaard (alleen tests en proeven).
    pub sleutelhanger: Option<PathBuf>,
    /// Mac: de kop waarmee Chromium-waarden op het doel geschreven worden. "v10" voor
    /// de gewone profielmap; "v11" alleen als de browser met een eigen
    /// `--user-data-dir` start (zie `versleuteling`).
    pub mac_kop: [u8; 3],
}

impl Default for Diensten {
    fn default() -> Self {
        Diensten { dpapi: Arc::new(EchtDpapi), referenties: Arc::new(EchtReferenties), sleutelhanger: None, mac_kop: *b"v10" }
    }
}

pub fn verzamelaars() -> Vec<Box<dyn Verzamelaar>> {
    verzamelaars_met(&Diensten::default())
}

pub fn herstellers() -> Vec<Box<dyn Hersteller>> {
    herstellers_met(&Diensten::default())
}

pub fn verzamelaars_met(d: &Diensten) -> Vec<Box<dyn Verzamelaar>> {
    vec![
        Box::new(chromium::ChromiumVerzamelaar { d: d.clone() }),
        Box::new(firefox::FirefoxVerzamelaar),
        Box::new(safari::SafariVerzamelaar),
        Box::new(electron::ElectronVerzamelaar { d: d.clone() }),
        Box::new(generiek::SleutelsVerzamelaar { d: d.clone() }),
        Box::new(wifi::WifiVerzamelaar),
        Box::new(certificaten::CertificatenVerzamelaar::echt(d.sleutelhanger.clone())),
        Box::new(wachtwoordbeheer::PasskeysVerzamelaar),
    ]
}

pub fn herstellers_met(d: &Diensten) -> Vec<Box<dyn Hersteller>> {
    vec![
        Box::new(chromium::ChromiumHersteller { d: d.clone() }),
        Box::new(firefox::FirefoxHersteller),
        Box::new(safari::SafariHersteller),
        Box::new(electron::ElectronHersteller { d: d.clone() }),
        Box::new(generiek::SleutelsHersteller { d: d.clone() }),
        Box::new(wifi::WifiHersteller),
        Box::new(certificaten::CertificatenHersteller { sleutelhanger: d.sleutelhanger.clone() }),
        Box::new(wachtwoordbeheer::PasskeysHersteller),
    ]
}

pub(crate) fn t(nl: &str, en: &str) -> Tekst {
    Tekst::new(nl, en)
}

/// Pad onder `thuis` uit delen met schuine strepen, per deel aangeplakt
/// (werkt op beide OS'en).
pub(crate) fn onder(thuis: &Path, rel: &str) -> PathBuf {
    let mut p = thuis.to_path_buf();
    for d in rel.split('/').filter(|d| !d.is_empty()) {
        p.push(d);
    }
    p
}

/// Grootte en aantal bestanden van een map, met filter (relatief pad).
pub(crate) fn meet(map: &Path, filter: &dyn Fn(&Path, &Metadata) -> bool) -> (u64, u64) {
    let (mut bytes, mut n) = (0u64, 0u64);
    let mut it = walkdir::WalkDir::new(map).follow_links(false).min_depth(1).into_iter();
    while let Some(e) = it.next() {
        let Ok(e) = e else { continue };
        let Ok(rel) = e.path().strip_prefix(map) else { continue };
        let Ok(m) = e.path().symlink_metadata() else { continue };
        if !filter(rel, &m) {
            if m.is_dir() {
                it.skip_current_dir();
            }
            continue;
        }
        if m.is_file() {
            bytes += m.len();
            n += 1;
        }
    }
    (bytes, n)
}

/// Een id-deel dat alleen [a-z0-9._-] bevat.
#[allow(dead_code)]
pub(crate) fn slak(s: &str) -> String {
    let mut uit = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
            uit.push(c);
        } else if !uit.ends_with('-') {
            uit.push('-');
        }
    }
    uit.trim_matches('-').to_string()
}

pub(crate) fn meta_str<'a>(meta: &'a serde_json::Value, k: &str) -> Option<&'a str> {
    meta.get(k).and_then(|v| v.as_str())
}

pub(crate) fn bron_os(meta: &serde_json::Value) -> Os {
    match meta_str(meta, "os") {
        Some("windows") => Os::Windows,
        _ => Os::Mac,
    }
}

pub(crate) fn os_str(os: Os) -> &'static str {
    match os {
        Os::Mac => "mac",
        Os::Windows => "windows",
    }
}
