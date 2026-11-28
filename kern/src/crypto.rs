//! Versleuteling en sleutels van Verhuis. Van stroom K. Zie SPEC.md 3.2 en 3.3.
//!
//! ## Frames (STREAM-constructie)
//! Een versleutelde stroom begint met een willekeurig voorvoegsel van 19 bytes.
//! Daarna volgen frames: `lengte (u32, big endian)` plus de versleutelde bytes
//! (hooguit 1 MiB klare tekst plus 16 bytes tag). De nonce van XChaCha20-Poly1305
//! (24 bytes) is `voorvoegsel (19) || teller (u32 BE) || laatste (1 byte)`.
//! Zo faalt het ontsleutelen als frames verwisseld, weggelaten of afgekapt zijn,
//! of als de stroom eindigt zonder frame met de laatste-vlag.
//!
//! ## Sleutels
//! - Direct: SPAKE2 met de zescijferige code (`Handdruk`), plus sleutelbevestiging.
//! - Bestand: Argon2id over het wachtwoord met een zout in de kop (`sleutel_uit_wachtwoord`).
//! - Internet: HKDF-SHA256 over de genormaliseerde code van 20 tekens (`InternetCode`).

use anyhow::{anyhow, bail, Result};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rand::rngs::OsRng;
use rand::{Rng, RngCore};
use sha2::Sha256;
use std::io::{self, Read, Write};

/// Een symmetrische sleutel van 32 bytes.
pub type Sleutel = [u8; 32];

/// Grootste hoeveelheid klare tekst in één frame.
pub const FRAME: usize = 1 << 20;
/// Lengte van het willekeurige voorvoegsel aan het begin van een stroom.
pub const VOORVOEGSEL: usize = 19;
const TAG: usize = 16;

fn nonce(voorvoegsel: &[u8; VOORVOEGSEL], teller: u32, laatste: bool) -> XNonce {
    let mut n = [0u8; 24];
    n[..VOORVOEGSEL].copy_from_slice(voorvoegsel);
    n[VOORVOEGSEL..VOORVOEGSEL + 4].copy_from_slice(&teller.to_be_bytes());
    n[23] = laatste as u8;
    XNonce::from(n)
}

/// Schrijft een versleutelde stroom naar `binnen`. Roep altijd `afsluiten` aan:
/// zonder laatste frame weigert de lezer de stroom (afgekapt).
pub struct Versleutelaar<W: Write> {
    binnen: W,
    aead: XChaCha20Poly1305,
    voorvoegsel: [u8; VOORVOEGSEL],
    aad: Vec<u8>,
    teller: u32,
    buf: Vec<u8>,
    begonnen: bool,
}

impl<W: Write> Versleutelaar<W> {
    /// `aad` bindt de stroom aan zijn doel ("verhuis direct", "verhuis bestand").
    pub fn new(binnen: W, sleutel: &Sleutel, aad: &[u8]) -> Versleutelaar<W> {
        let mut voorvoegsel = [0u8; VOORVOEGSEL];
        OsRng.fill_bytes(&mut voorvoegsel);
        Self::met_voorvoegsel(binnen, sleutel, aad, voorvoegsel)
    }

    /// Met een vast voorvoegsel (internetdelen zetten er de deelindex in).
    pub fn met_voorvoegsel(binnen: W, sleutel: &Sleutel, aad: &[u8], voorvoegsel: [u8; VOORVOEGSEL]) -> Versleutelaar<W> {
        Versleutelaar {
            binnen,
            aead: XChaCha20Poly1305::new(sleutel.into()),
            voorvoegsel,
            aad: aad.to_vec(),
            teller: 0,
            buf: Vec::with_capacity(FRAME),
            begonnen: false,
        }
    }

    fn frame(&mut self, laatste: bool) -> io::Result<()> {
        if !self.begonnen {
            self.binnen.write_all(&self.voorvoegsel)?;
            self.begonnen = true;
        }
        let n = nonce(&self.voorvoegsel, self.teller, laatste);
        let ct = self
            .aead
            .encrypt(&n, Payload { msg: &self.buf, aad: &self.aad })
            .map_err(|_| io::Error::other("versleutelen mislukt"))?;
        self.binnen.write_all(&(ct.len() as u32).to_be_bytes())?;
        self.binnen.write_all(&ct)?;
        self.buf.clear();
        self.teller = self.teller.checked_add(1).ok_or_else(|| io::Error::other("stroom te lang"))?;
        Ok(())
    }

    /// Schrijft het laatste frame en geeft de onderliggende schrijver terug.
    pub fn afsluiten(mut self) -> io::Result<W> {
        self.frame(true)?;
        self.binnen.flush()?;
        Ok(self.binnen)
    }

    pub fn binnen_mut(&mut self) -> &mut W {
        &mut self.binnen
    }
}

impl<W: Write> Write for Versleutelaar<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        // Een vol frame gaat pas weg als er meer komt: dan weten we dat het niet het laatste is.
        if self.buf.len() == FRAME {
            self.frame(false)?;
        }
        let n = data.len().min(FRAME - self.buf.len());
        self.buf.extend_from_slice(&data[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.binnen.flush()
    }
}

/// Leest een versleutelde stroom. Geeft een fout bij afkappen, verwisselen of een
/// verkeerde sleutel. Leest nooit verder dan het laatste frame.
pub struct Ontsleutelaar<R: Read> {
    binnen: R,
    aead: XChaCha20Poly1305,
    voorvoegsel: Option<[u8; VOORVOEGSEL]>,
    aad: Vec<u8>,
    teller: u32,
    buf: Vec<u8>,
    pos: usize,
    klaar: bool,
}

impl<R: Read> Ontsleutelaar<R> {
    pub fn new(binnen: R, sleutel: &Sleutel, aad: &[u8]) -> Ontsleutelaar<R> {
        Ontsleutelaar {
            binnen,
            aead: XChaCha20Poly1305::new(sleutel.into()),
            voorvoegsel: None,
            aad: aad.to_vec(),
            teller: 0,
            buf: Vec::new(),
            pos: 0,
            klaar: false,
        }
    }

    /// Het voorvoegsel van de stroom (na het eerste lezen).
    pub fn voorvoegsel(&self) -> Option<[u8; VOORVOEGSEL]> {
        self.voorvoegsel
    }

    /// Lees en controleer het eerste frame alvast. Zo blijkt een verkeerd wachtwoord
    /// of een verkeerde sleutel meteen, voordat er iets wordt uitgepakt.
    pub fn begin(&mut self) -> io::Result<()> {
        if self.voorvoegsel.is_none() {
            self.volgend_frame()?;
        }
        Ok(())
    }

    /// Is het laatste frame gelezen?
    pub fn klaar(&self) -> bool {
        self.klaar
    }

    fn volgend_frame(&mut self) -> io::Result<()> {
        if self.voorvoegsel.is_none() {
            let mut v = [0u8; VOORVOEGSEL];
            lees_precies(&mut self.binnen, &mut v)?;
            self.voorvoegsel = Some(v);
        }
        let mut len = [0u8; 4];
        lees_precies(&mut self.binnen, &mut len)?;
        let len = u32::from_be_bytes(len) as usize;
        if !(TAG..=FRAME + TAG).contains(&len) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "ongeldig frame"));
        }
        let mut ct = vec![0u8; len];
        lees_precies(&mut self.binnen, &mut ct)?;
        let v = self.voorvoegsel.unwrap_or_default();
        // Eerst als gewoon frame proberen, dan als laatste frame.
        for laatste in [false, true] {
            let n = nonce(&v, self.teller, laatste);
            if let Ok(pt) = self.aead.decrypt(&n, Payload { msg: &ct, aad: &self.aad }) {
                self.buf = pt;
                self.pos = 0;
                self.klaar = laatste;
                self.teller = self.teller.wrapping_add(1);
                return Ok(());
            }
        }
        Err(io::Error::new(io::ErrorKind::InvalidData, OntsleutelFout))
    }
}

/// Fout bij ontsleutelen: verkeerde sleutel, of de gegevens zijn veranderd.
#[derive(Debug)]
pub struct OntsleutelFout;
impl std::fmt::Display for OntsleutelFout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ontsleutelen mislukt (verkeerde sleutel of beschadigde gegevens)")
    }
}
impl std::error::Error for OntsleutelFout {}

/// Is deze fout een mislukte ontsleuteling (verkeerd wachtwoord of beschadigd)?
pub fn is_ontsleutelfout(e: &(dyn std::error::Error + 'static)) -> bool {
    let mut huidig: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(f) = huidig {
        if f.is::<OntsleutelFout>() {
            return true;
        }
        if let Some(io) = f.downcast_ref::<io::Error>() {
            if io.get_ref().map(|b| b.is::<OntsleutelFout>()).unwrap_or(false) {
                return true;
            }
        }
        huidig = f.source();
    }
    false
}

fn lees_precies<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<()> {
    r.read_exact(buf).map_err(|e| {
        if e.kind() == io::ErrorKind::UnexpectedEof {
            io::Error::new(io::ErrorKind::UnexpectedEof, "stroom afgekapt")
        } else {
            e
        }
    })
}

impl<R: Read> Read for Ontsleutelaar<R> {
    fn read(&mut self, uit: &mut [u8]) -> io::Result<usize> {
        while self.pos == self.buf.len() {
            if self.klaar {
                return Ok(0);
            }
            self.volgend_frame()?;
        }
        let n = uit.len().min(self.buf.len() - self.pos);
        uit[..n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

/// Versleutel een klein bericht in één keer (een complete stroom).
pub fn verzegel(sleutel: &Sleutel, aad: &[u8], data: &[u8]) -> Vec<u8> {
    let mut v = Versleutelaar::new(Vec::with_capacity(data.len() + 64), sleutel, aad);
    // Schrijven naar een Vec faalt niet.
    let _ = v.write_all(data);
    v.afsluiten().unwrap_or_default()
}

/// Ontsleutel een bericht van `verzegel`.
pub fn open(sleutel: &Sleutel, aad: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let mut uit = vec![];
    Ontsleutelaar::new(data, sleutel, aad).read_to_end(&mut uit)?;
    Ok(uit)
}

/// HKDF-SHA256 zonder zout.
pub fn hkdf(ikm: &[u8], info: &[u8], uit: &mut [u8]) {
    let hk = Hkdf::<Sha256>::new(None, ikm);
    // Kan alleen falen bij een te lange uitvoer (> 8160 bytes).
    let _ = hk.expand(info, uit);
}

/// Vergelijk zonder te lekken via de tijd.
pub fn gelijk(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ── Direct: zescijferige code en SPAKE2 ──

/// Nieuwe zescijferige code voor de directe route, uit de toevalsbron van het OS.
pub fn nieuwe_cijfercode() -> String {
    format!("{:06}", OsRng.gen_range(0..1_000_000u32))
}

/// Laat alleen de cijfers over ("123 456" wordt "123456").
pub fn normaliseer_cijfercode(code: &str) -> String {
    code.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// De sleutels na een geslaagde handdruk.
pub struct Sessiesleutels {
    /// Van verzender naar ontvanger.
    pub heen: Sleutel,
    /// Van ontvanger naar verzender.
    pub terug: Sleutel,
    /// Bewijs van de verzender dat hij dezelfde sleutel heeft.
    pub bewijs_verzender: [u8; 32],
    /// Bewijs van de ontvanger.
    pub bewijs_ontvanger: [u8; 32],
}

/// Rol in de handdruk.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rol {
    Verzender,
    Ontvanger,
}

/// Eén kant van een SPAKE2-handdruk.
pub struct Handdruk {
    staat: spake2::Spake2<spake2::Ed25519Group>,
    /// Bericht dat naar de andere kant moet.
    pub bericht: Vec<u8>,
}

const ID_VERZENDER: &[u8] = b"verhuis verzender";
const ID_ONTVANGER: &[u8] = b"verhuis ontvanger";

impl Handdruk {
    pub fn start(rol: Rol, code: &str) -> Handdruk {
        let ww = spake2::Password::new(normaliseer_cijfercode(code).as_bytes());
        let (a, b) = (spake2::Identity::new(ID_VERZENDER), spake2::Identity::new(ID_ONTVANGER));
        let (staat, bericht) = match rol {
            Rol::Verzender => spake2::Spake2::<spake2::Ed25519Group>::start_a(&ww, &a, &b),
            Rol::Ontvanger => spake2::Spake2::<spake2::Ed25519Group>::start_b(&ww, &a, &b),
        };
        Handdruk { staat, bericht }
    }

    /// Rond af met het bericht van de andere kant. Of de code klopte blijkt pas
    /// uit de bewijzen (`Sessiesleutels::bewijs_*`).
    pub fn af(self, ander: &[u8]) -> Result<Sessiesleutels> {
        let k = self.staat.finish(ander).map_err(|e| anyhow!("handdruk mislukt: {e:?}"))?;
        let mut s = Sessiesleutels { heen: [0; 32], terug: [0; 32], bewijs_verzender: [0; 32], bewijs_ontvanger: [0; 32] };
        hkdf(&k, b"verhuis direct heen", &mut s.heen);
        hkdf(&k, b"verhuis direct terug", &mut s.terug);
        hkdf(&k, b"verhuis bewijs verzender", &mut s.bewijs_verzender);
        hkdf(&k, b"verhuis bewijs ontvanger", &mut s.bewijs_ontvanger);
        Ok(s)
    }
}

// ── Bestand: Argon2id ──

/// Parameters van Argon2id, staan in de kop van het bestand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Argon2Param {
    /// Geheugen in KiB.
    pub geheugen_kib: u32,
    pub rondes: u32,
    pub parallel: u32,
}

impl Default for Argon2Param {
    fn default() -> Self {
        Argon2Param { geheugen_kib: 64 * 1024, rondes: 3, parallel: 1 }
    }
}

/// Leid de sleutel af uit een wachtwoord. Weigert onredelijke parameters (uit een
/// vreemd bestand) zodat een kapot bestand de computer niet vastzet.
pub fn sleutel_uit_wachtwoord(wachtwoord: &str, zout: &[u8], p: Argon2Param) -> Result<Sleutel> {
    if p.geheugen_kib > 1024 * 1024 || p.rondes == 0 || p.rondes > 20 || p.parallel == 0 || p.parallel > 16 {
        bail!("ongeldige parameters in het bestand");
    }
    let params = argon2::Params::new(p.geheugen_kib, p.rondes, p.parallel, Some(32)).map_err(|e| anyhow!("{e}"))?;
    let a = argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    let mut k = [0u8; 32];
    a.hash_password_into(wachtwoord.as_bytes(), zout, &mut k).map_err(|e| anyhow!("{e}"))?;
    Ok(k)
}

/// Willekeurige bytes uit de toevalsbron van het OS.
pub fn willekeurig<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    OsRng.fill_bytes(&mut b);
    b
}

// ── Internet: Crockford-base32-code ──

const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Een internetcode van 20 tekens (100 bits), genormaliseerd naar hoofdletters zonder streepjes.
#[derive(Clone, PartialEq, Eq)]
pub struct InternetCode(String);

impl std::fmt::Debug for InternetCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("InternetCode(…)")
    }
}

impl InternetCode {
    /// Nieuwe willekeurige code.
    pub fn nieuw() -> InternetCode {
        let s = (0..20).map(|_| CROCKFORD[OsRng.gen_range(0..32usize)] as char).collect();
        InternetCode(s)
    }

    /// Lees wat de gebruiker intypte. Hoofdletters, streepjes en spaties tellen niet;
    /// O wordt 0 en I en L worden 1.
    pub fn lees(invoer: &str) -> Result<InternetCode> {
        let mut s = String::new();
        for c in invoer.chars() {
            let c = c.to_ascii_uppercase();
            let c = match c {
                '-' | ' ' | '\t' | '_' | '.' => continue,
                'O' => '0',
                'I' | 'L' => '1',
                c => c,
            };
            if !c.is_ascii() || !CROCKFORD.contains(&(c as u8)) {
                bail!("ongeldig teken in de code");
            }
            s.push(c);
        }
        if s.len() != 20 {
            bail!("de code moet 20 tekens hebben");
        }
        Ok(InternetCode(s))
    }

    /// Genormaliseerd, 20 tekens.
    pub fn als_tekst(&self) -> &str {
        &self.0
    }

    /// Weergave `XXXXX-XXXXX-XXXXX-XXXXX`.
    pub fn weergave(&self) -> String {
        let b = self.0.as_bytes();
        b.chunks(5).map(|c| std::str::from_utf8(c).unwrap_or_default()).collect::<Vec<_>>().join("-")
    }

    /// Zending-id voor de relay: HKDF-SHA256(code, info "verhuis id"), 16 bytes, hex.
    pub fn zending_id(&self) -> String {
        let mut id = [0u8; 16];
        hkdf(self.0.as_bytes(), b"verhuis id", &mut id);
        hex::encode(id)
    }

    /// Sleutel voor de delen: HKDF-SHA256(code, info "verhuis sleutel").
    pub fn sleutel(&self) -> Sleutel {
        let mut k = [0u8; 32];
        hkdf(self.0.as_bytes(), b"verhuis sleutel", &mut k);
        k
    }
}
