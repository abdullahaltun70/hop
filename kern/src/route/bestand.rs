//! Route via een bestand: één `<naam>.verhuis`, versleuteld met een wachtwoord.
//!
//! Kop (31 bytes plus zout):
//! `"VERHUIS\0"` (8) | versie u16 BE (1) | geheugen KiB u32 | rondes u32 | parallel u32 |
//! lengte zout u8 | zout (16). Daarna de versleutelde stroom (`crypto`), met als aad
//! `"verhuis bestand v1"`. De sleutel komt uit Argon2id(wachtwoord, zout, parameters).

use super::melding;
use crate::crypto::{self, Argon2Param, Ontsleutelaar, Versleutelaar};
use anyhow::{bail, Context, Result};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

const MAGIE: &[u8; 8] = b"VERHUIS\0";
const VERSIE: u16 = 1;
const AAD: &[u8] = b"verhuis bestand v1";

/// Schrijf een bundel naar `pad`. `vul` schrijft de bundelstroom. Het bestand
/// verschijnt pas onder zijn naam als alles erin staat.
pub fn schrijf(pad: &Path, wachtwoord: &str, param: Argon2Param, vul: impl FnOnce(&mut dyn Write) -> Result<()>) -> Result<()> {
    if wachtwoord.is_empty() {
        return Err(melding("Kies een wachtwoord.", "Choose a password."));
    }
    let mut tijdelijk = pad.as_os_str().to_os_string();
    tijdelijk.push(".deel");
    let tijdelijk = PathBuf::from(tijdelijk);
    let r: Result<()> = (|| {
        let zout: [u8; 16] = crypto::willekeurig();
        let sleutel = crypto::sleutel_uit_wachtwoord(wachtwoord, &zout, param)?;
        let f = File::create(&tijdelijk).with_context(|| format!("{} maken", pad.display()))?;
        let mut w = BufWriter::with_capacity(1 << 20, f);
        w.write_all(MAGIE)?;
        w.write_all(&VERSIE.to_be_bytes())?;
        w.write_all(&param.geheugen_kib.to_be_bytes())?;
        w.write_all(&param.rondes.to_be_bytes())?;
        w.write_all(&param.parallel.to_be_bytes())?;
        w.write_all(&[zout.len() as u8])?;
        w.write_all(&zout)?;
        let mut v = Versleutelaar::new(w, &sleutel, AAD);
        vul(&mut v)?;
        let w = v.afsluiten()?;
        let f = w.into_inner().map_err(|e| e.into_error())?;
        f.sync_all()?;
        Ok(())
    })();
    match r {
        Ok(()) => {
            fs::rename(&tijdelijk, pad)?;
            Ok(())
        }
        Err(e) => {
            let _ = fs::remove_file(&tijdelijk);
            Err(e)
        }
    }
}

/// Open een `.verhuis`-bestand. Controleert meteen het wachtwoord: een verkeerd
/// wachtwoord geeft een `Melding` "Het wachtwoord klopt niet".
pub fn open(pad: &Path, wachtwoord: &str) -> Result<Ontsleutelaar<BufReader<File>>> {
    let f = File::open(pad).map_err(|_| melding("Dit bestand kan ik niet openen.", "I can't open this file."))?;
    let mut r = BufReader::with_capacity(1 << 20, f);
    let mut kop = [0u8; 8 + 2 + 12 + 1];
    r.read_exact(&mut kop).map_err(|_| geen_verhuisbestand())?;
    if &kop[..8] != MAGIE {
        return Err(geen_verhuisbestand());
    }
    let versie = u16::from_be_bytes([kop[8], kop[9]]);
    if versie > VERSIE {
        return Err(melding(
            "Dit bestand komt van een nieuwere Verhuis. Werk Verhuis eerst bij.",
            "This file comes from a newer Verhuis. Update Verhuis first.",
        ));
    }
    let getal = |i: usize| u32::from_be_bytes([kop[i], kop[i + 1], kop[i + 2], kop[i + 3]]);
    let param = Argon2Param { geheugen_kib: getal(10), rondes: getal(14), parallel: getal(18) };
    let zout_len = kop[22] as usize;
    if !(8..=64).contains(&zout_len) {
        return Err(geen_verhuisbestand());
    }
    let mut zout = vec![0u8; zout_len];
    r.read_exact(&mut zout).map_err(|_| geen_verhuisbestand())?;
    let sleutel = crypto::sleutel_uit_wachtwoord(wachtwoord, &zout, param).map_err(|_| geen_verhuisbestand())?;
    let mut o = Ontsleutelaar::new(r, &sleutel, AAD);
    match o.begin() {
        Ok(()) => Ok(o),
        Err(e) if crypto::is_ontsleutelfout(&e) => {
            Err(melding("Het wachtwoord klopt niet.", "The password is not correct."))
        }
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Err(melding(
            "Dit bestand is niet compleet. Maak het opnieuw op het oude apparaat.",
            "This file is not complete. Make it again on the old device.",
        )),
        Err(e) => bail!(e),
    }
}

fn geen_verhuisbestand() -> anyhow::Error {
    melding("Dit is geen Verhuis-bestand, of het is beschadigd.", "This is not a Verhuis file, or it is damaged.")
}
