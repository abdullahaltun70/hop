//! Bundelformaat: een versleutelde stroom van bestanden. Van stroom K. Zie SPEC.md 3.3.
//!
//! Binnen de versleutelde frames (`crypto`) zit een tar-stroom:
//! 1. `plan.json` (`Plan`: de gekozen onderdelen met verwachte grootte, voor de voortgang);
//! 2. per onderdeel de bestanden onder `onderdelen/<veilige id>/` (`onderdeel_map`);
//! 3. als laatste `manifest.json` (`model::Manifest`).
//!
//! `BundelSchrijver` is de `pak::Inpakker` voor de echte stroom. `pak_uit` pakt een
//! stroom uit naar de ontvangen map met strenge padcontrole. `compleet_in` geeft
//! de bestanden die al compleet binnen zijn (om te hervatten).

use crate::herstel::Melder;
use crate::model::{Apparaat, Manifest, Onderdeel, Voortgang, BUNDEL_VERSIE};
use crate::pak::{veilig_relatief, Inpakker};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File, Metadata};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Map van een onderdeel in de bundel: "onderdelen/<veilige id>".
/// Vervangt elk teken buiten [A-Za-z0-9._-] door '_' (dus ':' wordt '_').
pub fn onderdeel_map(id: &str) -> String {
    let veilig: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    format!("onderdelen/{veilig}")
}

pub const PLAN: &str = "plan.json";
pub const MANIFEST: &str = "manifest.json";
/// Achtervoegsel van een bestand dat nog niet compleet binnen is.
const DEEL: &str = ".verhuisdeel";

/// Staat als `plan.json` vooraan in de bundel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    pub versie: u32,
    pub bron: Apparaat,
    /// De gekozen onderdelen, zonder `meta`.
    pub onderdelen: Vec<Onderdeel>,
    /// Som van de geschatte groottes.
    pub totaal: u64,
}

impl Plan {
    pub fn new(bron: Apparaat, onderdelen: &[Onderdeel]) -> Plan {
        let onderdelen: Vec<Onderdeel> = onderdelen
            .iter()
            .map(|o| {
                let mut o = o.clone();
                o.meta = serde_json::Value::Null;
                o
            })
            .collect();
        let totaal = onderdelen.iter().map(|o| o.grootte).sum();
        Plan { versie: BUNDEL_VERSIE, bron, onderdelen, totaal }
    }
}

/// Een bestand dat de ontvanger al compleet heeft: pad in de bundel, grootte,
/// wijzigingstijd (seconden). De verzender slaat zulke bestanden over.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Compleet {
    pub pad: String,
    pub grootte: u64,
    pub mtijd: u64,
}

fn mtijd_van(m: &Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

fn nu() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Voortgang en tellers van de schrijver (los van het tar-deel, voor gescheiden lenen).
struct Tel {
    melder: Option<Melder>,
    fase: String,
    onderdeel: Option<String>,
    geschreven: u64,
    overgeslagen: u64,
    totaal: u64,
    laatst_gemeld: u64,
}

impl Tel {
    fn meld(&mut self, extra: u64) {
        self.geschreven += extra;
        let gedaan = self.geschreven + self.overgeslagen;
        if gedaan.saturating_sub(self.laatst_gemeld) >= 4 << 20 || self.laatst_gemeld == 0 {
            self.laatst_gemeld = gedaan.max(1);
            if let Some(m) = &self.melder {
                m(Voortgang {
                    fase: self.fase.clone(),
                    onderdeel: self.onderdeel.clone(),
                    tekst: None,
                    gedaan,
                    totaal: self.totaal.max(gedaan),
                });
            }
        }
    }
}

/// Schrijft de bundel als tar-stroom naar `W` (in de praktijk een `crypto::Versleutelaar`).
pub struct BundelSchrijver<W: Write> {
    tar: tar::Builder<W>,
    map: String,
    pub stop: Arc<AtomicBool>,
    overslaan: HashMap<String, (u64, u64)>,
    tel: Tel,
}

impl<W: Write> BundelSchrijver<W> {
    /// Begint de bundel en schrijft `plan.json` als eerste.
    pub fn new(w: W, plan: &Plan) -> Result<BundelSchrijver<W>> {
        let mut tar = tar::Builder::new(w);
        tar.mode(tar::HeaderMode::Complete);
        tar.follow_symlinks(false);
        let mut b = BundelSchrijver {
            tar,
            map: String::new(),
            stop: Arc::new(AtomicBool::new(false)),
            overslaan: HashMap::new(),
            tel: Tel {
                melder: None,
                fase: "inpakken".into(),
                onderdeel: None,
                geschreven: 0,
                overgeslagen: 0,
                totaal: plan.totaal,
                laatst_gemeld: 0,
            },
        };
        let json = serde_json::to_vec_pretty(plan)?;
        b.schrijf_gegevens(PLAN, &json)?;
        Ok(b)
    }

    /// Voortgang melden met deze fase ("versturen", "inpakken").
    pub fn met_melder(mut self, melder: Melder, fase: &str) -> Self {
        self.tel.melder = Some(melder);
        self.tel.fase = fase.to_string();
        self
    }

    /// Deel de stopvlag met de klus.
    pub fn met_stop(mut self, stop: Arc<AtomicBool>) -> Self {
        self.stop = stop;
        self
    }

    /// Bestanden die de ontvanger al compleet heeft (hervatten).
    pub fn met_overslaan(mut self, lijst: &[Compleet]) -> Self {
        self.overslaan = lijst.iter().map(|c| (c.pad.clone(), (c.grootte, c.mtijd))).collect();
        self
    }

    /// Zet de map voor de volgende aanroepen van `Inpakker` op dit onderdeel.
    pub fn begin_onderdeel(&mut self, id: &str) {
        self.map = onderdeel_map(id);
        self.tel.onderdeel = Some(id.to_string());
    }

    /// Bytes aan inhoud die in de stroom zijn gezet.
    pub fn geschreven(&self) -> u64 {
        self.tel.geschreven
    }

    /// Bytes die zijn overgeslagen omdat de ontvanger ze al had.
    pub fn overgeslagen(&self) -> u64 {
        self.tel.overgeslagen
    }

    fn volledig(&self, doel: &str) -> Result<String> {
        let rel = veilig_relatief(doel)?;
        if self.map.is_empty() {
            bail!("geen onderdeel gekozen");
        }
        let mut s = self.map.clone();
        for c in rel.components() {
            s.push('/');
            s.push_str(c.as_os_str().to_str().context("pad is geen geldige tekst")?);
        }
        Ok(s)
    }

    fn kop(meta: Option<&Metadata>, soort: tar::EntryType, grootte: u64) -> tar::Header {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(soort);
        h.set_size(grootte);
        let standaard = if soort == tar::EntryType::Directory { 0o755 } else { 0o644 };
        #[allow(unused_mut)]
        let mut modus = standaard;
        let mut mtijd = nu();
        if let Some(m) = meta {
            mtijd = mtijd_van(m);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                modus = m.permissions().mode() & 0o7777;
            }
            #[cfg(windows)]
            {
                if m.permissions().readonly() {
                    modus = standaard & 0o555;
                }
            }
        }
        h.set_mode(modus);
        h.set_mtime(mtijd);
        h.set_uid(0);
        h.set_gid(0);
        h
    }

    fn schrijf_gegevens(&mut self, pad: &str, data: &[u8]) -> Result<()> {
        let mut h = Self::kop(None, tar::EntryType::Regular, data.len() as u64);
        self.tar.append_data(&mut h, pad, data)?;
        Ok(())
    }

    /// Geeft het aantal bytes in de stroom. Een bron die niet open kan geeft `BronFout`.
    fn schrijf_bestand(&mut self, pad: &str, bron: &Path) -> Result<u64> {
        let f = File::open(bron).map_err(|e| anyhow::Error::new(BronFout(format!("{}: {e}", bron.display()))))?;
        let m = f.metadata()?;
        let len = m.len();
        if let Some((g, t)) = self.overslaan.get(pad) {
            if *g == len && *t == mtijd_van(&m) {
                self.tel.overgeslagen += len;
                self.tel.meld(0);
                return Ok(0);
            }
        }
        let mut h = Self::kop(Some(&m), tar::EntryType::Regular, len);
        let BundelSchrijver { tar, tel, stop, .. } = self;
        // Een bestand dat tijdens het lezen krimpt vullen we aan, zodat de stroom heel blijft.
        let lezer = Teller { binnen: Precies { binnen: f.take(len), over: len }, tel, stop };
        tar.append_data(&mut h, pad, lezer)?;
        Ok(len)
    }

    fn schrijf_koppeling(&mut self, pad: &str, bron: &Path, m: &Metadata) -> Result<()> {
        let naar = fs::read_link(bron)?;
        let mut h = Self::kop(Some(m), tar::EntryType::Symlink, 0);
        self.tar.append_link(&mut h, pad, &naar)?;
        Ok(())
    }

    fn schrijf_map(&mut self, pad: &str, m: &Metadata) -> Result<()> {
        let mut h = Self::kop(Some(m), tar::EntryType::Directory, 0);
        self.tar.append_data(&mut h, format!("{pad}/"), io::empty())?;
        Ok(())
    }

    /// De onderliggende schrijver.
    pub fn binnen_mut(&mut self) -> &mut W {
        self.tar.get_mut()
    }

    /// Stuur wat er al is door naar de lijn (na `plan.json`, zodat de ontvanger het
    /// plan meteen heeft; bij internet wordt het een eigen deel).
    pub fn spoel(&mut self) -> Result<()> {
        self.tar.get_mut().flush()?;
        Ok(())
    }

    /// Sluit de bundel af met `manifest.json` en geeft de onderliggende schrijver terug.
    pub fn afsluiten(mut self, manifest: &Manifest) -> Result<W> {
        let json = serde_json::to_vec_pretty(manifest)?;
        self.schrijf_gegevens(MANIFEST, &json)?;
        Ok(self.tar.into_inner()?)
    }
}

/// Een bronbestand kon niet gelezen worden (dat ene bestand overslaan, niet afbreken).
#[derive(Debug)]
pub struct BronFout(pub String);
impl std::fmt::Display for BronFout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "kan niet lezen: {}", self.0)
    }
}
impl std::error::Error for BronFout {}

/// Levert precies `over` bytes; vult aan met nullen als de bron eerder ophoudt.
struct Precies<R> {
    binnen: R,
    over: u64,
}

impl<R: Read> Read for Precies<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.over == 0 || buf.is_empty() {
            return Ok(0);
        }
        let max = buf.len().min(self.over.min(usize::MAX as u64) as usize);
        let n = match self.binnen.read(&mut buf[..max]) {
            Ok(0) => {
                buf[..max].fill(0);
                max
            }
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => 0,
            // Een leesfout midden in een bestand: aanvullen, zodat de stroom heel blijft.
            Err(_) => {
                buf[..max].fill(0);
                max
            }
        };
        self.over -= n as u64;
        Ok(n)
    }
}

/// Telt gelezen bytes voor de voortgang en stopt bij annuleren.
struct Teller<'a, R> {
    binnen: R,
    tel: &'a mut Tel,
    stop: &'a AtomicBool,
}

impl<R: Read> Read for Teller<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(io::Error::other("geannuleerd"));
        }
        let n = self.binnen.read(buf)?;
        self.tel.meld(n as u64);
        Ok(n)
    }
}

impl<W: Write> Inpakker for BundelSchrijver<W> {
    fn bestand(&mut self, doel: &str, bron: &Path) -> Result<()> {
        let pad = self.volledig(doel)?;
        self.schrijf_bestand(&pad, bron)?;
        Ok(())
    }

    fn map(&mut self, doel: &str, bron: &Path, filter: &dyn Fn(&Path, &Metadata) -> bool) -> Result<u64> {
        let basis = self.volledig(doel)?;
        let mut totaal = 0u64;
        let mut it = walkdir::WalkDir::new(bron).follow_links(false).min_depth(1).sort_by_file_name().into_iter();
        while let Some(e) = it.next() {
            if self.geannuleerd() {
                bail!("geannuleerd");
            }
            let e = match e {
                Ok(e) => e,
                Err(_) => continue, // onleesbaar: overslaan, niet afbreken
            };
            let rel = match e.path().strip_prefix(bron) {
                Ok(r) => r.to_path_buf(),
                Err(_) => continue,
            };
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
            let mut pad = basis.clone();
            let mut ok = true;
            for c in rel.components() {
                match c {
                    Component::Normal(d) => match d.to_str() {
                        Some(s) => {
                            pad.push('/');
                            pad.push_str(s);
                        }
                        None => ok = false, // naam die geen geldige tekst is: overslaan
                    },
                    _ => ok = false,
                }
            }
            if !ok {
                if meta.is_dir() {
                    it.skip_current_dir();
                }
                continue;
            }
            if meta.file_type().is_symlink() {
                let _ = self.schrijf_koppeling(&pad, e.path(), &meta);
            } else if meta.is_dir() {
                self.schrijf_map(&pad, &meta)?;
            } else if meta.is_file() {
                match self.schrijf_bestand(&pad, e.path()) {
                    Ok(n) => totaal += n,
                    // Een bestand dat niet open kan (rechten, verdwenen) slaan we over;
                    // een schrijffout naar de stroom stopt alles.
                    Err(err) if err.is::<BronFout>() => {}
                    Err(err) => return Err(err),
                }
            }
        }
        Ok(totaal)
    }

    fn gegevens(&mut self, doel: &str, data: &[u8]) -> Result<()> {
        let pad = self.volledig(doel)?;
        self.schrijf_gegevens(&pad, data)?;
        self.tel.meld(data.len() as u64);
        Ok(())
    }

    fn geannuleerd(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

// ── Uitpakken ──

/// Wat er uit een bundel kwam.
#[derive(Debug)]
pub struct Uitgepakt {
    pub plan: Plan,
    pub manifest: Manifest,
    /// Koppelingen en andere dingen die om veiligheidsredenen niet zijn neergezet.
    pub overgeslagen: Vec<String>,
}

/// Wordt aangeroepen met het plan zodra het binnen is.
pub type PlanMelder = Arc<dyn Fn(&Plan) + Send + Sync>;

/// Opties voor `pak_uit`.
#[derive(Clone)]
pub struct UitpakOpties {
    pub stop: Arc<AtomicBool>,
    pub melder: Option<Melder>,
    /// Wordt aangeroepen zodra `plan.json` binnen is.
    pub bij_plan: Option<PlanMelder>,
}

impl Default for UitpakOpties {
    fn default() -> Self {
        UitpakOpties { stop: Arc::new(AtomicBool::new(false)), melder: None, bij_plan: None }
    }
}

/// Controleer een pad uit de bundel: relatief, zonder "..", en alleen `plan.json`,
/// `manifest.json` of iets onder `onderdelen/<map>/`.
pub fn controleer_bundelpad(pad: &str) -> Result<PathBuf> {
    let p = veilig_relatief(pad.trim_end_matches('/'))?;
    let delen: Vec<&std::ffi::OsStr> = p.iter().collect();
    let ok = match delen.as_slice() {
        [n] => *n == PLAN || *n == MANIFEST,
        [o, _, ..] => *o == "onderdelen",
        _ => false,
    };
    if !ok {
        bail!("onverwacht pad in bundel: {pad}");
    }
    // Geen delen met een schuine streep terug: op Windows zou dat een scheidingsteken zijn.
    if pad.contains('\\') && cfg!(windows) {
        bail!("ongeldig pad in bundel: {pad}");
    }
    Ok(p)
}

/// Mag een koppeling op `plek` (relatief aan de wortel) naar `naar` wijzen?
/// Alleen relatieve doelen die, zonder koppelingen te volgen, binnen de wortel blijven.
pub fn koppeling_veilig(plek: &Path, naar: &Path) -> bool {
    let mut diepte: Vec<std::ffi::OsString> = plek.parent().map(|p| p.iter().map(|c| c.to_os_string()).collect()).unwrap_or_default();
    for c in naar.components() {
        match c {
            Component::Normal(d) => diepte.push(d.to_os_string()),
            Component::CurDir => {}
            Component::ParentDir => {
                if diepte.pop().is_none() {
                    return false;
                }
            }
            Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    true
}

/// Weigert te schrijven via een koppeling: geen enkel bestaand deel van het pad
/// onder `wortel` mag een koppeling zijn.
fn geen_koppeling_onderweg(wortel: &Path, rel: &Path) -> Result<()> {
    let mut p = wortel.to_path_buf();
    let delen: Vec<_> = rel.iter().collect();
    for (i, d) in delen.iter().enumerate() {
        p.push(d);
        match p.symlink_metadata() {
            Ok(m) if m.file_type().is_symlink() => {
                // Het laatste deel mag een bestaande koppeling zijn die we vervangen.
                if i + 1 < delen.len() {
                    bail!("pad loopt via een koppeling: {}", rel.display());
                }
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    Ok(())
}

/// Pakt een bundelstroom uit naar `wortel` (de ontvangen map van de sessie).
/// Bestanden komen eerst onder een tijdelijke naam binnen en krijgen pas hun echte
/// naam als ze compleet zijn, zodat `compleet_in` alleen hele bestanden noemt.
pub fn pak_uit<R: Read>(r: R, wortel: &Path, opties: &UitpakOpties) -> Result<Uitgepakt> {
    fs::create_dir_all(wortel)?;
    let mut ar = tar::Archive::new(r);
    let mut plan: Option<Plan> = None;
    let mut manifest: Option<Manifest> = None;
    let mut overgeslagen = vec![];
    let mut mappen: Vec<(PathBuf, u32)> = vec![];
    #[allow(unused_mut)]
    let mut koppelingen: Vec<PathBuf> = vec![];
    let mut gedaan = 0u64;
    let mut laatst = 0u64;
    for e in ar.entries()? {
        if opties.stop.load(Ordering::Relaxed) {
            bail!("geannuleerd");
        }
        let mut e = e?;
        let ruw = e.path()?.into_owned();
        let tekst = ruw.to_str().context("pad in bundel is geen geldige tekst")?.to_string();
        let rel = controleer_bundelpad(&tekst)?;
        let doel = wortel.join(&rel);
        let kop = e.header().clone();
        let modus = kop.mode().unwrap_or(0o644) & 0o777;
        let mtijd = kop.mtime().unwrap_or(0);
        geen_koppeling_onderweg(wortel, &rel)?;
        match kop.entry_type() {
            tar::EntryType::Directory => {
                if doel.symlink_metadata().map(|m| m.file_type().is_symlink()).unwrap_or(false) {
                    bail!("map over een koppeling: {tekst}");
                }
                fs::create_dir_all(&doel)?;
                mappen.push((doel, modus));
            }
            tar::EntryType::Regular | tar::EntryType::Continuous => {
                if rel.iter().count() == 1 && e.size() > 64 << 20 {
                    bail!("plan of manifest te groot");
                }
                if let Some(o) = doel.parent() {
                    fs::create_dir_all(o)?;
                }
                let tijdelijk = tijdelijke_naam(&doel)?;
                {
                    let mut f = nieuw_bestand(&tijdelijk).with_context(|| format!("{} schrijven", doel.display()))?;
                    let mut buf = vec![0u8; 256 * 1024];
                    loop {
                        let n = e.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        f.write_all(&buf[..n])?;
                        gedaan += n as u64;
                        if gedaan - laatst >= 4 << 20 {
                            laatst = gedaan;
                            if opties.stop.load(Ordering::Relaxed) {
                                bail!("geannuleerd");
                            }
                            if let Some(m) = &opties.melder {
                                let totaal = plan.as_ref().map(|p| p.totaal).unwrap_or(0).max(gedaan);
                                m(Voortgang { fase: "ontvangen".into(), onderdeel: None, tekst: None, gedaan, totaal });
                            }
                        }
                    }
                    let _ = f.set_modified(UNIX_EPOCH + Duration::from_secs(mtijd));
                }
                zet_rechten(&tijdelijk, modus);
                if doel.symlink_metadata().map(|m| m.is_dir()).unwrap_or(false) {
                    bail!("bestand en map met dezelfde naam: {tekst}");
                }
                fs::rename(&tijdelijk, &doel)?;
                if rel.iter().count() == 1 {
                    let data = fs::read(&doel)?;
                    if rel.as_os_str() == PLAN {
                        let p: Plan = serde_json::from_slice(&data).context("plan.json is kapot")?;
                        if p.versie > BUNDEL_VERSIE {
                            bail!("deze bundel komt van een nieuwere Verhuis");
                        }
                        if let Some(f) = &opties.bij_plan {
                            f(&p);
                        }
                        plan = Some(p);
                    } else {
                        let m: Manifest = serde_json::from_slice(&data).context("manifest.json is kapot")?;
                        if m.versie > BUNDEL_VERSIE {
                            bail!("deze bundel komt van een nieuwere Verhuis");
                        }
                        manifest = Some(m);
                    }
                }
            }
            tar::EntryType::Symlink => {
                let naar = e.link_name()?.context("koppeling zonder doel")?.into_owned();
                if !koppeling_veilig(&rel, &naar) {
                    overgeslagen.push(tekst);
                    continue;
                }
                if let Some(o) = doel.parent() {
                    fs::create_dir_all(o)?;
                }
                if doel.symlink_metadata().is_ok() {
                    if doel.symlink_metadata()?.is_dir() {
                        bail!("koppeling over een map: {tekst}");
                    }
                    fs::remove_file(&doel)?;
                }
                #[cfg(unix)]
                {
                    std::os::unix::fs::symlink(&naar, &doel)?;
                    let t = UNIX_EPOCH + Duration::from_secs(mtijd);
                    let _ = fs::set_times_nofollow(&doel, fs::FileTimes::new().set_modified(t).set_accessed(t));
                    koppelingen.push(doel);
                }
                #[cfg(windows)]
                {
                    // Koppelingen maken vraagt op Windows extra rechten; we slaan ze over.
                    let _ = &naar;
                    overgeslagen.push(tekst);
                }
            }
            tar::EntryType::Link => {
                let naar = e.link_name()?.context("harde koppeling zonder doel")?.into_owned();
                let naar_tekst = naar.to_str().context("ongeldig doel")?.to_string();
                let naar_rel = match controleer_bundelpad(&naar_tekst) {
                    Ok(p) => p,
                    Err(_) => {
                        overgeslagen.push(tekst);
                        continue;
                    }
                };
                let bron = wortel.join(&naar_rel);
                let ok = geen_koppeling_onderweg(wortel, &naar_rel).is_ok()
                    && bron.symlink_metadata().map(|m| m.is_file()).unwrap_or(false);
                if !ok {
                    overgeslagen.push(tekst);
                    continue;
                }
                if let Some(o) = doel.parent() {
                    fs::create_dir_all(o)?;
                }
                // Kopiëren in plaats van een echte harde koppeling: dan blijven ze los.
                if doel.symlink_metadata().map(|m| m.is_dir()).unwrap_or(false) {
                    bail!("bestand en map met dezelfde naam: {tekst}");
                }
                let tijdelijk = tijdelijke_naam(&doel)?;
                {
                    let mut f = nieuw_bestand(&tijdelijk)?;
                    io::copy(&mut File::open(&bron)?, &mut f)?;
                }
                fs::rename(&tijdelijk, &doel)?;
            }
            _ => overgeslagen.push(tekst),
        }
    }
    // Koppelingen die via andere koppelingen toch buiten de map uitkomen, weghalen.
    if let Ok(echt) = fs::canonicalize(wortel) {
        for k in koppelingen {
            if let Ok(doel) = fs::canonicalize(&k) {
                if !doel.starts_with(&echt) {
                    let _ = fs::remove_file(&k);
                    overgeslagen.push(k.strip_prefix(wortel).unwrap_or(&k).to_string_lossy().into_owned());
                }
            }
        }
    }
    for (m, modus) in mappen.into_iter().rev() {
        zet_rechten(&m, modus | 0o700);
    }
    let plan = plan.context("de bundel heeft geen plan")?;
    let manifest = manifest.context("de bundel is niet compleet (geen manifest)")?;
    if let Some(m) = &opties.melder {
        m(Voortgang { fase: "ontvangen".into(), onderdeel: None, tekst: None, gedaan, totaal: gedaan });
    }
    Ok(Uitgepakt { plan, manifest, overgeslagen })
}

/// Tijdelijke naam naast `doel`; wat er al onder die naam staat (ook een koppeling) gaat weg.
fn tijdelijke_naam(doel: &Path) -> Result<PathBuf> {
    let mut t = doel.as_os_str().to_os_string();
    t.push(DEEL);
    let t = PathBuf::from(t);
    match t.symlink_metadata() {
        Ok(m) if m.is_dir() => bail!("onverwachte map {}", t.display()),
        Ok(_) => fs::remove_file(&t)?,
        Err(_) => {}
    }
    Ok(t)
}

/// Maakt een nieuw bestand en volgt nooit een koppeling (faalt als er al iets staat).
fn nieuw_bestand(p: &Path) -> io::Result<File> {
    fs::OpenOptions::new().write(true).create_new(true).open(p)
}

fn zet_rechten(p: &Path, modus: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(p, fs::Permissions::from_mode(modus));
    }
    #[cfg(windows)]
    {
        let _ = (p, modus);
    }
}

/// De bestanden onder `onderdelen/` die al compleet in `wortel` staan, voor hervatten.
/// Haalt halve bestanden van een eerdere poging weg.
pub fn compleet_in(wortel: &Path) -> Vec<Compleet> {
    let mut uit = vec![];
    let basis = wortel.join("onderdelen");
    for e in walkdir::WalkDir::new(&basis).follow_links(false).into_iter().flatten() {
        let m = match e.path().symlink_metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        if !m.is_file() {
            continue;
        }
        let naam = e.file_name().to_string_lossy();
        if naam.ends_with(DEEL) {
            let _ = fs::remove_file(e.path());
            continue;
        }
        let rel = match e.path().strip_prefix(wortel) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let delen: Option<Vec<&str>> = rel.iter().map(|c| c.to_str()).collect();
        if let Some(d) = delen {
            uit.push(Compleet { pad: d.join("/"), grootte: m.len(), mtijd: mtijd_van(&m) });
        }
    }
    uit
}

/// Lees `plan.json` uit een ontvangen map.
pub fn lees_plan(wortel: &Path) -> Result<Plan> {
    let data = fs::read(wortel.join(PLAN)).context("plan.json ontbreekt")?;
    Ok(serde_json::from_slice(&data)?)
}

/// Lees `manifest.json` uit een ontvangen map.
pub fn lees_manifest(wortel: &Path) -> Result<Manifest> {
    let data = fs::read(wortel.join(MANIFEST)).context("manifest.json ontbreekt")?;
    Ok(serde_json::from_slice(&data)?)
}
