//! Directe route: zelfde wifi, netwerkkabel, Thunderbolt- of USB-C-kabel.
//!
//! De ontvanger luistert op TCP (willekeurige poort, alle netwerkkaarten, IPv4 en
//! IPv6) en meldt zich via mDNS als `_verhuis._tcp.local.` met TXT `naam`, `os`, `v`.
//! Link-local adressen (169.254.x.x van een Thunderbolt-brug of directe kabel) werken
//! gewoon: mDNS meldt ze en `verbind` probeert ze.
//!
//! Protocol, per verbinding:
//! 1. verzender: `"VERHUIS1"` + u16 lengte + SPAKE2-bericht (rol A);
//! 2. ontvanger: `"VERHUIS1"` + u16 lengte + SPAKE2-bericht (rol B);
//! 3. verzender: bewijs (32 bytes, HKDF van de gedeelde sleutel);
//! 4. ontvanger: 1 = goed + eigen bewijs (32), of 0 + pogingen over (1 byte; 0 = nieuwe code);
//! 5. verzender: bericht `Hallo { apparaat, zending }` (versleuteld, sleutel heen);
//! 6. ontvanger: bericht `Welkom { apparaat, compleet }` (sleutel terug): wat al binnen is;
//! 7. verzender: de bundelstroom (versleutelde frames, sleutel heen);
//! 8. ontvanger: bericht `Klaar { ok, fout }`.
//!
//! Valt de verbinding weg, dan blijft de ontvanger luisteren met dezelfde code. De
//! verzender verbindt opnieuw met dezelfde `zending`; de ontvanger pakt verder uit in
//! dezelfde sessiemap en noemt in stap 6 de bestanden die al compleet zijn.

use super::{geannuleerd, melding, nieuwe_sessie, Melding};
use crate::bundel::{self, Compleet, UitpakOpties, Uitgepakt};
use crate::crypto::{self, Handdruk, Ontsleutelaar, Rol, Sessiesleutels, Sleutel, Versleutelaar};
use crate::model::{Apparaat, Os, Tekst};
use anyhow::{bail, Context, Result};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const DIENST: &str = "_verhuis._tcp.local.";
const MAGIE: &[u8; 8] = b"VERHUIS1";
const AAD_STROOM: &[u8] = b"verhuis direct stroom v1";
const AAD_BERICHT: &[u8] = b"verhuis direct bericht v1";
/// Na zoveel foute codes maakt de ontvanger een nieuwe code.
pub const MAX_FOUT: u32 = 3;
const ZENDING_BESTAND: &str = ".zending";

#[derive(Serialize, Deserialize)]
struct Hallo {
    apparaat: Apparaat,
    zending: String,
}

#[derive(Serialize, Deserialize)]
struct Welkom {
    apparaat: Apparaat,
    compleet: Vec<Compleet>,
}

#[derive(Serialize, Deserialize)]
struct Klaar {
    ok: bool,
    fout: Option<Tekst>,
}

fn stuur_bericht<T: Serialize>(w: &mut impl Write, sleutel: &Sleutel, b: &T) -> Result<()> {
    let data = crypto::verzegel(sleutel, AAD_BERICHT, &serde_json::to_vec(b)?);
    w.write_all(&(data.len() as u32).to_be_bytes())?;
    w.write_all(&data)?;
    w.flush()?;
    Ok(())
}

fn lees_bericht<T: DeserializeOwned>(r: &mut impl Read, sleutel: &Sleutel) -> Result<T> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_be_bytes(len) as usize;
    if len > 256 << 20 {
        bail!("bericht te groot");
    }
    let mut data = vec![0u8; len];
    r.read_exact(&mut data)?;
    let klaar = crypto::open(sleutel, AAD_BERICHT, &data)?;
    Ok(serde_json::from_slice(&klaar)?)
}

fn stuur_spake(w: &mut impl Write, msg: &[u8]) -> io::Result<()> {
    w.write_all(MAGIE)?;
    w.write_all(&(msg.len() as u16).to_be_bytes())?;
    w.write_all(msg)?;
    w.flush()
}

fn lees_spake(r: &mut impl Read) -> Result<Vec<u8>> {
    let mut m = [0u8; 10];
    r.read_exact(&mut m)?;
    if &m[..8] != MAGIE {
        bail!("geen Verhuis aan de andere kant");
    }
    let len = u16::from_be_bytes([m[8], m[9]]) as usize;
    if len > 1024 {
        bail!("ongeldige handdruk");
    }
    let mut msg = vec![0u8; len];
    r.read_exact(&mut msg)?;
    Ok(msg)
}

fn stel_in(s: &TcpStream) {
    let _ = s.set_nodelay(true);
    let sock = socket2::SockRef::from(s);
    let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(20)).with_interval(Duration::from_secs(5));
    #[cfg(not(windows))]
    let ka = ka.with_retries(4);
    let _ = sock.set_tcp_keepalive(&ka);
    let _ = sock.set_recv_buffer_size(4 << 20);
    let _ = sock.set_send_buffer_size(4 << 20);
}

/// Sluit de verbinding zodra `stop` aangaat (zodat een blokkerende lees- of
/// schrijfactie meteen stopt). Stopt vanzelf als `klaar` aangaat.
fn waakhond(s: &TcpStream, stop: Arc<AtomicBool>) -> Arc<AtomicBool> {
    let klaar = Arc::new(AtomicBool::new(false));
    if let Ok(kloon) = s.try_clone() {
        let k = klaar.clone();
        std::thread::spawn(move || {
            while !k.load(Ordering::Relaxed) {
                if stop.load(Ordering::Relaxed) {
                    let _ = kloon.shutdown(Shutdown::Both);
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
    }
    klaar
}

// ── Ontvanger ──

/// Wat de ontvanger onderweg meldt.
#[derive(Debug, Clone)]
pub enum Gebeurtenis {
    /// Het oude apparaat is verbonden (code klopte).
    Verbonden { van: Apparaat },
    /// Iemand typte een verkeerde code; nog `over` pogingen.
    FouteCode { over: u32 },
    /// Na drie fouten: er is een nieuwe code.
    NieuweCode { code: String },
    /// De verbinding viel weg; we wachten tot het oude apparaat terugkomt.
    Verbroken,
}

/// Luistert op het netwerk en wacht op het oude apparaat.
pub struct Ontvanger {
    luisteraars: Vec<TcpListener>,
    pub poort: u16,
    code: Mutex<String>,
    mdns: Option<(mdns_sd::ServiceDaemon, String)>,
    pub naam: String,
}

impl Ontvanger {
    /// Begin met luisteren. `aankondigen` zet de mDNS-melding aan (uit in tests die
    /// alleen over 127.0.0.1 gaan). `poort` 0 kiest een vrije poort.
    pub fn start(apparaat: &Apparaat, poort: u16, aankondigen: bool) -> Result<Ontvanger> {
        let v4 = TcpListener::bind((Ipv4Addr::UNSPECIFIED, poort)).context("luisteren op het netwerk")?;
        let poort = v4.local_addr()?.port();
        let mut luisteraars = vec![v4];
        // IPv6 apart en alleen IPv6, zodat het op elk OS naast IPv4 kan.
        if let Ok(s) = socket2::Socket::new(socket2::Domain::IPV6, socket2::Type::STREAM, None) {
            let _ = s.set_only_v6(true);
            let adres: SocketAddr = (Ipv6Addr::UNSPECIFIED, poort).into();
            if s.bind(&adres.into()).is_ok() && s.listen(16).is_ok() {
                luisteraars.push(s.into());
            }
        }
        for l in &luisteraars {
            l.set_nonblocking(true)?;
        }
        let mut o = Ontvanger {
            luisteraars,
            poort,
            code: Mutex::new(crypto::nieuwe_cijfercode()),
            mdns: None,
            naam: apparaat.naam.clone(),
        };
        if aankondigen {
            o.mdns = kondig_aan(apparaat, poort).ok();
        }
        Ok(o)
    }

    /// De zescijferige code die het scherm groot toont.
    pub fn code(&self) -> String {
        self.code.lock().map(|c| c.clone()).unwrap_or_default()
    }

    /// Wordt dit apparaat via mDNS gemeld?
    pub fn aangekondigd(&self) -> bool {
        self.mdns.is_some()
    }

    /// Adressen om in te typen als zoeken niets vindt: IPv4 eerst, zonder loopback.
    pub fn adressen(&self) -> Vec<SocketAddr> {
        let mut v: Vec<SocketAddr> = eigen_adressen().into_iter().map(|ip| SocketAddr::new(ip, self.poort)).collect();
        v.sort_by_key(|a| adres_rang(&a.ip()));
        v
    }

    /// Het adres dat het scherm klein toont ("192.168.1.20:52341").
    pub fn adres(&self) -> String {
        self.adressen()
            .into_iter()
            .find(|a| a.is_ipv4())
            .map(|a| a.to_string())
            .unwrap_or_else(|| format!("127.0.0.1:{}", self.poort))
    }

    fn accepteer(&self, stop: &AtomicBool) -> Result<TcpStream> {
        loop {
            if stop.load(Ordering::Relaxed) {
                return Err(geannuleerd());
            }
            for l in &self.luisteraars {
                match l.accept() {
                    Ok((s, _)) => {
                        s.set_nonblocking(false)?;
                        stel_in(&s);
                        return Ok(s);
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(_) => {}
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Wacht op het oude apparaat en pak de bundel uit in een nieuwe sessiemap onder
    /// `wortel` (de ontvangen map). Blijft wachten na foute codes en verbroken
    /// verbindingen; stopt pas als de bundel compleet is, of bij `stop`.
    /// Geeft het sessie-id en wat er uitgepakt is.
    pub fn ontvang(
        &self,
        apparaat: &Apparaat,
        wortel: &Path,
        opties: &UitpakOpties,
        bij: &dyn Fn(Gebeurtenis),
    ) -> Result<(String, Uitgepakt)> {
        let mut fouten = 0u32;
        loop {
            let s = self.accepteer(&opties.stop)?;
            let hond = waakhond(&s, opties.stop.clone());
            let r = self.een_verbinding(&s, apparaat, wortel, opties, bij, &mut fouten);
            hond.store(true, Ordering::Relaxed);
            match r {
                Ok(Some(uit)) => return Ok(uit),
                Ok(None) => {}
                Err(e) => {
                    if opties.stop.load(Ordering::Relaxed) {
                        return Err(geannuleerd());
                    }
                    if !is_netwerkfout(&e) {
                        return Err(e);
                    }
                    bij(Gebeurtenis::Verbroken);
                }
            }
        }
    }

    /// Eén verbinding. `Ok(None)`: handdruk mislukt, wacht op de volgende.
    fn een_verbinding(
        &self,
        s: &TcpStream,
        apparaat: &Apparaat,
        wortel: &Path,
        opties: &UitpakOpties,
        bij: &dyn Fn(Gebeurtenis),
        fouten: &mut u32,
    ) -> Result<Option<(String, Uitgepakt)>> {
        // De handdruk moet snel; daarna geen leestijdgrens meer (keepalive vangt een dode lijn).
        s.set_read_timeout(Some(Duration::from_secs(20)))?;
        let mut r = BufReader::with_capacity(1 << 20, s.try_clone()?);
        let mut w = BufWriter::new(s.try_clone()?);
        // Fouten tijdens de handdruk (een poortscanner, een afgebroken poging) zijn stil.
        let handdruk = (|| -> Result<(Sessiesleutels, [u8; 32])> {
            let ander = lees_spake(&mut r)?;
            let hd = Handdruk::start(Rol::Ontvanger, &self.code());
            stuur_spake(&mut w, &hd.bericht)?;
            let sl = hd.af(&ander)?;
            let mut bewijs = [0u8; 32];
            r.read_exact(&mut bewijs)?;
            Ok((sl, bewijs))
        })();
        let (sl, bewijs) = match handdruk {
            Ok(x) => x,
            Err(_) => return Ok(None),
        };
        if !crypto::gelijk(&bewijs, &sl.bewijs_verzender) {
            *fouten += 1;
            let over = MAX_FOUT.saturating_sub(*fouten);
            w.write_all(&[0, over as u8])?;
            w.flush()?;
            if over == 0 {
                *fouten = 0;
                let nieuw = crypto::nieuwe_cijfercode();
                if let Ok(mut c) = self.code.lock() {
                    *c = nieuw.clone();
                }
                bij(Gebeurtenis::NieuweCode { code: nieuw });
            } else {
                bij(Gebeurtenis::FouteCode { over });
            }
            return Ok(None);
        }
        *fouten = 0;
        w.write_all(&[1])?;
        w.write_all(&sl.bewijs_ontvanger)?;
        w.flush()?;
        let hallo: Hallo = match lees_bericht(&mut r, &sl.heen) {
            Ok(h) => h,
            Err(_) => return Ok(None),
        };
        s.set_read_timeout(None)?;
        bij(Gebeurtenis::Verbonden { van: hallo.apparaat.clone() });
        let (sessie, map) = sessie_voor(wortel, &hallo.zending)?;
        let compleet = bundel::compleet_in(&map);
        stuur_bericht(&mut w, &sl.terug, &Welkom { apparaat: apparaat.clone(), compleet })?;
        let mut lezer = Ontsleutelaar::new(&mut r, &sl.heen, AAD_STROOM);
        let uit = bundel::pak_uit(&mut lezer, &map, opties)?;
        // Rest van de tar-stroom (nullen aan het eind) en het laatste frame lezen.
        io::copy(&mut lezer, &mut io::sink())?;
        if !lezer.klaar() {
            bail!(io::Error::new(io::ErrorKind::UnexpectedEof, "stroom afgekapt"));
        }
        stuur_bericht(&mut w, &sl.terug, &Klaar { ok: true, fout: None })?;
        let _ = fs::remove_file(map.join(ZENDING_BESTAND));
        Ok(Some((sessie, uit)))
    }
}

impl Drop for Ontvanger {
    fn drop(&mut self) {
        if let Some((d, naam)) = self.mdns.take() {
            let _ = d.unregister(&naam);
            let _ = d.shutdown();
        }
    }
}

/// Zoek de sessiemap van een eerdere poging met dezelfde zending, of maak een nieuwe.
fn sessie_voor(wortel: &Path, zending: &str) -> Result<(String, PathBuf)> {
    if zending.len() == 32 && zending.chars().all(|c| c.is_ascii_hexdigit()) {
        if let Ok(rd) = fs::read_dir(wortel) {
            for e in rd.flatten() {
                if fs::read_to_string(e.path().join(ZENDING_BESTAND)).map(|z| z == zending).unwrap_or(false) {
                    return Ok((e.file_name().to_string_lossy().into_owned(), e.path()));
                }
            }
        }
    }
    let (id, map) = nieuwe_sessie(wortel)?;
    fs::write(map.join(ZENDING_BESTAND), zending)?;
    Ok((id, map))
}

/// Is dit een fout van de lijn (weggevallen, afgekapt, beschadigd onderweg)?
/// Dan wacht de ontvanger op een nieuwe poging; anders stopt hij.
pub fn is_netwerkfout(e: &anyhow::Error) -> bool {
    if e.chain().any(|c| c.is::<Melding>()) {
        return false;
    }
    e.chain().any(|c| c.is::<io::Error>() || c.is::<crypto::OntsleutelFout>())
}

fn kondig_aan(apparaat: &Apparaat, poort: u16) -> Result<(mdns_sd::ServiceDaemon, String)> {
    let d = mdns_sd::ServiceDaemon::new()?;
    let r: [u8; 4] = crypto::willekeurig();
    let instantie = format!("Verhuis-{}", hex::encode(r));
    let host = format!("verhuis-{}.local.", hex::encode(r));
    let mut naam = apparaat.naam.clone();
    while naam.len() > 200 {
        naam.pop();
    }
    let os = match apparaat.os {
        Os::Mac => "mac",
        Os::Windows => "windows",
    };
    let props = [("naam", naam.as_str()), ("os", os), ("v", "1")];
    let info = mdns_sd::ServiceInfo::new(DIENST, &instantie, &host, "", poort, &props[..])?.enable_addr_auto();
    let volledig = info.get_fullname().to_string();
    d.register(info)?;
    Ok((d, volledig))
}

/// De IP-adressen van dit apparaat (zonder loopback).
pub fn eigen_adressen() -> Vec<IpAddr> {
    if_addrs::get_if_addrs()
        .map(|v| v.into_iter().filter(|i| !i.is_loopback()).map(|i| i.ip()).collect())
        .unwrap_or_default()
}

/// Volgorde om adressen te proberen: gewoon IPv4, link-local IPv4, IPv6, link-local IPv6.
fn adres_rang(ip: &IpAddr) -> u8 {
    match ip {
        IpAddr::V4(a) if a.is_loopback() => 4,
        IpAddr::V4(a) if a.is_link_local() => 1,
        IpAddr::V4(_) => 0,
        IpAddr::V6(a) if (a.segments()[0] & 0xffc0) == 0xfe80 => 3,
        IpAddr::V6(_) => 2,
    }
}

// ── Zoeken ──

/// Een ontvanger in de buurt.
#[derive(Debug, Clone, Serialize)]
pub struct Gevonden {
    /// Stabiel zolang de ontvanger luistert (de mDNS-naam).
    pub id: String,
    pub naam: String,
    pub os: Option<Os>,
    /// Eerste adres, voor het scherm ("192.168.1.20:52341").
    pub adres: String,
    #[serde(skip)]
    pub adressen: Vec<SocketAddr>,
}

#[derive(Debug, Clone)]
pub enum Zoekbericht {
    Gevonden(Gevonden),
    Weg(String),
}

fn bekend() -> &'static Mutex<HashMap<String, Gevonden>> {
    static B: OnceLock<Mutex<HashMap<String, Gevonden>>> = OnceLock::new();
    B.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Een eerder gevonden ontvanger op id (voor `verstuur_direct` met een id).
pub fn gevonden(id: &str) -> Option<Gevonden> {
    bekend().lock().ok()?.get(id).cloned()
}

/// Zoekt ontvangers in de buurt via mDNS.
pub struct Zoeker {
    daemon: mdns_sd::ServiceDaemon,
    kanaal: mdns_sd::Receiver<mdns_sd::ServiceEvent>,
}

impl Zoeker {
    pub fn start() -> Result<Zoeker> {
        let daemon = mdns_sd::ServiceDaemon::new()?;
        let kanaal = daemon.browse(DIENST)?;
        Ok(Zoeker { daemon, kanaal })
    }

    /// Het volgende bericht, of None als er binnen `wacht` niets kwam.
    pub fn volgende(&self, wacht: Duration) -> Option<Zoekbericht> {
        let eind = Instant::now() + wacht;
        loop {
            let over = eind.checked_duration_since(Instant::now())?;
            match self.kanaal.recv_timeout(over).ok()? {
                mdns_sd::ServiceEvent::ServiceResolved(info) => {
                    let mut adressen: Vec<SocketAddr> =
                        info.get_addresses().iter().map(|ip| SocketAddr::new(*ip, info.get_port())).collect();
                    adressen.sort_by_key(|a| adres_rang(&a.ip()));
                    if adressen.is_empty() {
                        continue;
                    }
                    let os = match info.get_property_val_str("os") {
                        Some("mac") => Some(Os::Mac),
                        Some("windows") => Some(Os::Windows),
                        _ => None,
                    };
                    let g = Gevonden {
                        id: info.get_fullname().to_string(),
                        naam: info.get_property_val_str("naam").unwrap_or("Verhuis").to_string(),
                        os,
                        adres: adressen[0].to_string(),
                        adressen,
                    };
                    if let Ok(mut b) = bekend().lock() {
                        b.insert(g.id.clone(), g.clone());
                    }
                    return Some(Zoekbericht::Gevonden(g));
                }
                mdns_sd::ServiceEvent::ServiceRemoved(_, naam) => {
                    if let Ok(mut b) = bekend().lock() {
                        b.remove(&naam);
                    }
                    return Some(Zoekbericht::Weg(naam));
                }
                _ => {}
            }
        }
    }

    /// Zoek tot `stop` aangaat en meld alles aan `bij`.
    pub fn zoek(&self, stop: &AtomicBool, bij: &dyn Fn(Zoekbericht)) {
        while !stop.load(Ordering::Relaxed) {
            if let Some(b) = self.volgende(Duration::from_millis(250)) {
                bij(b);
            }
        }
    }
}

impl Drop for Zoeker {
    fn drop(&mut self) {
        let _ = self.daemon.stop_browse(DIENST);
        let _ = self.daemon.shutdown();
    }
}

/// Lees wat de gebruiker als ontvanger opgaf: een id van `Zoeker`, of "adres:poort".
pub fn adressen_voor(ontvanger: &str) -> Result<Vec<SocketAddr>> {
    if let Ok(a) = ontvanger.trim().parse::<SocketAddr>() {
        return Ok(vec![a]);
    }
    if let Some(g) = gevonden(ontvanger) {
        return Ok(g.adressen);
    }
    Err(melding(
        "Ik kan het nieuwe apparaat niet meer vinden. Kijk of Verhuis daar nog openstaat.",
        "I can't find the new device anymore. Check that Verhuis is still open there.",
    ))
}

// ── Verzender ──

/// De ontvanger was niet te bereiken (geen verbinding mogelijk op een van de adressen).
#[derive(Debug, Clone, Copy)]
pub struct Onbereikbaar;
impl std::fmt::Display for Onbereikbaar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ontvanger niet bereikbaar")
    }
}

/// Een verbinding met de ontvanger na een geslaagde handdruk.
pub struct Verbinding {
    stroom: TcpStream,
    lezer: BufReader<TcpStream>,
    sleutels: Sessiesleutels,
    /// Het nieuwe apparaat.
    pub ontvanger: Apparaat,
    /// Wat de ontvanger al compleet heeft (hervatten).
    pub compleet: Vec<Compleet>,
}

/// Verbind met de ontvanger en doe de handdruk. `zending` is een willekeurig id (32 hex)
/// dat bij opnieuw verbinden hetzelfde blijft, zodat de ontvanger kan hervatten.
pub fn verbind(adressen: &[SocketAddr], code: &str, apparaat: &Apparaat, zending: &str, stop: &AtomicBool) -> Result<Verbinding> {
    let mut laatste = None;
    let mut stroom = None;
    for a in adressen {
        if stop.load(Ordering::Relaxed) {
            return Err(geannuleerd());
        }
        match TcpStream::connect_timeout(a, Duration::from_secs(4)) {
            Ok(s) => {
                stroom = Some(s);
                break;
            }
            Err(e) => laatste = Some(e),
        }
    }
    let s = stroom.ok_or_else(|| {
        let _ = laatste;
        melding(
            "Ik kan het nieuwe apparaat niet bereiken. Kijk of ze op hetzelfde netwerk zitten.",
            "I can't reach the new device. Check that both are on the same network.",
        )
        .context(Onbereikbaar)
    })?;
    stel_in(&s);
    s.set_read_timeout(Some(Duration::from_secs(20)))?;
    let mut r = BufReader::with_capacity(1 << 20, s.try_clone()?);
    let mut w = BufWriter::new(s.try_clone()?);
    let hd = Handdruk::start(Rol::Verzender, code);
    stuur_spake(&mut w, &hd.bericht)?;
    let ander = lees_spake(&mut r)?;
    let sl = hd.af(&ander)?;
    w.write_all(&sl.bewijs_verzender)?;
    w.flush()?;
    let mut status = [0u8; 1];
    r.read_exact(&mut status)?;
    if status[0] != 1 {
        let mut over = [0u8; 1];
        let _ = r.read_exact(&mut over);
        return Err(if over[0] == 0 {
            melding(
                "De code klopte drie keer niet. Het nieuwe apparaat toont nu een nieuwe code.",
                "The code was wrong three times. The new device now shows a new code.",
            )
        } else {
            melding("Die code klopt niet. Kijk nog eens op het nieuwe apparaat.", "That code is not correct. Check the new device again.")
        });
    }
    let mut bewijs = [0u8; 32];
    r.read_exact(&mut bewijs)?;
    if !crypto::gelijk(&bewijs, &sl.bewijs_ontvanger) {
        bail!("ontvanger kon zich niet bewijzen");
    }
    stuur_bericht(&mut w, &sl.heen, &Hallo { apparaat: apparaat.clone(), zending: zending.to_string() })?;
    let welkom: Welkom = lees_bericht(&mut r, &sl.terug)?;
    s.set_read_timeout(None)?;
    Ok(Verbinding { stroom: s, lezer: r, sleutels: sl, ontvanger: welkom.apparaat, compleet: welkom.compleet })
}

impl Verbinding {
    /// Stuur de bundel. `vul` schrijft de bundelstroom in de versleutelde lijn.
    /// Keert terug als de ontvanger heeft bevestigd dat alles binnen is.
    pub fn verstuur(mut self, stop: Arc<AtomicBool>, vul: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
        let hond = waakhond(&self.stroom, stop.clone());
        let r = (|| {
            let w = BufWriter::with_capacity(1 << 20, self.stroom.try_clone()?);
            let mut v = Versleutelaar::new(w, &self.sleutels.heen, AAD_STROOM);
            vul(&mut v)?;
            let mut w = v.afsluiten()?;
            w.flush()?;
            let klaar: Klaar = lees_bericht(&mut self.lezer, &self.sleutels.terug)?;
            if !klaar.ok {
                let t = klaar.fout.unwrap_or_else(|| Tekst::new("Het nieuwe apparaat gaf een fout.", "The new device reported an error."));
                return Err(anyhow::Error::new(Melding(t)));
            }
            Ok(())
        })();
        hond.store(true, Ordering::Relaxed);
        if r.is_err() {
            let _ = self.stroom.shutdown(Shutdown::Both);
            if stop.load(Ordering::Relaxed) {
                return Err(geannuleerd());
            }
        }
        r
    }

    /// Verbreek de verbinding (voor tests van hervatten).
    pub fn verbreek(&self) {
        let _ = self.stroom.shutdown(Shutdown::Both);
    }
}
