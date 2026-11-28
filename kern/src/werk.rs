//! Het werk achter de knoppen: scannen, inpakken, versturen, ontvangen, neerzetten,
//! beheerdersstappen, terugdraaien. Van stroom K. Zie SPEC.md 3 en 6.
//!
//! Alle functies zijn synchroon: het scherm roept ze aan vanuit een eigen draad en
//! geeft een `Klus` mee (melder voor seintjes `voortgang`, stopvlag voor `annuleer`).
//! De lijsten verzamelaars en herstellers zijn een parameter: het scherm geeft
//! `platform::verzamelaars()` en `platform::herstellers()`, tests geven nep-exemplaren.
//!
//! ## Koppeling aan de Tauri-opdrachten (SPEC 6)
//! | Opdracht | Aanroep |
//! |---|---|
//! | `apparaat` | `apparaat(&Echt)` |
//! | `toegang` | `volledige_schijftoegang(&thuis)` |
//! | `open_toegang` | `open_toegang(&Echt)` |
//! | `scan` | `scan(&platform::verzamelaars(), &omgeving(&apparaat), &klus)`; bewaar de `Scan`, geef `scan.voor_scherm()` |
//! | `draaiende_apps` | `draaiende_apps(&namen, &Echt)` |
//! | `sluit_apps` | `sluit_apps(&namen, &Echt, Duration::from_secs(20))` |
//! | `zoek_ontvangers` | `direct::Zoeker::start()?.zoek(&stop, &bij)` in een draad; `Zoekbericht::Gevonden(g)` is seintje `ontvanger` (`g` als json), `Weg(id)` is `ontvanger_weg` |
//! | `verstuur_direct` | `verstuur_direct(&ontvanger, &code, &scan, &keuze, &verzamelaars, &omg, &klus, &DirectOpties::default())` |
//! | `verstuur_internet` | `let code = InternetCode::nieuw();` geef meteen `{code: code.weergave(), qr_svg: qr_svg(&code.weergave())}`, dan in een draad `verstuur_internet(&code, &Relay::standaard()?, ...)`, daarna seintje `verzonden` |
//! | `verstuur_bestand` | `verstuur_bestand(&pad, &wachtwoord, &scan, &keuze, &verzamelaars, &omg, &klus)` |
//! | `ontvang_direct` | `let o = DirectOntvangst::start(&apparaat, &ontvangen_map(), true)?;` geef `{code: o.code(), naam: o.naam(), adres: o.adres()}`, dan in een draad `o.wacht(&klus, &bij)` (seintjes `verbonden`, en `ontvangen {sessie}` met de uitkomst) |
//! | `ontvang_internet` | `ontvang_internet(&code, &Relay::standaard()?, &ontvangen_map(), &klus)` |
//! | `ontvang_bestand` | `ontvang_bestand(&pad, &wachtwoord, &ontvangen_map(), &klus)` |
//! | `ontvangst` | `ontvangst(&sessie_map(&sessie)?, &platform::herstellers())` |
//! | `neerzetten` | `neerzetten(&sessie, &keuze, &platform::herstellers(), &Doel::echt(apparaat, &sessie, nl)?, &klus)` |
//! | `terugdraaien` | `terugdraaien(&sessie, &Echt)` |
//! | `bewaar_verslag` | `bewaar_verslag(&sessie, None, nl)` |
//! | `annuleer` | `klus.stop.store(true, Relaxed)` |
//! | `open` | `open_adres(&adres, &Echt)` |
//! Fouten: `als_tekst(&fout)` geeft de `Tekst` voor het seintje `fout`.

use crate::bundel::{self, BundelSchrijver, Compleet, Plan, UitpakOpties};
use crate::crypto::{self, InternetCode};
use crate::herstel::{self, Herstel, Melder};
use crate::model::*;
use crate::pak::veilig_relatief;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use crate::route::internet::{self, Relay};
use crate::route::{self, bestand, direct, geannuleerd, melding, Melding};
use crate::uitvoer::{Echt, Uitvoerder};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// Melder en stopvlag van één klus. `annuleer` zet `stop` op true.
#[derive(Clone)]
pub struct Klus {
    pub melder: Melder,
    pub stop: Arc<AtomicBool>,
}

impl Klus {
    pub fn new(melder: Melder) -> Klus {
        Klus { melder, stop: Arc::new(AtomicBool::new(false)) }
    }

    /// Zonder seintjes (tests).
    pub fn stil() -> Klus {
        Klus::new(Arc::new(|_| {}))
    }

    pub fn gestopt(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn meld(&self, fase: &str, onderdeel: Option<&str>, tekst: Option<Tekst>, gedaan: u64, totaal: u64) {
        (self.melder)(Voortgang { fase: fase.into(), onderdeel: onderdeel.map(String::from), tekst, gedaan, totaal })
    }

    fn uitpak_opties(&self) -> UitpakOpties {
        UitpakOpties { stop: self.stop.clone(), melder: Some(self.melder.clone()), bij_plan: None }
    }
}

/// De tekst voor de gebruiker bij een fout: een `Melding` uit de keten, anders algemeen.
pub fn als_tekst(e: &anyhow::Error) -> Tekst {
    fn zoek(e: &(dyn std::error::Error + 'static)) -> Option<Tekst> {
        if let Some(m) = e.downcast_ref::<Melding>() {
            return Some(m.0.clone());
        }
        if let Some(io) = e.downcast_ref::<io::Error>() {
            if let Some(binnen) = io.get_ref() {
                if let Some(t) = zoek(binnen) {
                    return Some(t);
                }
            }
        }
        e.source().and_then(zoek)
    }
    for c in e.chain() {
        if let Some(t) = zoek(c) {
            return t;
        }
    }
    if crate::route::direct::is_netwerkfout(e) {
        return Tekst::new(
            "De verbinding viel weg. Probeer het opnieuw.",
            "The connection dropped. Please try again.",
        );
    }
    Tekst::new(format!("Er ging iets mis: {e:#}"), format!("Something went wrong: {e:#}"))
}

// ── Vaste mappen ──

/// De map van Hop zelf. Mac: `~/Library/Application Support/Hop`,
/// Windows: `%LOCALAPPDATA%\Hop`.
pub fn hop_map() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(l).join("Hop");
        }
        thuismap().join("AppData").join("Local").join("Hop")
    }
    #[cfg(not(windows))]
    {
        thuismap().join("Library").join("Application Support").join("Hop")
    }
}

/// Waar ontvangen bundels worden uitgepakt (een map per sessie).
pub fn ontvangen_map() -> PathBuf {
    hop_map().join("ontvangen")
}

/// Waar originelen en het logboek per sessie staan (voor "Ongedaan maken").
pub fn terug_map() -> PathBuf {
    hop_map().join("terug")
}

/// De ontvangen map van een sessie. Weigert een sessie-id dat geen veilige naam is.
pub fn sessie_map(sessie: &str) -> Result<PathBuf> {
    if !route::geldige_sessie(sessie) {
        anyhow::bail!("ongeldige sessie");
    }
    Ok(ontvangen_map().join(sessie))
}

#[allow(deprecated)]
fn thuismap() -> PathBuf {
    std::env::home_dir().unwrap_or_else(|| PathBuf::from("."))
}

// ── Apparaat en toegang ──

/// Beschrijving van dit apparaat.
pub fn apparaat(uit: &dyn Uitvoerder) -> Apparaat {
    let tekst = |prog: &str, args: &[&str]| -> Option<String> {
        let u = uit.draai(prog, args, None).ok()?;
        let t = u.tekst().trim().to_string();
        (u.ok() && !t.is_empty()).then_some(t)
    };
    let os = Os::huidig();
    let (naam, versie, gebruiker) = match os {
        Os::Mac => (
            tekst("scutil", &["--get", "ComputerName"]).unwrap_or_else(|| "Mac".into()),
            tekst("sw_vers", &["-productVersion"]).unwrap_or_default(),
            std::env::var("USER").unwrap_or_default(),
        ),
        Os::Windows => {
            let ver = tekst("cmd", &["/c", "ver"]).unwrap_or_default();
            let versie = ver
                .split("Version ")
                .nth(1)
                .map(|v| v.trim_end_matches(']').split('.').take(3).collect::<Vec<_>>().join("."))
                .unwrap_or_default();
            (
                std::env::var("COMPUTERNAME").unwrap_or_else(|_| "Windows".into()),
                versie,
                std::env::var("USERNAME").unwrap_or_default(),
            )
        }
    };
    Apparaat {
        os,
        os_versie: versie,
        arch: std::env::consts::ARCH.to_string(),
        naam,
        gebruiker,
        thuis: thuismap(),
        verhuis_versie: env!("CARGO_PKG_VERSION").to_string(),
    }
}

/// Heeft Hop Volledige schijftoegang? `None` op Windows (niet van toepassing).
pub fn volledige_schijftoegang(thuis: &Path) -> Option<bool> {
    if Os::huidig() == Os::Windows {
        return None;
    }
    for p in ["Library/Application Support/com.apple.TCC/TCC.db", "Library/Safari/Bookmarks.plist", "Library/Mail"] {
        let pad = thuis.join(p);
        let r = if pad.is_dir() { fs::read_dir(&pad).map(|_| ()) } else { fs::File::open(&pad).map(|_| ()) };
        match r {
            Ok(()) => return Some(true),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Some(false),
            Err(_) => {}
        }
    }
    Some(false)
}

/// Opent het paneel Volledige schijftoegang in Systeeminstellingen.
pub fn open_toegang(uit: &dyn Uitvoerder) -> Result<()> {
    open_adres("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles", uit)
}

/// Opent een adres of bestand met het systeem.
pub fn open_adres(adres: &str, uit: &dyn Uitvoerder) -> Result<()> {
    match Os::huidig() {
        Os::Mac => uit.draai("open", &[adres], None)?,
        Os::Windows => uit.draai("explorer", &[adres], None)?,
    };
    Ok(())
}

/// De omgeving voor verzamelaars op dit apparaat.
pub fn omgeving(apparaat: &Apparaat) -> Omgeving {
    Omgeving {
        apparaat: apparaat.clone(),
        thuis: apparaat.thuis.clone(),
        programmas: match apparaat.os {
            Os::Mac => PathBuf::from("/Applications"),
            Os::Windows => PathBuf::from(r"C:\Program Files"),
        },
        volledige_schijftoegang: volledige_schijftoegang(&apparaat.thuis).unwrap_or(true),
        uitvoerder: Arc::new(Echt),
        proef: false,
    }
}

// ── Scannen ──

/// Uitkomst van `scan`. Bewaar hem in de app voor het inpakken.
#[derive(Clone)]
pub struct Scan {
    pub apparaat: Apparaat,
    pub onderdelen: Vec<Onderdeel>,
    /// Verzamelaars die faalden (naam en reden). Zij stoppen de rest niet.
    pub mislukt: Vec<(String, Tekst)>,
    herkomst: HashMap<String, String>,
}

impl Scan {
    /// Voor het scherm: `{ apparaat, onderdelen }` zonder `meta`.
    pub fn voor_scherm(&self) -> serde_json::Value {
        let onderdelen: Vec<Onderdeel> = self
            .onderdelen
            .iter()
            .map(|o| {
                let mut o = o.clone();
                o.meta = serde_json::Value::Null;
                o
            })
            .collect();
        serde_json::json!({ "apparaat": self.apparaat, "onderdelen": onderdelen })
    }

    /// De gekozen onderdelen, in de volgorde van de scan.
    pub fn kies(&self, keuze: &[String]) -> Vec<Onderdeel> {
        self.onderdelen.iter().filter(|o| keuze.contains(&o.id)).cloned().collect()
    }

    /// Geschatte grootte van de keuze.
    pub fn grootte(&self, keuze: &[String]) -> u64 {
        self.kies(keuze).iter().map(|o| o.grootte).sum()
    }

    /// Programma's die dicht moeten voor het inpakken van de keuze.
    pub fn sluit_eerst(&self, keuze: &[String]) -> Vec<String> {
        let mut v: Vec<String> = vec![];
        for o in self.kies(keuze) {
            for n in o.sluit_eerst {
                if !v.contains(&n) {
                    v.push(n);
                }
            }
        }
        v
    }
}

/// Laat alle verzamelaars kijken wat er is. Eén die faalt of in paniek raakt stopt de rest niet.
pub fn scan(verzamelaars: &[Box<dyn Verzamelaar>], omg: &Omgeving, klus: &Klus) -> Scan {
    let mut s = Scan { apparaat: omg.apparaat.clone(), onderdelen: vec![], mislukt: vec![], herkomst: HashMap::new() };
    let totaal = verzamelaars.len() as u64;
    for (i, v) in verzamelaars.iter().enumerate() {
        if klus.gestopt() {
            break;
        }
        klus.meld("scannen", None, Some(Tekst::new(v.naam(), v.naam())), i as u64, totaal);
        match catch_unwind(AssertUnwindSafe(|| v.scan(omg))) {
            Ok(Ok(lijst)) => {
                for o in lijst {
                    if s.herkomst.contains_key(&o.id) {
                        continue; // dubbele id: de eerste wint
                    }
                    s.herkomst.insert(o.id.clone(), v.naam().to_string());
                    s.onderdelen.push(o);
                }
            }
            Ok(Err(e)) => s.mislukt.push((v.naam().to_string(), als_tekst(&e))),
            Err(_) => s.mislukt.push((
                v.naam().to_string(),
                Tekst::new("Dit deel kon niet worden bekeken.", "This part could not be checked."),
            )),
        }
    }
    // Een onderdeel dat hoort bij iets dat er niet is (een sleutel van een CLI zonder
    // configmap), hangt anders onzichtbaar aan niets: maak het zelfstandig.
    let ids: std::collections::HashSet<String> = s.onderdelen.iter().map(|o| o.id.clone()).collect();
    for o in s.onderdelen.iter_mut() {
        if o.hoort_bij.as_ref().is_some_and(|h| !ids.contains(h)) {
            o.hoort_bij = None;
        }
    }
    klus.meld("scannen", None, None, totaal, totaal);
    s
}

// ── Inpakken ──

/// Houdt bij of schrijven naar de lijn ooit faalde, zodat een fout van de lijn
/// niet wordt aangezien voor een fout van één verzamelaar.
struct Bewaakt<W> {
    binnen: W,
    kapot: bool,
}

impl<W: Write> Write for Bewaakt<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.binnen.write(b).inspect_err(|_| self.kapot = true)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.binnen.flush().inspect_err(|_| self.kapot = true)
    }
}

/// Pak de gekozen onderdelen in als bundelstroom naar `w`. Een verzamelaar die faalt
/// komt in `manifest.mislukt`; een fout van de lijn of `stop` breekt alles af.
/// `overslaan`: bestanden die de ontvanger al heeft (hervatten). `fase` komt in de seintjes.
#[allow(clippy::too_many_arguments)]
pub fn inpakken<W: Write>(
    w: W,
    scan: &Scan,
    keuze: &[String],
    verzamelaars: &[Box<dyn Verzamelaar>],
    omg: &Omgeving,
    klus: &Klus,
    overslaan: &[Compleet],
    fase: &str,
) -> Result<(W, Manifest)> {
    let gekozen = scan.kies(keuze);
    let plan = Plan::new(omg.apparaat.clone(), &gekozen);
    let mut b = BundelSchrijver::new(Bewaakt { binnen: w, kapot: false }, &plan)?
        .met_melder(klus.melder.clone(), fase)
        .met_stop(klus.stop.clone())
        .met_overslaan(overslaan);
    b.spoel()?;
    let mut inhouden = vec![];
    let mut mislukt = vec![];
    for o in &gekozen {
        if klus.gestopt() {
            return Err(geannuleerd());
        }
        let v = scan.herkomst.get(&o.id).and_then(|n| verzamelaars.iter().find(|v| v.naam() == n));
        let Some(v) = v else {
            mislukt.push((o.id.clone(), Tekst::new("Niet gevonden bij het inpakken.", "Not found while packing.")));
            continue;
        };
        b.begin_onderdeel(&o.id);
        let r = catch_unwind(AssertUnwindSafe(|| v.inpakken(o, &mut b, omg)));
        let lijn_kapot = b_kapot(&mut b);
        match r {
            Ok(Ok(mut inhoud)) => {
                inhoud.id = o.id.clone();
                inhoud.map = bundel::onderdeel_map(&o.id);
                inhouden.push(inhoud);
            }
            Ok(Err(e)) => {
                if klus.gestopt() {
                    return Err(geannuleerd());
                }
                if lijn_kapot {
                    return Err(e);
                }
                mislukt.push((o.id.clone(), als_tekst(&e)));
            }
            Err(_) => {
                if lijn_kapot {
                    anyhow::bail!(io::Error::new(io::ErrorKind::BrokenPipe, "lijn weg"));
                }
                mislukt.push((o.id.clone(), Tekst::new("Dit onderdeel kon niet worden ingepakt.", "This item could not be packed.")));
            }
        }
    }
    let manifest = Manifest {
        versie: BUNDEL_VERSIE,
        bron: omg.apparaat.clone(),
        gemaakt: route::rfc3339(SystemTime::now()),
        onderdelen: inhouden,
        mislukt,
    };
    let w = b.afsluiten(&manifest)?;
    Ok((w.binnen, manifest))
}

fn b_kapot<W: Write>(b: &mut BundelSchrijver<Bewaakt<W>>) -> bool {
    b.binnen_mut().kapot
}

// ── Versturen ──

/// Instellingen voor `verstuur_direct`.
#[derive(Clone, Debug)]
pub struct DirectOpties {
    /// Zo vaak opnieuw verbinden na een weggevallen verbinding.
    pub pogingen: u32,
    /// Wachttijd tussen pogingen.
    pub wacht: Duration,
    /// Alleen voor tests: verbreek de eerste verbinding na zoveel bytes.
    #[doc(hidden)]
    pub breek_na: Option<u64>,
}

impl Default for DirectOpties {
    fn default() -> Self {
        DirectOpties { pogingen: 30, wacht: Duration::from_secs(2), breek_na: None }
    }
}

/// Breekt na `over` bytes af (test van hervatten).
struct Breek<W> {
    binnen: W,
    over: Option<u64>,
}

impl<W: Write> Write for Breek<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if let Some(o) = self.over.as_mut() {
            if *o == 0 {
                return Err(io::Error::new(io::ErrorKind::BrokenPipe, "proef: verbinding verbroken"));
            }
            let n = (b.len() as u64).min(*o) as usize;
            let n = self.binnen.write(&b[..n])?;
            *o -= n as u64;
            return Ok(n);
        }
        self.binnen.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.binnen.flush()
    }
}

/// Verstuur de keuze direct naar een ontvanger (`ontvanger` is een id van `Zoeker`
/// of "adres:poort") met de zescijferige code. Valt de verbinding weg, dan verbindt
/// hij opnieuw en slaat hij over wat al binnen is. Keert terug als alles binnen is.
#[allow(clippy::too_many_arguments)]
pub fn verstuur_direct(
    ontvanger: &str,
    code: &str,
    scan: &Scan,
    keuze: &[String],
    verzamelaars: &[Box<dyn Verzamelaar>],
    omg: &Omgeving,
    klus: &Klus,
    opties: &DirectOpties,
) -> Result<()> {
    let zending = hex::encode(crypto::willekeurig::<16>());
    let mut adressen = direct::adressen_voor(ontvanger)?;
    let mut poging = 0u32;
    loop {
        if klus.gestopt() {
            return Err(geannuleerd());
        }
        let r = direct::verbind(&adressen, code, &omg.apparaat, &zending, &klus.stop).and_then(|verb| {
            let compleet = verb.compleet.clone();
            let breek = if poging == 0 { opties.breek_na } else { None };
            verb.verstuur(klus.stop.clone(), |w| {
                let w = Breek { binnen: w, over: breek };
                inpakken(w, scan, keuze, verzamelaars, omg, klus, &compleet, "versturen")?;
                Ok(())
            })
        });
        match r {
            Ok(()) => return Ok(()),
            Err(e) if klus.gestopt() => return Err(geannuleerd().context(e)),
            Err(e)
                if poging < opties.pogingen
                    && (direct::is_netwerkfout(&e) || (poging > 0 && e.downcast_ref::<direct::Onbereikbaar>().is_some())) =>
            {
                poging += 1;
                klus.meld(
                    "versturen",
                    None,
                    Some(Tekst::new("Verbinding weg, ik probeer het opnieuw...", "Connection lost, trying again...")),
                    0,
                    0,
                );
                let eind = Instant::now() + opties.wacht;
                while Instant::now() < eind {
                    if klus.gestopt() {
                        return Err(geannuleerd());
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                if let Ok(a) = direct::adressen_voor(ontvanger) {
                    adressen = a;
                }
            }
            Err(e) => return Err(e),
        }
    }
}

/// QR-code als SVG voor de internetcode.
pub fn qr_svg(tekst: &str) -> String {
    match qrcode::QrCode::with_error_correction_level(tekst.as_bytes(), qrcode::EcLevel::M) {
        Ok(q) => q.render::<qrcode::render::svg::Color>().min_dimensions(200, 200).quiet_zone(true).build(),
        Err(_) => String::new(),
    }
}

/// Verstuur de keuze via de relay. Maak de code vooraf met `InternetCode::nieuw()` en
/// toon hem; deze functie keert terug als alles op de relay staat.
#[allow(clippy::too_many_arguments)]
pub fn verstuur_internet(
    code: &InternetCode,
    relay: &Relay,
    scan: &Scan,
    keuze: &[String],
    verzamelaars: &[Box<dyn Verzamelaar>],
    omg: &Omgeving,
    klus: &Klus,
) -> Result<()> {
    if !internet::past(scan.grootte(keuze)) {
        return Err(melding(
            "Dit is te veel voor internet (meer dan 25 GB). Kies Direct of Via een bestand.",
            "This is too much for the internet route (over 25 GB). Choose Direct or Via a file.",
        ));
    }
    let v = internet::Verzender::new(relay.clone(), code, klus.stop.clone());
    let (v, _) = inpakken(v, scan, keuze, verzamelaars, omg, klus, &[], "versturen")?;
    v.afsluiten()?;
    Ok(())
}

/// Schrijf de keuze naar een `.hop`-bestand met een wachtwoord.
pub fn verstuur_bestand(
    pad: &Path,
    wachtwoord: &str,
    scan: &Scan,
    keuze: &[String],
    verzamelaars: &[Box<dyn Verzamelaar>],
    omg: &Omgeving,
    klus: &Klus,
) -> Result<()> {
    bestand::schrijf(pad, wachtwoord, crypto::Argon2Param::default(), |w| {
        inpakken(w, scan, keuze, verzamelaars, omg, klus, &[], "versturen")?;
        Ok(())
    })
}

// ── Ontvangen ──

/// Het nieuwe apparaat wacht op het oude (directe route).
pub struct DirectOntvangst {
    ontvanger: direct::Ontvanger,
    apparaat: Apparaat,
    wortel: PathBuf,
}

impl DirectOntvangst {
    /// Begin met luisteren en (als `aankondigen`) melden via mDNS. `wortel` is de
    /// ontvangen map (`ontvangen_map()`).
    pub fn start(apparaat: &Apparaat, wortel: &Path, aankondigen: bool) -> Result<DirectOntvangst> {
        Self::start_op(apparaat, wortel, aankondigen, 0)
    }

    /// Als `start`, op een vaste poort (tests).
    pub fn start_op(apparaat: &Apparaat, wortel: &Path, aankondigen: bool, poort: u16) -> Result<DirectOntvangst> {
        Ok(DirectOntvangst {
            ontvanger: direct::Ontvanger::start(apparaat, poort, aankondigen)?,
            apparaat: apparaat.clone(),
            wortel: wortel.to_path_buf(),
        })
    }

    pub fn code(&self) -> String {
        self.ontvanger.code()
    }
    pub fn naam(&self) -> String {
        self.ontvanger.naam.clone()
    }
    /// "adres:poort" om in te typen als zoeken niets vindt.
    pub fn adres(&self) -> String {
        self.ontvanger.adres()
    }
    pub fn poort(&self) -> u16 {
        self.ontvanger.poort
    }

    /// Wacht tot de bundel binnen is en geef het sessie-id. `bij` krijgt
    /// `Verbonden { van }` (seintje `verbonden`), `FouteCode`, `NieuweCode` en `Verbroken`.
    pub fn wacht(&self, klus: &Klus, bij: &dyn Fn(direct::Gebeurtenis)) -> Result<String> {
        fs::create_dir_all(&self.wortel)?;
        let (sessie, _) = self.ontvanger.ontvang(&self.apparaat, &self.wortel, &klus.uitpak_opties(), bij)?;
        Ok(sessie)
    }
}

/// Lees een stroom helemaal leeg en controleer dat hij netjes eindigde.
fn leeg<R: Read>(r: &mut R) -> Result<()> {
    io::copy(r, &mut io::sink())?;
    Ok(())
}

/// Haal een zending op van de relay met de code die de gebruiker intypte.
pub fn ontvang_internet(code: &str, relay: &Relay, wortel: &Path, klus: &Klus) -> Result<String> {
    let code = InternetCode::lees(code).map_err(|_| {
        melding(
            "Deze code klopt niet. Een internetcode heeft 20 tekens, zoals ABCDE-12345-FGHJK-67890.",
            "This code is not valid. An internet code has 20 characters, like ABCDE-12345-FGHJK-67890.",
        )
    })?;
    klus.meld("ontvangen", None, Some(Tekst::new("Zending zoeken...", "Looking for the transfer...")), 0, 0);
    let mut o = internet::Ophaler::new(relay.clone(), &code, klus.stop.clone(), Duration::from_secs(180))?;
    let (sessie, map) = route::nieuwe_sessie(wortel)?;
    bundel::pak_uit(&mut o, &map, &klus.uitpak_opties())?;
    leeg(&mut o)?;
    if !o.compleet() {
        anyhow::bail!("zending niet compleet");
    }
    let _ = o.wis();
    Ok(sessie)
}

/// Open een `.hop`-bestand en pak het uit.
pub fn ontvang_bestand(pad: &Path, wachtwoord: &str, wortel: &Path, klus: &Klus) -> Result<String> {
    let mut o = bestand::open(pad, wachtwoord)?;
    let (sessie, map) = route::nieuwe_sessie(wortel)?;
    bundel::pak_uit(&mut o, &map, &klus.uitpak_opties())?;
    leeg(&mut o)?;
    if !o.klaar() {
        return Err(melding(
            "Dit bestand is niet compleet. Maak het opnieuw op het oude apparaat.",
            "This file is not complete. Make it again on the old device.",
        ));
    }
    Ok(sessie)
}

/// Wat er binnen is, voor het scherm "Wat er komt".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ontvangst {
    pub bron: Apparaat,
    /// Uit `plan.json`, zonder `meta`. De dekking voor dit OS staat in `naar_mac`/`naar_windows`.
    pub onderdelen: Vec<Onderdeel>,
    /// Programma's die dicht moeten voordat het neerzetten begint (volgens de herstellers).
    pub sluit_eerst: Vec<String>,
    /// Komt er een beheerdersvraag? Waar als een onderdeel `Toestemming::Beheerder` vraagt
    /// of de inpakker `"beheerder": true` in de `meta` van zijn `OnderdeelInhoud` zette.
    pub beheerder: bool,
    /// Onderdelen die op het oude apparaat niet ingepakt konden worden.
    pub mislukt: Vec<(String, Tekst)>,
}

/// Lees wat er in een ontvangen sessiemap zit.
pub fn ontvangst(sessiemap: &Path, herstellers: &[Box<dyn Hersteller>]) -> Result<Ontvangst> {
    let plan = bundel::lees_plan(sessiemap)?;
    let manifest = bundel::lees_manifest(sessiemap)?;
    let mut sluit = vec![];
    let mut beheerder = plan.onderdelen.iter().any(|o| o.vraagt.contains(&Toestemming::Beheerder));
    for i in &manifest.onderdelen {
        if i.meta.get("beheerder").and_then(|b| b.as_bool()).unwrap_or(false) {
            beheerder = true;
        }
        if let Some(h) = herstellers.iter().find(|h| h.codes().contains(&i.code.as_str())) {
            if let Ok(namen) = catch_unwind(AssertUnwindSafe(|| h.sluit_eerst(i))) {
                for n in namen {
                    if !sluit.contains(&n) {
                        sluit.push(n);
                    }
                }
            }
        }
    }
    Ok(Ontvangst { bron: plan.bron, onderdelen: plan.onderdelen, sluit_eerst: sluit, beheerder, mislukt: manifest.mislukt })
}

// ── Neerzetten ──

/// Waar en hoe er neergezet wordt.
pub struct Doel {
    pub apparaat: Apparaat,
    /// Thuismap op het doel (in tests een tijdelijke map).
    pub thuis: PathBuf,
    /// Map voor programma's ("/Applications"; tests een tijdelijke map).
    pub programmas: PathBuf,
    /// Terugzetmap van deze sessie.
    pub terugmap: PathBuf,
    pub uitvoerder: Arc<dyn Uitvoerder>,
    /// Proefstand voor herstellers (tests).
    pub proef: bool,
    /// Taal van de beheerdersvraag en het verslag.
    pub nl: bool,
}

impl Doel {
    /// Het echte doel: dit apparaat, de terugzetmap van de sessie, echte opdrachten.
    pub fn echt(apparaat: Apparaat, sessie: &str, nl: bool) -> Result<Doel> {
        if !route::geldige_sessie(sessie) {
            anyhow::bail!("ongeldige sessie");
        }
        Ok(Doel {
            thuis: apparaat.thuis.clone(),
            programmas: match apparaat.os {
                Os::Mac => PathBuf::from("/Applications"),
                Os::Windows => PathBuf::from(r"C:\Program Files"),
            },
            terugmap: terug_map().join(sessie),
            apparaat,
            uitvoerder: Arc::new(Echt),
            proef: false,
            nl,
        })
    }
}

/// Het verslag na het neerzetten (SPEC 6). Staat ook als `verslag.json` in de sessiemap.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Verslag {
    pub sessie: String,
    pub bron: Apparaat,
    pub doel: Apparaat,
    pub uitkomsten: Vec<Uitkomst>,
    /// Alle stappen die de gebruiker nog zelf moet doen, zonder dubbele.
    pub handmatig: Vec<Stap>,
    pub seconden: u64,
}

/// Volgorde van neerzetten (SPEC 3.4).
pub const VOLGORDE: [Soort; 7] =
    [Soort::Apps, Soort::AppGegevens, Soort::Browsers, Soort::Sleutels, Soort::Systeem, Soort::Ontwikkelaar, Soort::Bestanden];

fn rang(s: Soort) -> usize {
    VOLGORDE.iter().position(|v| *v == s).unwrap_or(VOLGORDE.len())
}

fn mislukt(id: &str, reden: Tekst) -> Uitkomst {
    Uitkomst { id: id.to_string(), status: Status::Mislukt, regels: vec![reden], handmatig: vec![] }
}

/// Zet de gekozen onderdelen van een ontvangen sessie neer, in de volgorde van SPEC 3.4,
/// daarna alle beheerdersstappen samen (één wachtwoordvraag) en de `na`-opdrachten.
/// Een hersteller die faalt of in paniek raakt, wordt `Mislukt` met de reden; de rest gaat door.
/// Een lege `keuze` betekent alles. Werkt op `ontvangen_map()/<sessie>`; zie `neerzetten_in`.
pub fn neerzetten(sessie: &str, keuze: &[String], herstellers: &[Box<dyn Hersteller>], doel: &Doel, klus: &Klus) -> Result<Verslag> {
    neerzetten_in(&sessie_map(sessie)?, sessie, keuze, herstellers, doel, klus)
}

/// Als `neerzetten`, met de sessiemap expliciet (tests).
pub fn neerzetten_in(
    sessiemap: &Path,
    sessie: &str,
    keuze: &[String],
    herstellers: &[Box<dyn Hersteller>],
    doel: &Doel,
    klus: &Klus,
) -> Result<Verslag> {
    let begin = Instant::now();
    let manifest = bundel::lees_manifest(sessiemap)?;
    let gekozen = |id: &str| keuze.is_empty() || keuze.iter().any(|k| k == id);
    let mut lijst: Vec<&OnderdeelInhoud> = manifest.onderdelen.iter().filter(|i| gekozen(&i.id)).collect();
    lijst.sort_by_key(|i| rang(i.soort)); // stabiel: binnen een groep de volgorde van het manifest

    let mut h = Herstel::new(
        doel.apparaat.clone(),
        manifest.bron.clone(),
        doel.thuis.clone(),
        doel.programmas.clone(),
        doel.terugmap.clone(),
        doel.uitvoerder.clone(),
    );
    h.proef = doel.proef;
    h.melder = klus.melder.clone();
    h.stop = klus.stop.clone();
    fs::create_dir_all(&doel.terugmap)?;

    let mut uitkomsten: Vec<Uitkomst> = vec![];
    for (id, reden) in &manifest.mislukt {
        if gekozen(id) {
            uitkomsten.push(mislukt(id, reden.clone()));
        }
    }
    let totaal = lijst.len() as u64 + 1;
    for (n, i) in lijst.iter().enumerate() {
        if klus.gestopt() {
            uitkomsten.push(Uitkomst {
                id: i.id.clone(),
                status: Status::Overgeslagen,
                regels: vec![Tekst::new("Gestopt voordat dit aan de beurt was.", "Stopped before this was done.")],
                handmatig: vec![],
            });
            continue;
        }
        klus.meld("neerzetten", Some(&i.id), Some(i.naam.clone()), n as u64, totaal);
        let map = match veilig_relatief(&i.map) {
            Ok(rel) if i.map == bundel::onderdeel_map(&i.id) => sessiemap.join(rel),
            _ => {
                uitkomsten.push(mislukt(&i.id, Tekst::new("Dit onderdeel is beschadigd.", "This item is damaged.")));
                continue;
            }
        };
        let Some(hersteller) = herstellers.iter().find(|x| x.codes().contains(&i.code.as_str())) else {
            uitkomsten.push(mislukt(
                &i.id,
                Tekst::new("Deze versie van Hop kan dit nog niet neerzetten.", "This version of Hop can't place this yet."),
            ));
            continue;
        };
        let u = match catch_unwind(AssertUnwindSafe(|| hersteller.neerzetten(i, &map, &mut h))) {
            Ok(Ok(mut u)) => {
                u.id = i.id.clone();
                u
            }
            Ok(Err(e)) => mislukt(&i.id, als_tekst(&e)),
            Err(_) => mislukt(&i.id, Tekst::new("Dit kon niet worden neergezet.", "This could not be placed.")),
        };
        uitkomsten.push(u);
    }

    let stappen = h.beheerder_stappen();
    if !stappen.is_empty() && !klus.gestopt() {
        klus.meld(
            "neerzetten",
            None,
            Some(Tekst::new("De laatste stappen vragen je wachtwoord", "The last steps need your password")),
            totaal - 1,
            totaal,
        );
        let uit = voer_beheer_uit(&stappen, doel);
        for (stap, r) in stappen.iter().zip(uit) {
            if let Err(reden) = r {
                if let Some(u) = uitkomsten.iter_mut().find(|u| u.id == stap.onderdeel) {
                    if u.status == Status::Gelukt {
                        u.status = Status::Deels;
                    }
                    u.regels.push(Tekst::new(
                        format!("Niet gelukt: {} ({})", stap.wat.nl, reden.nl),
                        format!("Not done: {} ({})", stap.wat.en, reden.en),
                    ));
                }
            }
        }
    }
    for opdracht in h.na_opdrachten() {
        if let Some((prog, args)) = opdracht.split_first() {
            let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            let _ = doel.uitvoerder.draai(prog, &a, None);
        }
    }
    let mut handmatig: Vec<Stap> = vec![];
    for u in &uitkomsten {
        for s in &u.handmatig {
            if !handmatig.contains(s) {
                handmatig.push(s.clone());
            }
        }
    }
    let verslag = Verslag {
        sessie: sessie.to_string(),
        bron: manifest.bron.clone(),
        doel: doel.apparaat.clone(),
        uitkomsten,
        handmatig,
        seconden: begin.elapsed().as_secs(),
    };
    let _ = fs::write(sessiemap.join("verslag.json"), serde_json::to_vec_pretty(&verslag)?);
    klus.meld("neerzetten", None, None, totaal, totaal);
    Ok(verslag)
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Een Windows-opdrachtregel uit losse argumenten, volgens de regels van
/// CommandLineToArgvW (zoals elk gewoon Windows-programma hem weer opsplitst).
pub fn windows_opdrachtregel(args: &[String]) -> String {
    let mut uit = String::new();
    for (n, a) in args.iter().enumerate() {
        if n > 0 {
            uit.push(' ');
        }
        if !a.is_empty() && !a.contains([' ', '\t', '\n', '\x0b', '"']) {
            uit.push_str(a);
            continue;
        }
        uit.push('"');
        let mut schuin = 0usize;
        for c in a.chars() {
            match c {
                '\\' => schuin += 1,
                '"' => {
                    uit.extend(std::iter::repeat_n('\\', schuin * 2 + 1));
                    uit.push('"');
                    schuin = 0;
                }
                c => {
                    uit.extend(std::iter::repeat_n('\\', schuin));
                    schuin = 0;
                    uit.push(c);
                }
            }
        }
        uit.extend(std::iter::repeat_n('\\', schuin * 2));
        uit.push('"');
    }
    uit
}

/// Base64 van UTF-16LE, voor `powershell.exe -EncodedCommand`.
pub fn ps_gecodeerd(opdracht: &str) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes: Vec<u8> = opdracht.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let mut uit = String::new();
    for blok in bytes.chunks(3) {
        let b = [blok[0], *blok.get(1).unwrap_or(&0), *blok.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= blok.len() {
                uit.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                uit.push('=');
            }
        }
    }
    uit
}

fn applescript_tekst(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Voer alle beheerdersstappen samen uit met één wachtwoordvraag. Geeft per stap
/// `Ok` of de reden. Mac: één `osascript ... with administrator privileges` die een
/// shellscript draait; Windows: één verhoogde PowerShell (`Start-Process -Verb RunAs
/// -Wait`) die een scriptbestand draait. Elke stap schrijft zijn uitkomst naar een bestand.
pub fn voer_beheer_uit(stappen: &[herstel::BeheerderStap], doel: &Doel) -> Vec<Result<(), Tekst>> {
    let map = doel.terugmap.join("beheer");
    let _ = fs::create_dir_all(&map);
    let uitkomst = |i: usize| map.join(format!("uitkomst-{i}"));
    for i in 0..stappen.len() {
        let _ = fs::remove_file(uitkomst(i));
    }
    let gestart = match doel.apparaat.os {
        Os::Mac => {
            let mut script = String::from("#!/bin/sh\n# Gemaakt door Hop: stappen die beheerdersrechten vragen.\n");
            for (i, s) in stappen.iter().enumerate() {
                let regel: Vec<String> = s.opdracht.iter().map(|a| sh_quote(a)).collect();
                script.push_str(&format!("{} </dev/null; echo $? > {}\n", regel.join(" "), sh_quote(&uitkomst(i).to_string_lossy())));
            }
            let pad = map.join("beheer.sh");
            if fs::write(&pad, script).is_err() {
                None
            } else {
                let vraag = if doel.nl {
                    "Hop zet de laatste onderdelen neer en heeft daarvoor één keer je wachtwoord nodig."
                } else {
                    "Hop is placing the last items and needs your password once."
                };
                let opdracht = format!(
                    "do shell script {} with administrator privileges with prompt {}",
                    applescript_tekst(&format!("/bin/sh {}", sh_quote(&pad.to_string_lossy()))),
                    applescript_tekst(vraag)
                );
                Some(doel.uitvoerder.draai("osascript", &["-e", &opdracht], None))
            }
        }
        Os::Windows => {
            // Windows PowerShell 5.1 (staat op elke Windows 10 en 11). Elke stap start via
            // ProcessStartInfo met een kant-en-klare opdrachtregel, zodat aanhalingstekens in
            // argumenten niet door PowerShell worden verbouwd.
            let mut script = String::from(
                "# Gemaakt door Hop: stappen die beheerdersrechten vragen.\r\n$ErrorActionPreference = 'Continue'\r\n",
            );
            for (i, s) in stappen.iter().enumerate() {
                let Some((prog, args)) = s.opdracht.split_first() else { continue };
                script.push_str(&format!(
                    "$si = New-Object System.Diagnostics.ProcessStartInfo\r\n\
                     $si.FileName = {}\r\n\
                     $si.Arguments = {}\r\n\
                     $si.UseShellExecute = $false\r\n\
                     $si.CreateNoWindow = $true\r\n\
                     try {{ $p = [System.Diagnostics.Process]::Start($si); $p.WaitForExit(); $c = $p.ExitCode }} catch {{ $c = 1 }}\r\n\
                     Set-Content -LiteralPath {} -Value $c\r\n",
                    ps_quote(prog),
                    ps_quote(&windows_opdrachtregel(args)),
                    ps_quote(&uitkomst(i).to_string_lossy())
                ));
            }
            let pad = map.join("beheer.ps1");
            // Met BOM: PowerShell 5.1 leest een script zonder BOM in de ANSI-codetabel.
            let mut bytes = vec![0xEF, 0xBB, 0xBF];
            bytes.extend_from_slice(script.as_bytes());
            if fs::write(&pad, bytes).is_err() {
                None
            } else {
                let opdracht = format!(
                    "Start-Process -FilePath powershell.exe -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList {}",
                    ["'-NoProfile'", "'-ExecutionPolicy'", "'Bypass'", "'-File'", &ps_quote(&format!("\"{}\"", pad.to_string_lossy()))].join(",")
                );
                let gecodeerd = ps_gecodeerd(&opdracht);
                Some(doel.uitvoerder.draai(
                    "powershell.exe",
                    &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-EncodedCommand", &gecodeerd],
                    None,
                ))
            }
        }
    };
    let geweigerd = match &gestart {
        Some(Ok(u)) if !u.ok() => {
            let f = u.fout();
            if f.contains("-128") || f.contains("canceled") || f.contains("geannuleerd") || f.contains("cancelled") {
                Some(Tekst::new("je gaf geen toestemming", "you did not give permission"))
            } else {
                Some(Tekst::new("de beheerdersvraag lukte niet", "the administrator request failed"))
            }
        }
        Some(Err(_)) | None => Some(Tekst::new("de beheerdersvraag lukte niet", "the administrator request failed")),
        _ => None,
    };
    (0..stappen.len())
        .map(|i| match fs::read_to_string(uitkomst(i)).ok().and_then(|t| t.trim().parse::<i32>().ok()) {
            Some(0) => Ok(()),
            Some(c) => Err(Tekst::new(format!("foutcode {c}"), format!("error code {c}"))),
            None => Err(geweigerd.clone().unwrap_or_else(|| Tekst::new("niet uitgevoerd", "not run"))),
        })
        .collect()
}

/// Draai een sessie terug ("Ongedaan maken"). Geeft de regels die niet lukten.
pub fn terugdraaien(sessie: &str, uit: &dyn Uitvoerder) -> Result<Vec<String>> {
    if !route::geldige_sessie(sessie) {
        anyhow::bail!("ongeldige sessie");
    }
    terugdraaien_in(&terug_map().join(sessie), uit)
}

/// Als `terugdraaien`, met de terugzetmap expliciet (tests).
pub fn terugdraaien_in(terugmap: &Path, uit: &dyn Uitvoerder) -> Result<Vec<String>> {
    if !terugmap.join("terug.json").exists() {
        return Err(melding("Er is niets om ongedaan te maken.", "There is nothing to undo."));
    }
    // `herstel::terugdraaien` ziet alleen of een tegen-opdracht kon starten; een opdracht
    // die met een foutcode stopt (een programma dat niet weg wilde) telt hier ook als niet gelukt.
    let nagekeken = Nagekeken { binnen: uit, mis: std::sync::Mutex::new(vec![]) };
    let mut fouten = herstel::terugdraaien(terugmap, &nagekeken)?;
    fouten.extend(nagekeken.mis.into_inner().unwrap_or_default());
    Ok(fouten)
}

struct Nagekeken<'a> {
    binnen: &'a dyn Uitvoerder,
    mis: std::sync::Mutex<Vec<String>>,
}

impl Uitvoerder for Nagekeken<'_> {
    fn draai(&self, prog: &str, args: &[&str], invoer: Option<&[u8]>) -> Result<crate::uitvoer::Uitvoer> {
        let u = self.binnen.draai(prog, args, invoer)?;
        if !u.ok() {
            if let Ok(mut m) = self.mis.lock() {
                m.push(format!("{prog} {}: foutcode {} {}", args.join(" "), u.code, u.fout().trim()).trim_end().to_string());
            }
        }
        Ok(u)
    }
}

// ── Verslag als html ──

fn html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Het verslag als zelfstandige html-pagina. `namen`: id naar naam (uit het manifest).
pub fn verslag_html(v: &Verslag, namen: &HashMap<String, Tekst>, nl: bool) -> String {
    let t = |x: &Tekst| if nl { x.nl.clone() } else { x.en.clone() };
    let kies = |a: &str, b: &str| if nl { a.to_string() } else { b.to_string() };
    let mut s = String::new();
    s.push_str("<!doctype html>\n<html lang=\"");
    s.push_str(if nl { "nl" } else { "en" });
    s.push_str("\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">");
    s.push_str(&format!("<title>{}</title>", html(&kies("Verslag van Hop", "Hop report"))));
    s.push_str("<style>:root{color-scheme:light dark;--bg:#f7f5f0;--t:#1d1b18;--z:#6b665e;--l:#e4e0d8;--g:#2f7d4f;--d:#a46a00;--m:#b3261e}\
@media(prefers-color-scheme:dark){:root{--bg:#161513;--t:#f2efe9;--z:#a39d93;--l:#2c2a27;--g:#6fcf97;--d:#f2c14e;--m:#ff8a80}}\
body{margin:0;background:var(--bg);color:var(--t);font:16px/1.5 -apple-system,BlinkMacSystemFont,'Segoe UI',system-ui,sans-serif}\
main{max-width:760px;margin:0 auto;padding:32px 16px}h1{margin:0 0 4px}p.z{color:var(--z);margin:0 0 24px}\
h2{font-size:1.1rem;margin:28px 0 8px}ul{list-style:none;padding:0;margin:0}li{padding:10px 0;border-top:1px solid var(--l)}\
.s{font-weight:600}.gelukt{color:var(--g)}.deels{color:var(--d)}.mislukt{color:var(--m)}.overgeslagen{color:var(--z)}\
small{display:block;color:var(--z)}a{color:inherit}</style></head><body><main>");
    s.push_str(&format!("<h1>{}</h1>", html(&kies("Verslag van je verhuizing", "Your move report"))));
    s.push_str(&format!(
        "<p class=\"z\">{} {} {} {}</p>",
        html(&kies("Van", "From")),
        html(&v.bron.naam),
        html(&kies("naar", "to")),
        html(&v.doel.naam)
    ));
    if !v.handmatig.is_empty() {
        s.push_str(&format!("<h2>{}</h2><ul>", html(&kies("Nog zelf doen", "Still to do yourself"))));
        for st in &v.handmatig {
            s.push_str("<li>");
            s.push_str(&html(&t(&st.tekst)));
            if let Some(a) = &st.open {
                let knop = st.knop.as_ref().map(t).unwrap_or_else(|| kies("Openen", "Open"));
                s.push_str(&format!(" <a href=\"{}\">{}</a>", html(a), html(&knop)));
            }
            s.push_str("</li>");
        }
        s.push_str("</ul>");
    }
    s.push_str(&format!("<h2>{}</h2><ul>", html(&kies("Wat er gebeurde", "What happened"))));
    for u in &v.uitkomsten {
        let naam = namen.get(&u.id).map(t).unwrap_or_else(|| u.id.clone());
        let (klasse, status) = match u.status {
            Status::Gelukt => ("gelukt", kies("Gelukt", "Done")),
            Status::Deels => ("deels", kies("Deels", "Partly")),
            Status::Mislukt => ("mislukt", kies("Niet gelukt", "Failed")),
            Status::Overgeslagen => ("overgeslagen", kies("Overgeslagen", "Skipped")),
        };
        s.push_str(&format!("<li><span class=\"s {klasse}\">{}</span> {}", html(&status), html(&naam)));
        for r in &u.regels {
            s.push_str(&format!("<small>{}</small>", html(&t(r))));
        }
        s.push_str("</li>");
    }
    s.push_str("</ul></main></body></html>\n");
    s
}

/// Bewaar het verslag van een sessie als html. `doelmap` None: de map Documenten
/// (of de thuismap). Geeft het pad.
pub fn bewaar_verslag(sessie: &str, doelmap: Option<&Path>, nl: bool) -> Result<PathBuf> {
    let standaard;
    let doelmap = match doelmap {
        Some(m) => m,
        None => {
            let thuis = thuismap();
            standaard = if thuis.join("Documents").is_dir() { thuis.join("Documents") } else { thuis };
            &standaard
        }
    };
    bewaar_verslag_in(&sessie_map(sessie)?, doelmap, nl)
}

/// Als `bewaar_verslag`, met de sessiemap expliciet (tests).
pub fn bewaar_verslag_in(sessiemap: &Path, doelmap: &Path, nl: bool) -> Result<PathBuf> {
    let v: Verslag = serde_json::from_slice(&fs::read(sessiemap.join("verslag.json")).context("nog geen verslag")?)?;
    let namen: HashMap<String, Tekst> = bundel::lees_manifest(sessiemap)
        .map(|m| m.onderdelen.into_iter().map(|o| (o.id, o.naam)).collect())
        .unwrap_or_default();
    let pad = doelmap.join(format!("Hop-verslag-{}.html", v.sessie));
    fs::write(&pad, verslag_html(&v, &namen, nl))?;
    Ok(pad)
}

// ── Programma's die open zijn ──

fn procesnamen(uit: &dyn Uitvoerder) -> Vec<String> {
    match Os::huidig() {
        Os::Mac => uit
            .draai("ps", &["-axo", "comm="], None)
            .map(|u| {
                u.tekst()
                    .lines()
                    .map(|l| l.trim().rsplit('/').next().unwrap_or("").to_string())
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
        Os::Windows => uit
            .draai("tasklist", &["/FO", "CSV", "/NH"], None)
            .map(|u| {
                u.tekst()
                    .lines()
                    .filter_map(|l| l.split("\",\"").next().map(|n| n.trim_matches('"').to_string()))
                    .filter(|l| !l.is_empty())
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn zelfde_proces(proces: &str, naam: &str) -> bool {
    let p = proces.to_lowercase();
    let n = naam.to_lowercase();
    p == n || p == format!("{n}.exe") || p.trim_end_matches(".exe") == n.trim_end_matches(".exe")
}

/// Welke van deze programma's zijn open?
pub fn draaiende_apps(namen: &[String], uit: &dyn Uitvoerder) -> Vec<String> {
    let lopend = procesnamen(uit);
    namen.iter().filter(|n| lopend.iter().any(|p| zelfde_proces(p, n))).cloned().collect()
}

/// Sluit deze programma's netjes (Mac: AppleScript `quit`; Windows: venster sluiten met
/// `taskkill` zonder `/F`). Nooit hard doden. Wacht tot `wacht` en geeft wat nog open is.
pub fn sluit_apps(namen: &[String], uit: &dyn Uitvoerder, wacht: Duration) -> Vec<String> {
    let open = draaiende_apps(namen, uit);
    for n in &open {
        match Os::huidig() {
            Os::Mac => {
                let _ = uit.draai("osascript", &["-e", &format!("tell application {} to quit", applescript_tekst(n))], None);
            }
            Os::Windows => {
                let exe = if n.to_lowercase().ends_with(".exe") { n.clone() } else { format!("{n}.exe") };
                let _ = uit.draai("taskkill", &["/IM", &exe], None);
            }
        }
    }
    let eind = Instant::now() + wacht;
    loop {
        let nog = draaiende_apps(&open, uit);
        if nog.is_empty() || Instant::now() >= eind {
            return nog;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}
