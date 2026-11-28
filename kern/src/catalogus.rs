//! App-catalogus: welke app is welke, en waar haal je hem officieel vandaan.
//! Van stroom C. De gegevens staan in `kern/data/catalogus.json` (gegenereerd door
//! `catalogus/`), worden meegebakken en kunnen ververst worden van
//! https://verhuis.aaltun.nl/catalogus.json. Zie SPEC.md, sectie Catalogus.

use serde::{Deserialize, Serialize};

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
pub fn zoek_mac(_bundel_id: Option<&str>, _app_bestand: &str) -> Option<&'static CatalogusApp> {
    None
}

/// Zoek een Windows-app op winget-id (eerst) of weergavenaam.
pub fn zoek_windows(_winget_id: Option<&str>, _weergavenaam: &str) -> Option<&'static CatalogusApp> {
    None
}

/// Op vaste sleutel.
pub fn op_sleutel(_sleutel: &str) -> Option<&'static CatalogusApp> {
    None
}
