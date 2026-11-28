//! SQLite: consistente kopie terwijl de browser open kan staan (backup-API), en
//! het omzetten van versleutelde kolommen van de ene sleutel naar de andere.

use super::versleuteling::{host_hash, kop_van, BrowserSleutel, Ontsleuteld};
use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Is dit een SQLite-database (kijkt naar de kop)?
pub fn is_sqlite(pad: &Path) -> bool {
    let mut kop = [0u8; 16];
    match fs::File::open(pad) {
        Ok(mut f) => f.read_exact(&mut kop).is_ok() && &kop == b"SQLite format 3\0",
        Err(_) => false,
    }
}

/// Bijbestanden van SQLite die niet mee hoeven als de database via de backup-API gaat.
pub fn is_bijbestand(naam: &str) -> bool {
    naam.ends_with("-journal") || naam.ends_with("-wal") || naam.ends_with("-shm")
}

static TELLER: AtomicU64 = AtomicU64::new(0);

/// Een tijdelijk pad dat weg gaat zodra het uit beeld raakt.
pub struct Tijdelijk(pub PathBuf);

impl Drop for Tijdelijk {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn tijdelijk_pad(naam: &str) -> Tijdelijk {
    let n = TELLER.fetch_add(1, Ordering::Relaxed);
    Tijdelijk(std::env::temp_dir().join(format!("hop-b-{}-{n}-{naam}", std::process::id())))
}

/// Consistente kopie van een database naar `doel` via de SQLite backup-API.
/// Lukt dat niet (bijvoorbeeld een exclusieve vergrendeling op Windows), dan een
/// gewone kopie van het bestand plus een eventueel journaal.
pub fn kopie(bron: &Path, doel: &Path) -> Result<()> {
    let _ = fs::remove_file(doel);
    let via_backup = (|| -> Result<()> {
        let van = Connection::open_with_flags(bron, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        van.busy_timeout(std::time::Duration::from_secs(5))?;
        let mut naar = Connection::open(doel)?;
        {
            let b = rusqlite::backup::Backup::new(&van, &mut naar)?;
            b.run_to_completion(256, std::time::Duration::from_millis(10), None)?;
        }
        // Geen WAL meenemen: alles in het hoofdbestand.
        let _: String = naar.query_row("PRAGMA journal_mode=DELETE", [], |r| r.get(0))?;
        Ok(())
    })();
    if via_backup.is_ok() {
        return Ok(());
    }
    let _ = fs::remove_file(doel);
    fs::copy(bron, doel).with_context(|| format!("{} kopiëren", bron.display()))?;
    Ok(())
}

/// Telling van het omzetten.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Telling {
    /// Omgezet naar de nieuwe sleutel.
    pub omgezet: u64,
    /// App-gebonden (v20): kan niet mee.
    pub gebonden: u64,
    /// Niet te ontsleutelen (verkeerde sleutel, kapot).
    pub kapot: u64,
}

impl Telling {
    pub fn plus(&mut self, o: Telling) {
        self.omgezet += o.omgezet;
        self.gebonden += o.gebonden;
        self.kapot += o.kapot;
    }
}

/// Bekende versleutelde kolommen per Chromium-database (tabel, kolom).
pub const VERSLEUTELD: &[(&str, &str)] = &[
    ("cookies", "encrypted_value"),
    ("logins", "password_value"),
    ("credit_cards", "card_number_encrypted"),
    ("token_service", "encrypted_token"),
    ("local_ibans", "value_encrypted"),
];

fn heeft_kolom(c: &Connection, tabel: &str, kolom: &str) -> bool {
    let sql = format!("SELECT 1 FROM pragma_table_info('{tabel}') WHERE name = ?1");
    c.query_row(&sql, [kolom], |_| Ok(())).is_ok()
}

/// Versie van een cookiedatabase (`meta.version`), of 0.
pub fn meta_versie(c: &Connection) -> i64 {
    c.query_row("SELECT value FROM meta WHERE key = 'version'", [], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0)
}

/// Zet alle versleutelde waarden in `db` om van `van` naar `naar`, met kop `kop`.
/// Cookies die niet mee kunnen worden weggehaald (de site vraagt dan opnieuw
/// inloggen); andere velden worden leeggemaakt.
pub fn zet_om(db: &Path, van: &BrowserSleutel, naar: &BrowserSleutel, kop: &[u8; 3]) -> Result<Telling> {
    let mut c = Connection::open(db)?;
    let mut totaal = Telling::default();
    let tx = c.transaction()?;
    for (tabel, kolom) in VERSLEUTELD {
        if !heeft_kolom(&tx, tabel, kolom) {
            continue;
        }
        let is_cookie = *tabel == "cookies";
        let rijen: Vec<(i64, Vec<u8>)> = {
            let mut st = tx.prepare(&format!("SELECT rowid, {kolom} FROM {tabel}"))?;
            let it = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default())))?;
            it.filter_map(|x| x.ok()).collect()
        };
        for (rowid, waarde) in rijen {
            let nieuw = match van.ontsleutel(&waarde) {
                Ontsleuteld::Leeg => continue,
                // Een eventueel hostvoorvoegsel blijft staan: zelfde database, zelfde versie.
                Ontsleuteld::Plat(p) => Some(naar.versleutel(&p, kop)?),
                Ontsleuteld::AppGebonden => {
                    totaal.gebonden += 1;
                    None
                }
                Ontsleuteld::Fout => {
                    totaal.kapot += 1;
                    None
                }
            };
            match nieuw {
                Some(n) => {
                    tx.execute(&format!("UPDATE {tabel} SET {kolom} = ?1 WHERE rowid = ?2"), rusqlite::params![n, rowid])?;
                    totaal.omgezet += 1;
                }
                None if is_cookie => {
                    tx.execute(&format!("DELETE FROM {tabel} WHERE rowid = ?1"), [rowid])?;
                }
                None => {
                    tx.execute(&format!("UPDATE {tabel} SET {kolom} = x'' WHERE rowid = ?1"), [rowid])?;
                }
            }
        }
    }
    tx.commit()?;
    Ok(totaal)
}

/// Telt wat met `sleutel` te ontsleutelen is (voor het verslag en voor tests).
pub fn tel(db: &Path, sleutel: &BrowserSleutel) -> Result<Telling> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut t = Telling::default();
    for (tabel, kolom) in VERSLEUTELD {
        if !heeft_kolom(&c, tabel, kolom) {
            continue;
        }
        let mut st = c.prepare(&format!("SELECT {kolom} FROM {tabel}"))?;
        let it = st.query_map([], |r| r.get::<_, Option<Vec<u8>>>(0))?;
        for w in it.flatten() {
            match sleutel.ontsleutel(&w.unwrap_or_default()) {
                Ontsleuteld::Plat(_) => t.omgezet += 1,
                Ontsleuteld::AppGebonden => t.gebonden += 1,
                Ontsleuteld::Fout => t.kapot += 1,
                Ontsleuteld::Leeg => {}
            }
        }
    }
    Ok(t)
}

/// Windows-bron: oude waarden zonder kop (rauwe DPAPI-blobs, van voor Chrome 80)
/// kunnen alleen op de bron open. Zet ze daar om naar "v10" met de Local State-sleutel.
pub fn normaliseer_dpapi(db: &Path, sleutel: &BrowserSleutel, dpapi: &dyn super::dpapi_win::Dpapi) -> Result<u64> {
    let mut c = Connection::open(db)?;
    let tx = c.transaction()?;
    let mut n = 0;
    for (tabel, kolom) in VERSLEUTELD {
        if !heeft_kolom(&tx, tabel, kolom) {
            continue;
        }
        let rijen: Vec<(i64, Vec<u8>)> = {
            let mut st = tx.prepare(&format!("SELECT rowid, {kolom} FROM {tabel}"))?;
            let it = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<Vec<u8>>>(1)?.unwrap_or_default())))?;
            it.filter_map(|x| x.ok()).collect()
        };
        for (rowid, w) in rijen {
            if w.is_empty() || kop_van(&w).is_some() {
                continue;
            }
            if let Ok(plat) = dpapi.ontgrendelen(&w) {
                let nieuw = sleutel.versleutel(&plat, b"v10")?;
                tx.execute(&format!("UPDATE {tabel} SET {kolom} = ?1 WHERE rowid = ?2"), rusqlite::params![nieuw, rowid])?;
                n += 1;
            }
        }
    }
    tx.commit()?;
    Ok(n)
}

/// Voor tests en de proef: één cookie leesbaar terughalen (zonder hostvoorvoegsel).
pub fn lees_cookie(db: &Path, sleutel: &BrowserSleutel, naam: &str) -> Result<Option<String>> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let hash = meta_versie(&c) >= 24;
    let r: Option<(Vec<u8>, String)> = c
        .query_row("SELECT encrypted_value, host_key FROM cookies WHERE name = ?1", [naam], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok();
    let Some((w, host)) = r else { return Ok(None) };
    match sleutel.ontsleutel(&w) {
        Ontsleuteld::Plat(p) => {
            let p = if hash && p.len() >= 32 && p[..32] == host_hash(&host) { p[32..].to_vec() } else { p };
            Ok(Some(String::from_utf8_lossy(&p).into_owned()))
        }
        _ => Ok(None),
    }
}

/// De kop ("v10", "v11", "v20") van de eerste versleutelde cookie, als die er is.
pub fn eerste_kop(db: &Path) -> Option<[u8; 3]> {
    let c = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    let w: Vec<u8> = c.query_row("SELECT encrypted_value FROM cookies WHERE length(encrypted_value) > 3 LIMIT 1", [], |r| r.get(0)).ok()?;
    kop_van(&w)
}
