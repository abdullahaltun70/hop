//! Inpakken: de kant van het oude apparaat.
//!
//! Een verzamelaar krijgt per onderdeel een `Inpakker` die al op de map van dat
//! onderdeel staat ("onderdelen/<veilige id>/"). Paden die je meegeeft zijn dus
//! relatief binnen die map, met gewone schuine strepen ("Default/Bookmarks").
//!
//! `MapInpakker` schrijft naar een gewone map. Die gebruik je in tests: inpakken
//! naar een map is precies wat de ontvanger na het uitpakken ziet (staging).
//! De echte versie (stream, versleuteld) bouwt stroom K in `bundel.rs`.

use anyhow::{bail, Context, Result};
use std::fs::{self, Metadata};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub trait Inpakker {
    /// Eén bestand meenemen.
    fn bestand(&mut self, doel: &str, bron: &Path) -> Result<()>;
    /// Een map recursief meenemen. `filter` krijgt het pad relatief aan `bron`
    /// en geeft true om mee te nemen (voor een map: true = erin afdalen).
    /// Symbolische koppelingen worden als koppeling meegenomen, niet gevolgd.
    /// Geeft het aantal meegenomen bytes terug.
    fn map(&mut self, doel: &str, bron: &Path, filter: &dyn Fn(&Path, &Metadata) -> bool) -> Result<u64>;
    /// Bytes uit het geheugen (json, geheimen). Geheimen nooit loggen.
    fn gegevens(&mut self, doel: &str, data: &[u8]) -> Result<()>;
    /// Moet het werk stoppen?
    fn geannuleerd(&self) -> bool;
    /// Meld voortgang in bytes binnen dit onderdeel (optioneel).
    fn gedaan(&mut self, _bytes: u64) {}
}

/// Controleert een relatief bundelpad: geen "..", geen absoluut pad, geen lege delen.
pub fn veilig_relatief(doel: &str) -> Result<PathBuf> {
    let p = Path::new(doel);
    let mut uit = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Normal(d) => uit.push(d),
            Component::CurDir => {}
            _ => bail!("ongeldig pad in bundel: {doel}"),
        }
    }
    if uit.as_os_str().is_empty() {
        bail!("leeg pad in bundel");
    }
    Ok(uit)
}

/// Standaardfilter voor app- en browsermappen: laat caches en wegwerpbestanden weg.
/// Gebruik hem in je eigen filter: `|p, m| standaard_filter(p, m) && ...`.
pub fn standaard_filter(rel: &Path, _meta: &Metadata) -> bool {
    const WEG: &[&str] = &[
        "Cache", "Caches", "cache", "Code Cache", "GPUCache", "GrShaderCache", "ShaderCache",
        "DawnCache", "DawnGraphiteCache", "DawnWebGPUCache", "CacheStorage", "ScriptCache",
        "Crashpad", "Crash Reports", "crashes", "logs", "Logs", "blob_storage", "component_crx_cache",
        "optimization_guide_model_store", "Safe Browsing", "SingletonLock", "SingletonSocket",
        "SingletonCookie", "LOCK", "lockfile", ".DS_Store", "Thumbs.db", "desktop.ini",
        "parent.lock", ".parentlock", "Temp", "tmp",
    ];
    rel.components().all(|c| match c {
        Component::Normal(d) => !WEG.iter().any(|w| d == std::ffi::OsStr::new(w)),
        _ => true,
    })
}

/// Schrijft naar een gewone map. Voor tests en als referentie.
pub struct MapInpakker {
    pub wortel: PathBuf,
    pub stop: Arc<AtomicBool>,
}

impl MapInpakker {
    pub fn new(wortel: impl Into<PathBuf>) -> MapInpakker {
        MapInpakker { wortel: wortel.into(), stop: Arc::new(AtomicBool::new(false)) }
    }
}

impl Inpakker for MapInpakker {
    fn bestand(&mut self, doel: &str, bron: &Path) -> Result<()> {
        let pad = self.wortel.join(veilig_relatief(doel)?);
        if let Some(ouder) = pad.parent() {
            fs::create_dir_all(ouder)?;
        }
        fs::copy(bron, &pad).with_context(|| format!("{} kopiëren", bron.display()))?;
        Ok(())
    }

    fn map(&mut self, doel: &str, bron: &Path, filter: &dyn Fn(&Path, &Metadata) -> bool) -> Result<u64> {
        let basis = self.wortel.join(veilig_relatief(doel)?);
        fs::create_dir_all(&basis)?;
        let mut totaal = 0u64;
        let mut it = walkdir::WalkDir::new(bron).follow_links(false).min_depth(1).into_iter();
        while let Some(e) = it.next() {
            let e = match e {
                Ok(e) => e,
                Err(_) => continue, // onleesbaar: overslaan, niet afbreken
            };
            let rel = e.path().strip_prefix(bron)?.to_path_buf();
            let meta = match e.path().symlink_metadata() {
                Ok(m) => m,
                Err(_) => continue,
            };
            if !filter(&rel, &meta) {
                if meta.is_dir() {
                    it.skip_current_dir();
                }
                continue;
            }
            let pad = basis.join(&rel);
            if meta.file_type().is_symlink() {
                if let Ok(naar) = fs::read_link(e.path()) {
                    if let Some(o) = pad.parent() {
                        fs::create_dir_all(o)?;
                    }
                    #[cfg(unix)]
                    let _ = std::os::unix::fs::symlink(&naar, &pad);
                    #[cfg(windows)]
                    let _ = naar;
                }
            } else if meta.is_dir() {
                fs::create_dir_all(&pad)?;
            } else if meta.is_file() {
                if let Some(o) = pad.parent() {
                    fs::create_dir_all(o)?;
                }
                if fs::copy(e.path(), &pad).is_ok() {
                    totaal += meta.len();
                }
            }
        }
        Ok(totaal)
    }

    fn gegevens(&mut self, doel: &str, data: &[u8]) -> Result<()> {
        let pad = self.wortel.join(veilig_relatief(doel)?);
        if let Some(ouder) = pad.parent() {
            fs::create_dir_all(ouder)?;
        }
        fs::write(pad, data)?;
        Ok(())
    }

    fn geannuleerd(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}
