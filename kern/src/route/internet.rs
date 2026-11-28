//! Route via internet: de relay op verhuis.aaltun.nl (Cloudflare Worker, R2).
//!
//! De bundelstroom gaat in delen van hooguit 16 MiB naar de relay. Elk deel is een
//! eigen versleutelde stroom (`crypto::Versleutelaar`) met aad `"verhuis internet v1"`
//! en als voorvoegsel `10 willekeurige bytes | laatste (1) | deelindex u64 BE (8)`.
//! De ontvanger controleert index en laatste-vlag, zodat de relay geen delen kan
//! verwisselen of weglaten. Zending-id en sleutel komen uit de code (`InternetCode`).

use super::{geannuleerd, melding};
use crate::crypto::{self, InternetCode, Ontsleutelaar, Sleutel, Versleutelaar, VOORVOEGSEL};
use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::io::{self, Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Adres van de relay. Te vervangen met de omgevingsvariabele `VERHUIS_RELAY`.
pub const RELAY: &str = "https://verhuis.aaltun.nl";
/// Reserve-adres op workers.dev (zelfde Worker).
pub const RELAY_RESERVE: &str = "https://verhuis-site.a-altun70.workers.dev";
/// Klare tekst per deel.
pub const DEEL: usize = 16 << 20;
/// Zoveel delen neemt de relay aan (net onder 25 GB).
pub const MAX_DELEN: u64 = 1489;
/// Grootste bundel via internet, in bytes klare tekst.
pub const GRENS: u64 = MAX_DELEN * DEEL as u64;
const AAD: &[u8] = b"verhuis internet v1";

/// Past een bundel van deze geschatte grootte via internet? (Met wat marge voor tar-koppen.)
pub fn past(grootte: u64) -> bool {
    grootte + grootte / 50 + (64 << 20) <= GRENS
}

fn te_groot() -> anyhow::Error {
    melding(
        "Dit is te veel voor internet (meer dan 25 GB). Kies Direct of Via een bestand.",
        "This is too much for the internet route (over 25 GB). Choose Direct or Via a file.",
    )
}

/// Verbinding met de relay.
#[derive(Clone)]
pub struct Relay {
    basis: String,
    http: reqwest::blocking::Client,
}

#[derive(Debug, Deserialize)]
pub struct Status {
    pub klaar: bool,
    pub delen: u64,
    pub grootte: u64,
    pub verloopt: String,
}

impl Relay {
    pub fn new(basis: &str) -> Result<Relay> {
        let http = reqwest::blocking::Client::builder()
            .connect_timeout(Duration::from_secs(20))
            .timeout(Duration::from_secs(600))
            .user_agent(concat!("Verhuis/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Relay { basis: basis.trim_end_matches('/').to_string(), http })
    }

    /// De relay uit `VERHUIS_RELAY`, anders `RELAY`.
    pub fn standaard() -> Result<Relay> {
        Relay::new(&std::env::var("VERHUIS_RELAY").unwrap_or_else(|_| RELAY.to_string()))
    }

    fn url(&self, id: &str, rest: &str) -> String {
        if rest.is_empty() {
            format!("{}/api/z/{id}", self.basis)
        } else {
            format!("{}/api/z/{id}/{rest}", self.basis)
        }
    }

    pub fn status(&self, id: &str) -> Result<Option<Status>> {
        let r = self.http.get(self.url(id, "")).send()?;
        match r.status().as_u16() {
            200 => Ok(Some(r.json()?)),
            404 => Ok(None),
            c => bail!("relay gaf {c}"),
        }
    }

    pub fn wis(&self, id: &str) -> Result<()> {
        let r = self.http.delete(self.url(id, "")).send()?;
        match r.status().as_u16() {
            200 | 404 => Ok(()),
            c => bail!("relay gaf {c}"),
        }
    }
}

/// Hoe vaak en hoe lang opnieuw proberen.
fn wachttijd(poging: u32) -> Duration {
    Duration::from_secs([1u64, 2, 4, 8, 15, 30, 30][poging.min(6) as usize])
}

fn wacht(d: Duration, stop: &AtomicBool) -> Result<()> {
    let eind = Instant::now() + d;
    while Instant::now() < eind {
        if stop.load(Ordering::Relaxed) {
            return Err(geannuleerd());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(())
}

fn voorvoegsel(n: u64, laatste: bool) -> [u8; VOORVOEGSEL] {
    let mut v = [0u8; VOORVOEGSEL];
    let r: [u8; 10] = crypto::willekeurig();
    v[..10].copy_from_slice(&r);
    v[10] = laatste as u8;
    v[11..].copy_from_slice(&n.to_be_bytes());
    v
}

/// Versleutel één deel.
pub fn verzegel_deel(sleutel: &Sleutel, n: u64, laatste: bool, data: &[u8]) -> Vec<u8> {
    let mut v = Versleutelaar::met_voorvoegsel(Vec::with_capacity(data.len() + 4096), sleutel, AAD, voorvoegsel(n, laatste));
    let _ = v.write_all(data);
    v.afsluiten().unwrap_or_default()
}

/// Ontsleutel één deel en controleer de index. Geeft (klare tekst, laatste).
pub fn open_deel(sleutel: &Sleutel, n: u64, data: &[u8]) -> Result<(Vec<u8>, bool)> {
    let mut o = Ontsleutelaar::new(data, sleutel, AAD);
    let mut uit = Vec::with_capacity(data.len());
    o.read_to_end(&mut uit).context("deel ontsleutelen")?;
    let v = o.voorvoegsel().context("leeg deel")?;
    let idx = u64::from_be_bytes(v[11..].try_into().unwrap_or_default());
    if idx != n {
        bail!("deel {n} heeft index {idx}");
    }
    Ok((uit, v[10] == 1))
}

/// Verstuurt een bundelstroom naar de relay. Schrijf erin en roep `afsluiten` aan.
/// `flush` stuurt wat er al is als los deel (gebruik het na `plan.json`, zodat de
/// ontvanger de zending meteen ziet).
pub struct Verzender {
    relay: Relay,
    id: String,
    sleutel: Sleutel,
    buf: Vec<u8>,
    n: u64,
    pub verstuurd: u64,
    stop: Arc<AtomicBool>,
}

impl Verzender {
    pub fn new(relay: Relay, code: &InternetCode, stop: Arc<AtomicBool>) -> Verzender {
        Verzender {
            relay,
            id: code.zending_id(),
            sleutel: code.sleutel(),
            buf: Vec::with_capacity(DEEL),
            n: 0,
            verstuurd: 0,
            stop,
        }
    }

    fn stuur(&mut self, laatste: bool) -> Result<()> {
        if self.n >= MAX_DELEN {
            return Err(te_groot());
        }
        let deel = verzegel_deel(&self.sleutel, self.n, laatste, &self.buf);
        let url = self.relay.url(&self.id, &self.n.to_string());
        let mut poging = 0u32;
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(geannuleerd());
            }
            let fout = match self.relay.http.put(&url).body(deel.clone()).send() {
                Ok(r) => match r.status().as_u16() {
                    200..=299 => break,
                    429 => {
                        return Err(melding(
                            "Je hebt vandaag al tien keer via internet verstuurd. Probeer het morgen opnieuw, of kies Direct of Via een bestand.",
                            "You already sent ten times via the internet today. Try again tomorrow, or choose Direct or Via a file.",
                        ))
                    }
                    413 => return Err(te_groot()),
                    c @ 400..=499 => bail!("relay weigerde deel {} ({c})", self.n),
                    c => format!("relay gaf {c}"),
                },
                Err(e) => e.to_string(),
            };
            poging += 1;
            if poging > 8 {
                return Err(melding(
                    "De verbinding met internet valt steeds weg. Probeer het later opnieuw.",
                    "The internet connection keeps dropping. Try again later.",
                ))
                .context(fout);
            }
            wacht(wachttijd(poging), &self.stop)?;
        }
        self.verstuurd += deel.len() as u64;
        self.n += 1;
        self.buf.clear();
        Ok(())
    }

    /// Stuur het laatste deel en meld de zending klaar. Geeft het aantal delen.
    pub fn afsluiten(mut self) -> Result<u64> {
        self.stuur(true)?;
        let body = serde_json::json!({"delen": self.n, "grootte": self.verstuurd});
        let url = self.relay.url(&self.id, "klaar");
        let mut poging = 0;
        loop {
            match self.relay.http.post(&url).json(&body).send() {
                Ok(r) if r.status().is_success() => return Ok(self.n),
                Ok(r) if r.status().as_u16() == 413 => return Err(te_groot()),
                Ok(r) if r.status().is_client_error() => bail!("relay weigerde klaar ({})", r.status()),
                _ => {}
            }
            poging += 1;
            if poging > 8 {
                bail!("relay bereikt klaar niet");
            }
            wacht(wachttijd(poging), &self.stop)?;
        }
    }
}

impl Write for Verzender {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        if self.buf.len() == DEEL {
            self.stuur(false).map_err(io::Error::other)?;
        }
        let n = data.len().min(DEEL - self.buf.len());
        self.buf.extend_from_slice(&data[..n]);
        Ok(n)
    }

    /// Stuurt wat er al is als los deel (niet het laatste).
    fn flush(&mut self) -> io::Result<()> {
        if !self.buf.is_empty() {
            self.stuur(false).map_err(io::Error::other)?;
        }
        Ok(())
    }
}

/// Haalt een zending op als `Read`. Wacht op delen die de verzender nog stuurt.
pub struct Ophaler {
    relay: Relay,
    id: String,
    sleutel: Sleutel,
    n: u64,
    buf: Vec<u8>,
    pos: usize,
    laatste: bool,
    stop: Arc<AtomicBool>,
    /// Zo lang wachten we op een volgend deel voordat we opgeven.
    pub geduld: Duration,
    pub opgehaald: u64,
}

impl Ophaler {
    /// Begin met ophalen. Wacht tot `geduld_begin` tot de zending bestaat (de
    /// verzender kan net bezig zijn); daarna "Deze code ken ik niet".
    pub fn new(relay: Relay, code: &InternetCode, stop: Arc<AtomicBool>, geduld_begin: Duration) -> Result<Ophaler> {
        let id = code.zending_id();
        let begin = Instant::now();
        let mut poging = 0;
        loop {
            match relay.status(&id) {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if begin.elapsed() >= geduld_begin {
                        return Err(melding(
                            "Deze code ken ik niet, of hij is verlopen. Kijk of je hem goed hebt overgenomen.",
                            "I don't know this code, or it has expired. Check that you copied it correctly.",
                        ));
                    }
                }
                Err(e) => {
                    poging += 1;
                    if poging > 8 {
                        return Err(melding(
                            "Ik kan de server niet bereiken. Kijk of je internet hebt.",
                            "I can't reach the server. Check your internet connection.",
                        ))
                        .context(e.to_string());
                    }
                }
            }
            wacht(Duration::from_secs(2), &stop)?;
        }
        Ok(Ophaler {
            relay,
            id,
            sleutel: code.sleutel(),
            n: 0,
            buf: vec![],
            pos: 0,
            laatste: false,
            stop,
            geduld: Duration::from_secs(30 * 60),
            opgehaald: 0,
        })
    }

    fn haal(&mut self) -> Result<()> {
        let url = self.relay.url(&self.id, &self.n.to_string());
        let begin = Instant::now();
        let mut fouten = 0u32;
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(geannuleerd());
            }
            match self.relay.http.get(&url).send() {
                Ok(r) if r.status().is_success() => match r.bytes() {
                    Ok(b) => {
                        let (data, laatste) = open_deel(&self.sleutel, self.n, &b)?;
                        self.opgehaald += b.len() as u64;
                        self.buf = data;
                        self.pos = 0;
                        self.laatste = laatste;
                        self.n += 1;
                        return Ok(());
                    }
                    Err(_) => fouten += 1,
                },
                Ok(r) if r.status().as_u16() == 404 => {
                    // Nog niet binnen, of de zending is weg.
                    match self.relay.status(&self.id) {
                        Ok(None) => {
                            return Err(melding(
                                "De zending is verlopen of gewist.",
                                "The transfer has expired or was deleted.",
                            ))
                        }
                        Ok(Some(s)) if s.klaar && self.n >= s.delen => {
                            bail!("zending is niet compleet (deel {} ontbreekt)", self.n)
                        }
                        _ => {}
                    }
                    if begin.elapsed() > self.geduld {
                        return Err(melding(
                            "Het oude apparaat stuurt al lang niets meer. Kijk of het nog aan staat.",
                            "The old device has not sent anything for a long time. Check that it is still on.",
                        ));
                    }
                }
                _ => fouten += 1,
            }
            if fouten > 8 {
                return Err(melding(
                    "De verbinding met internet valt steeds weg. Probeer het later opnieuw.",
                    "The internet connection keeps dropping. Try again later.",
                ));
            }
            wacht(if fouten > 0 { wachttijd(fouten) } else { Duration::from_secs(2) }, &self.stop)?;
        }
    }

    /// Wis de zending op de relay (na een geslaagde ontvangst).
    pub fn wis(&self) -> Result<()> {
        self.relay.wis(&self.id)
    }

    /// Is het laatste deel binnen?
    pub fn compleet(&self) -> bool {
        self.laatste && self.pos == self.buf.len()
    }
}

impl Read for Ophaler {
    fn read(&mut self, uit: &mut [u8]) -> io::Result<usize> {
        while self.pos == self.buf.len() {
            if self.laatste {
                return Ok(0);
            }
            self.haal().map_err(io::Error::other)?;
        }
        let n = uit.len().min(self.buf.len() - self.pos);
        uit[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}
