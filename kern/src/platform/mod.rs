//! Verzamelaars (oude apparaat) en herstellers (nieuwe apparaat), per domein.
//!
//! Elk domein is van één stroom, op beide besturingssystemen:
//! - `browsers`  (stroom B): browsers, ingelogde sites, wachtwoorden, sleutelhanger,
//!                Windows-referenties, wifi, inlog van Electron-apps.
//! - `apps`      (stroom A): programma's (inventaris en installeren), instellingen en
//!                gegevens van programma's, overdraagbare app-instellingen tussen OS'en.
//! - `systeem`   (stroom S): systeeminstellingen, persoonlijke bestanden, ontwikkelaar.
//! Code die alleen op één OS compileert zet je achter `#[cfg(target_os = "...")]`
//! in je eigen submappen (`browsers/mac.rs`, `browsers/windows.rs`, ...).
//! Een hersteller moet ook onderdelen van het ANDERE OS aankunnen (kijk naar
//! `h.bron.os`), of eerlijk "kan niet" melden in de uitkomst.

pub mod apps;
pub mod browsers;
pub mod systeem;

use crate::herstel::Herstel;
use crate::model::{Apparaat, Onderdeel, OnderdeelInhoud, Uitkomst};
use crate::pak::Inpakker;
use crate::uitvoer::Uitvoerder;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Wat een verzamelaar weet tijdens scannen en inpakken.
#[derive(Clone)]
pub struct Omgeving {
    pub apparaat: Apparaat,
    /// Thuismap om te lezen. In tests een tijdelijke map met voorbeeldgegevens.
    pub thuis: PathBuf,
    /// Map met programma's ("/Applications"; op Windows niet gebruikt).
    pub programmas: PathBuf,
    /// Heeft Verhuis Volledige schijftoegang (Mac)? Op Windows altijd true.
    pub volledige_schijftoegang: bool,
    pub uitvoerder: Arc<dyn Uitvoerder>,
    /// Proefstand: geen sleutelhanger, geen echte systeemopdrachten die iets vragen.
    pub proef: bool,
}

pub trait Verzamelaar: Send + Sync {
    /// Korte naam voor logboeken ("browsers").
    fn naam(&self) -> &'static str;
    /// Kijk wat er is. Snel (hooguit enkele seconden), leest niets geheims,
    /// toont geen systeemvragen. Groottes mogen geschat zijn.
    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>>;
    /// Pak één onderdeel in dat deze verzamelaar bij `scan` gaf. Hier mogen
    /// systeemvragen komen (sleutelhanger). Geeft wat de hersteller nodig heeft.
    fn inpakken(&self, onderdeel: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud>;
}

pub trait Hersteller: Send + Sync {
    /// De codes (`OnderdeelInhoud::code`) die deze hersteller neerzet.
    fn codes(&self) -> &'static [&'static str];
    /// Programma's die dicht moeten voordat dit neergezet wordt.
    fn sluit_eerst(&self, _inhoud: &OnderdeelInhoud) -> Vec<String> {
        vec![]
    }
    /// Zet één onderdeel neer. `map` is de map van dit onderdeel in de ontvangen bundel.
    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst>;
}

pub fn verzamelaars() -> Vec<Box<dyn Verzamelaar>> {
    let mut v: Vec<Box<dyn Verzamelaar>> = vec![];
    v.extend(apps::verzamelaars());
    v.extend(browsers::verzamelaars());
    v.extend(systeem::verzamelaars());
    v
}

pub fn herstellers() -> Vec<Box<dyn Hersteller>> {
    let mut v: Vec<Box<dyn Hersteller>> = vec![];
    v.extend(apps::herstellers());
    v.extend(browsers::herstellers());
    v.extend(systeem::herstellers());
    v
}
