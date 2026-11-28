//! Persoonlijke mappen: Bureaublad, Documenten, Downloads, Afbeeldingen, Muziek, Films of
//! Video's en de andere zichtbare mappen in de thuismap. Plus de bibliotheek van Apple Foto's.
//!
//! Bestanden die alleen in de cloud staan worden NOOIT gelezen (dat downloadt ze): we
//! herkennen ze aan de vlag uit `lstat` (zie `wolk.rs`), tellen ze en melden ze.

use super::gemeen::{aantal, deels, grootte_tekst, inhoud, niet, onderdeel, samen};
use super::instellingen::niet_over;
use super::wolk::{EchteWolk, Wolk};
use crate::herstel::Herstel;
use crate::model::{Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Tekst, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::Result;
use serde_json::json;
use std::cell::Cell;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Mappen in de thuismap die nooit meegaan.
const MAC_WEG: &[&str] = &["Library", "Applications", "Public"];
const WIN_WEG: &[&str] = &[
    "AppData", "Application Data", "Local Settings", "My Documents", "NetHood", "PrintHood", "Recent", "SendTo", "Start Menu",
    "Templates", "Cookies", "Links", "Searches", "Favorites", "Contacts", "3D Objects", "IntelGraphicsProfiles", "MicrosoftEdgeBackups",
];
/// Mappen die de cloud zelf bijhoudt: alleen melden, niet meenemen.
const WOLK_MAPPEN: &[&str] = &["OneDrive", "iCloud Drive"];
/// Mappen van andere clouddiensten: wel te kiezen, maar staan standaard uit.
const ANDERE_WOLK: &[&str] = &["Dropbox", "Google Drive", "Box", "Creative Cloud Files", "pCloud Drive", "MEGA"];
/// Wegwerpbestanden van de systemen zelf.
const RUIS: &[&str] = &[".DS_Store", "Thumbs.db", "desktop.ini", ".localized", "Icon\r"];

pub struct BestandenVerzamelaar {
    pub wolk: Arc<dyn Wolk>,
}

impl Default for BestandenVerzamelaar {
    fn default() -> Self {
        BestandenVerzamelaar { wolk: Arc::new(EchteWolk) }
    }
}

impl BestandenVerzamelaar {
    pub fn met_wolk(wolk: Arc<dyn Wolk>) -> Self {
        BestandenVerzamelaar { wolk }
    }
}

pub fn wolk_naam(os: Os) -> &'static str {
    match os {
        Os::Mac => "iCloud",
        Os::Windows => "OneDrive",
    }
}

/// Bekende mapnamen in beide talen.
pub fn map_naam(map: &str) -> Tekst {
    match map {
        "Desktop" => Tekst::new("Bureaublad", "Desktop"),
        "Documents" => Tekst::new("Documenten", "Documents"),
        "Downloads" => Tekst::new("Downloads", "Downloads"),
        "Pictures" => Tekst::new("Afbeeldingen", "Pictures"),
        "Music" => Tekst::new("Muziek", "Music"),
        "Movies" => Tekst::new("Films", "Movies"),
        "Videos" => Tekst::new("Video's", "Videos"),
        m => Tekst::new(m, m),
    }
}

/// Naam van de map op het doel: Films en Video's horen bij elkaar.
pub fn doel_map(map: &str, doel: Os) -> String {
    match (map, doel) {
        ("Movies", Os::Windows) => "Videos".into(),
        ("Videos", Os::Mac) => "Movies".into(),
        (m, _) => m.into(),
    }
}

fn veilige_id(naam: &str) -> String {
    naam.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' }).collect()
}

#[allow(unused_variables)]
fn verborgen(meta: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x2 != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn is_ruis(rel: &Path) -> bool {
    rel.file_name().is_some_and(|n| RUIS.iter().any(|r| n == std::ffi::OsStr::new(r)))
}

fn is_fotobib(rel: &Path) -> bool {
    rel.components().count() == 1 && rel.extension().is_some_and(|e| e == "photoslibrary")
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Telling {
    pub bytes: u64,
    pub bestanden: u64,
    pub wolk: u64,
}

/// Tel een map zonder iets te openen. Cloudmappen worden niet ingelopen.
/// De submappen van het eerste niveau worden over meerdere draden verdeeld:
/// één grote map (180 GB, een miljoen bestanden) kostte anders 25 seconden.
pub fn tel(map: &Path, wolk: &dyn Wolk, zonder_fotobib: bool) -> Telling {
    let Ok(rd) = std::fs::read_dir(map) else { return Telling::default() };
    let mut t = Telling::default();
    let mut submappen = vec![];
    for e in rd.flatten() {
        let p = e.path();
        let Ok(m) = p.symlink_metadata() else { continue };
        let rel = p.strip_prefix(map).unwrap_or(&p).to_path_buf();
        if wolk.alleen_in_wolk(&p, &m) {
            t.wolk += 1;
            continue;
        }
        if m.is_dir() {
            if zonder_fotobib && is_fotobib(&rel) {
                continue;
            }
            submappen.push(p);
        } else if m.is_file() && !is_ruis(&rel) {
            t.bytes += m.len();
            t.bestanden += 1;
        }
    }
    if submappen.is_empty() {
        return t;
    }
    let draden = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(2, 12);
    let volgende = std::sync::atomic::AtomicUsize::new(0);
    let delen: Vec<Telling> = std::thread::scope(|s| {
        let h: Vec<_> = (0..draden.min(submappen.len()))
            .map(|_| {
                s.spawn(|| {
                    let mut d = Telling::default();
                    loop {
                        let i = volgende.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(sub) = submappen.get(i) else { break };
                        let x = tel_reeks(sub, wolk);
                        d.bytes += x.bytes;
                        d.bestanden += x.bestanden;
                        d.wolk += x.wolk;
                    }
                    d
                })
            })
            .collect();
        h.into_iter().map(|x| x.join().unwrap_or_default()).collect()
    });
    for d in delen {
        t.bytes += d.bytes;
        t.bestanden += d.bestanden;
        t.wolk += d.wolk;
    }
    t
}

/// Tel één submap, als geheel (inclusief de map zelf niet).
fn tel_reeks(map: &Path, wolk: &dyn Wolk) -> Telling {
    let mut t = Telling::default();
    let mut it = walkdir::WalkDir::new(map).follow_links(false).min_depth(1).into_iter();
    while let Some(e) = it.next() {
        let Ok(e) = e else { continue };
        let Ok(m) = e.path().symlink_metadata() else { continue };
        let rel = e.path().strip_prefix(map).unwrap_or(e.path());
        if wolk.alleen_in_wolk(e.path(), &m) {
            if m.is_dir() {
                it.skip_current_dir();
            }
            t.wolk += 1;
            continue;
        }
        if m.is_file() && !is_ruis(rel) {
            t.bytes += m.len();
            t.bestanden += 1;
        }
    }
    t
}

fn uitleg(t: Telling, os: Os) -> Tekst {
    let mut u = samen(aantal(t.bestanden, ("bestand", "bestanden"), ("file", "files")), grootte_tekst(t.bytes));
    if t.wolk > 0 {
        let w = wolk_naam(os);
        let (nl, en) = super::gemeen::getal(t.wolk);
        u = samen(u, Tekst::new(format!("{nl} alleen in {w}, die blijven daar"), format!("{en} only in {w}, they stay there")));
    }
    u
}

impl Verzamelaar for BestandenVerzamelaar {
    fn naam(&self) -> &'static str {
        "bestanden"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let os = omg.apparaat.os;
        let weg = if os == Os::Mac { MAC_WEG } else { WIN_WEG };
        let mut mappen: Vec<String> = vec![];
        let mut info: Vec<Onderdeel> = vec![];
        if let Ok(rd) = fs::read_dir(&omg.thuis) {
            for e in rd.flatten() {
                let naam = e.file_name().to_string_lossy().into_owned();
                let Ok(m) = e.path().symlink_metadata() else { continue };
                if !m.is_dir() || naam.starts_with('.') || verborgen(&m) || weg.iter().any(|w| w.eq_ignore_ascii_case(&naam)) {
                    continue;
                }
                if WOLK_MAPPEN.iter().any(|w| naam.starts_with(w)) {
                    let mut o = onderdeel(&format!("bestanden:{}", veilige_id(&naam)), Soort::Bestanden, Tekst::new(naam.clone(), naam.clone()));
                    o.standaard_aan = false;
                    let t = Tekst::new(format!("Staat al in de cloud; log op je nieuwe apparaat in bij {naam}."), format!("Already in the cloud; sign in to {naam} on your new device."));
                    o.uitleg = Some(t.clone());
                    o.naar_mac = crate::model::Dekking::Niet(t.clone());
                    o.naar_windows = crate::model::Dekking::Niet(t);
                    o.meta = json!({ "info": true });
                    info.push(o);
                    continue;
                }
                mappen.push(naam);
            }
        }
        mappen.sort();
        // Tellen per map, tegelijk.
        let tellingen: Vec<Telling> = std::thread::scope(|s| {
            let h: Vec<_> = mappen.iter().map(|m| {
                let p = omg.thuis.join(m);
                let w = self.wolk.clone();
                let fotos = os == Os::Mac && m == "Pictures";
                s.spawn(move || tel(&p, w.as_ref(), fotos))
            }).collect();
            h.into_iter().map(|x| x.join().unwrap_or_default()).collect()
        });
        let mut uit = vec![];
        for (m, t) in mappen.iter().zip(tellingen) {
            if t.bestanden == 0 && t.wolk == 0 {
                continue;
            }
            let mut o = onderdeel(&format!("bestanden:{}", veilige_id(m)), Soort::Bestanden, map_naam(m));
            o.grootte = t.bytes;
            o.aantal = Some(t.bestanden);
            o.uitleg = Some(uitleg(t, os));
            o.standaard_aan = !ANDERE_WOLK.iter().any(|w| m.starts_with(w));
            if !o.standaard_aan {
                o.uitleg = Some(samen(Tekst::new("Wordt al door de cloud bewaard", "Already kept by the cloud"), o.uitleg.clone().unwrap_or_default()));
            }
            o.meta = json!({ "map": m });
            uit.push(o);
        }
        // Foto's-bibliotheek (Mac).
        if os == Os::Mac {
            if let Ok(rd) = fs::read_dir(omg.thuis.join("Pictures")) {
                let mut libs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.extension().is_some_and(|e| e == "photoslibrary")).collect();
                libs.sort();
                for (i, lib) in libs.iter().enumerate() {
                    let t = tel(lib, self.wolk.as_ref(), false);
                    let id = if i == 0 { "bestanden:fotobibliotheek".to_string() } else { format!("bestanden:fotobibliotheek-{}", i + 1) };
                    let naam = lib.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let mut o = onderdeel(&id, Soort::Bestanden, Tekst::new(format!("Foto's: {naam}"), format!("Photos: {naam}")));
                    o.grootte = t.bytes;
                    o.aantal = Some(t.bestanden);
                    o.uitleg = Some(samen(grootte_tekst(t.bytes), Tekst::new("Met iCloud-foto's komen ze ook vanzelf", "With iCloud Photos they also come by themselves")));
                    o.naar_windows = deels("Alleen de originele foto's en video's; albums en bewerkingen niet.", "Only the original photos and videos; not albums or edits.");
                    o.sluit_eerst = vec!["Photos".into()];
                    o.meta = json!({ "pad": format!("Pictures/{}", lib.file_name().unwrap_or_default().to_string_lossy()) });
                    uit.push(o);
                }
            }
            let icloud = omg.thuis.join("Library/Mobile Documents/com~apple~CloudDocs");
            if icloud.is_dir() {
                let mut o = onderdeel("bestanden:icloud-drive", Soort::Bestanden, Tekst::new("iCloud Drive", "iCloud Drive"));
                o.standaard_aan = false;
                o.uitleg = Some(Tekst::new("Staat al in iCloud; log in met je Apple-account.", "Already in iCloud; sign in with your Apple Account."));
                o.naar_mac = niet("Staat al in iCloud; log op je nieuwe Mac in met je Apple-account.", "Already in iCloud; sign in with your Apple Account on your new Mac.");
                o.naar_windows = niet("Staat al in iCloud; installeer iCloud voor Windows en log in.", "Already in iCloud; install iCloud for Windows and sign in.");
                o.meta = json!({ "info": true });
                info.push(o);
            }
        }
        uit.extend(info);
        Ok(uit)
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let os = omg.apparaat.os;
        if o.meta.get("info").and_then(|v| v.as_bool()) == Some(true) {
            let reden = o.uitleg.clone().unwrap_or_default();
            return Ok(inhoud(o, "bestanden.info", 0, json!({ "reden": reden })));
        }
        let wolk = Cell::new(0u64);
        let w = self.wolk.clone();
        if let Some(pad) = o.meta.get("pad").and_then(|v| v.as_str()) {
            let bron = super::gemeen::onder(&omg.thuis, pad);
            let n = pak.map("bibliotheek", &bron, &|rel, m| {
                if w.alleen_in_wolk(&bron.join(rel), m) {
                    wolk.set(wolk.get() + 1);
                    return false;
                }
                true
            })?;
            let naam = bron.file_name().unwrap_or_default().to_string_lossy().into_owned();
            return Ok(inhoud(o, "bestanden.foto", n, json!({ "naam": naam, "wolk": wolk.get() })));
        }
        let map = o.meta.get("map").and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let bron = omg.thuis.join(&map);
        let fotos = os == Os::Mac && map == "Pictures";
        let n = pak.map("inhoud", &bron, &|rel, m| {
            if is_ruis(rel) || (fotos && is_fotobib(rel)) {
                return false;
            }
            if w.alleen_in_wolk(&bron.join(rel), m) {
                wolk.set(wolk.get() + 1);
                return false;
            }
            true
        })?;
        Ok(inhoud(o, "bestanden.map", n, json!({ "map": map, "wolk": wolk.get(), "wolk_naam": wolk_naam(os) })))
    }
}

/// Tekens die Windows niet toestaat in een naam, of gereserveerde namen.
pub fn windows_naam(naam: &str) -> Option<String> {
    let mut s: String = naam.chars().map(|c| if c < ' ' || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let kaal = s.trim_end_matches(['.', ' ']).to_string();
    if kaal.len() != s.len() {
        s = kaal + "_";
    }
    let stam = s.split('.').next().unwrap_or_default().to_uppercase();
    let gereserveerd = matches!(stam.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stam.starts_with("COM") || stam.starts_with("LPT")) && stam.len() == 4 && stam.as_bytes()[3].is_ascii_digit());
    if gereserveerd {
        s.insert(0, '_');
    }
    (s != naam).then_some(s)
}

/// Hernoem in de ontvangen map alles wat op Windows niet mag. Geeft het aantal.
pub fn maak_veilig_voor_windows(map: &Path) -> u64 {
    let mut n = 0;
    for e in walkdir::WalkDir::new(map).min_depth(1).contents_first(true).into_iter().flatten() {
        let naam = e.file_name().to_string_lossy().into_owned();
        if let Some(nieuw) = windows_naam(&naam) {
            let ouder = e.path().parent().unwrap_or(map);
            let mut doel = ouder.join(&nieuw);
            let mut i = 2;
            while doel.symlink_metadata().is_ok() {
                doel = ouder.join(format!("{nieuw} ({i})"));
                i += 1;
            }
            if fs::rename(e.path(), &doel).is_ok() {
                n += 1;
            }
        }
    }
    n
}

pub struct BestandenHersteller;

impl Hersteller for BestandenHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["bestanden.map", "bestanden.foto", "bestanden.info"]
    }

    fn sluit_eerst(&self, inh: &OnderdeelInhoud) -> Vec<String> {
        if inh.code == "bestanden.foto" {
            vec!["Photos".into()]
        } else {
            vec![]
        }
    }

    fn neerzetten(&self, inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let mut u = Uitkomst::gelukt(&inh.id);
        let wolk = inh.meta.get("wolk").and_then(|v| v.as_u64()).unwrap_or(0);
        match inh.code.as_str() {
            "bestanden.info" => {
                let reden: Tekst = inh.meta.get("reden").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
                return Ok(niet_over(inh, crate::model::Dekking::Niet(reden)));
            }
            "bestanden.map" => {
                let naam = inh.meta.get("map").and_then(|v| v.as_str()).unwrap_or_default();
                if naam.is_empty() {
                    anyhow::bail!("geen mapnaam in de bundel");
                }
                let doel = h.thuis.join(doel_map(naam, h.doel.os));
                let bron = map.join("inhoud");
                if !bron.is_dir() {
                    fs::create_dir_all(&bron)?;
                }
                if h.doel.os == Os::Windows && h.bron.os == Os::Mac {
                    let n = maak_veilig_voor_windows(&bron);
                    if n > 0 {
                        u.regels.push(aantal(n, ("naam aangepast omdat Windows die tekens niet toestaat", "namen aangepast omdat Windows die tekens niet toestaat"), ("name changed because Windows does not allow those characters", "names changed because Windows does not allow those characters")));
                    }
                }
                let (gezet, zelfde) = h.voeg_samen(&bron, &doel)?;
                u.regels.insert(0, aantal(gezet, ("bestand neergezet", "bestanden neergezet"), ("file copied", "files copied")));
                if zelfde > 0 {
                    u.regels.push(aantal(zelfde, ("bestand stond er al", "bestanden stonden er al"), ("file was already there", "files were already there")));
                }
            }
            "bestanden.foto" => {
                let naam = inh.meta.get("naam").and_then(|v| v.as_str()).unwrap_or("Photos Library.photoslibrary").to_string();
                let bron = map.join("bibliotheek");
                match h.doel.os {
                    Os::Mac => {
                        let fotos = h.thuis.join("Pictures");
                        let mut doel = fotos.join(&naam);
                        let mut ander = false;
                        if doel.symlink_metadata().is_ok() {
                            // Nooit samenvoegen met een bestaande bibliotheek: ernaast zetten.
                            ander = true;
                            let stam = Path::new(&naam).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                            let mut i = 1;
                            loop {
                                let n = if i == 1 { format!("{stam} (van {}).photoslibrary", h.bron.naam) } else { format!("{stam} (van {}) {i}.photoslibrary", h.bron.naam) };
                                doel = fotos.join(n);
                                if doel.symlink_metadata().is_err() {
                                    break;
                                }
                                i += 1;
                            }
                        }
                        h.plaats(&bron, &doel)?;
                        let dnaam = doel.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        u.regels.push(Tekst::new(format!("Foto's-bibliotheek neergezet: {dnaam}"), format!("Photos library copied: {dnaam}")));
                        if ander {
                            u.handmatig.push(Stap {
                                tekst: Tekst::new(
                                    format!("Houd de Option-toets ingedrukt terwijl je Foto's opent en kies {dnaam}."),
                                    format!("Hold the Option key while you open Photos and choose {dnaam}."),
                                ),
                                open: None,
                                knop: None,
                            });
                        }
                    }
                    Os::Windows => {
                        let originelen = ["originals", "Masters"].iter().map(|m| bron.join(m)).find(|p| p.is_dir());
                        let Some(orig) = originelen else {
                            return Ok(niet_over(inh, niet("Geen originele foto's gevonden in de bibliotheek.", "No original photos found in the library.")));
                        };
                        let doel = h.thuis.join("Pictures").join("Apple Foto's");
                        let (gezet, _) = h.voeg_samen(&orig, &doel)?;
                        u.status = Status::Deels;
                        u.regels.push(aantal(gezet, ("foto of video neergezet in Afbeeldingen\\Apple Foto's", "foto's en video's neergezet in Afbeeldingen\\Apple Foto's"), ("photo or video copied to Pictures\\Apple Foto's", "photos and videos copied to Pictures\\Apple Foto's")));
                        u.regels.push(Tekst::new("Albums en bewerkingen komen niet mee", "Albums and edits are not included"));
                    }
                }
            }
            c => anyhow::bail!("onbekende code {c}"),
        }
        if wolk > 0 {
            let w = inh.meta.get("wolk_naam").and_then(|v| v.as_str()).unwrap_or("de cloud");
            let (nl, en) = super::gemeen::getal(wolk);
            u.regels.push(Tekst::new(
                format!("{nl} staan alleen in {w} en zijn niet gedownload; ze komen vanzelf als je daar inlogt"),
                format!("{en} are only in {w} and were not downloaded; they appear when you sign in there"),
            ));
        }
        Ok(u)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_namen() {
        assert_eq!(windows_naam("a:b?.txt").as_deref(), Some("a_b_.txt"));
        assert_eq!(windows_naam("CON.txt").as_deref(), Some("_CON.txt"));
        assert_eq!(windows_naam("eind. ").as_deref(), Some("eind_"));
        assert_eq!(windows_naam("gewoon.txt"), None);
        assert_eq!(windows_naam("COM10"), None);
    }

    #[test]
    fn films_en_videos() {
        assert_eq!(doel_map("Movies", Os::Windows), "Videos");
        assert_eq!(doel_map("Videos", Os::Mac), "Movies");
        assert_eq!(doel_map("Documents", Os::Windows), "Documents");
    }
}
