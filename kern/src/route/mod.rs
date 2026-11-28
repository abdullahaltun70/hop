//! Routes: direct, bestand, internet. Van stroom K. Zie SPEC.md 3.2.
//!
//! Alle drie dragen dezelfde bundelstroom (`bundel`). De verzender krijgt een
//! `Write` waar `bundel::BundelSchrijver` in schrijft; de ontvanger een `Read`
//! voor `bundel::pak_uit`.

pub mod bestand;
pub mod direct;
pub mod internet;

use crate::model::Tekst;
use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Een fout met een tekst voor de gebruiker. `werk::als_tekst` haalt hem uit een foutketen.
#[derive(Debug, Clone)]
pub struct Melding(pub Tekst);

impl std::fmt::Display for Melding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.nl)
    }
}
impl std::error::Error for Melding {}

/// Maak een fout met een tekst voor de gebruiker.
pub fn melding(nl: &str, en: &str) -> anyhow::Error {
    anyhow::Error::new(Melding(Tekst::new(nl, en)))
}

pub fn geannuleerd() -> anyhow::Error {
    melding("Gestopt.", "Stopped.")
}

/// Datum en tijd in UTC, als (jaar, maand, dag, uur, minuut, seconde).
pub fn utc(t: SystemTime) -> (i64, u32, u32, u32, u32, u32) {
    let s = t.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let (dagen, rest) = (s.div_euclid(86400), s.rem_euclid(86400));
    // Burgerlijke datum uit dagen sinds 1970 (Howard Hinnant).
    let z = dagen + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let j = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (j, m, d, (rest / 3600) as u32, (rest % 3600 / 60) as u32, (rest % 60) as u32)
}

/// RFC 3339 in UTC ("2026-11-28T12:00:00Z").
pub fn rfc3339(t: SystemTime) -> String {
    let (j, m, d, u, mi, s) = utc(t);
    format!("{j:04}-{m:02}-{d:02}T{u:02}:{mi:02}:{s:02}Z")
}

/// Maak een nieuwe sessiemap onder `wortel`: "20261128-120000-ab12cd".
pub fn nieuwe_sessie(wortel: &Path) -> Result<(String, PathBuf)> {
    let (j, m, d, u, mi, s) = utc(SystemTime::now());
    let r: [u8; 3] = crate::crypto::willekeurig();
    let id = format!("{j:04}{m:02}{d:02}-{u:02}{mi:02}{s:02}-{}", hex::encode(r));
    let map = wortel.join(&id);
    fs::create_dir_all(&map)?;
    Ok((id, map))
}

/// Is een sessie-id veilig als mapnaam (alleen [A-Za-z0-9-])?
pub fn geldige_sessie(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}
