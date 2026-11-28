//! Gedeelde hulp voor de tests van stroom M: apparaten, het rondje inpakken en
//! neerzetten, en een nagemaakte uitvoerder die ook stdin bewaart.
#![allow(dead_code)]

use base64::Engine;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use verhuis_kern::herstel::Herstel;
use verhuis_kern::model::{Apparaat, Onderdeel, OnderdeelInhoud, Os, Tekst, Uitkomst};
use verhuis_kern::pak::MapInpakker;
use verhuis_kern::platform::{Hersteller, Omgeving, Verzamelaar};
use verhuis_kern::uitvoer::{Uitvoer, Uitvoerder};

pub fn apparaat(os: Os, thuis: &Path) -> Apparaat {
    Apparaat {
        os,
        os_versie: "proef".into(),
        arch: "aarch64".into(),
        naam: "proef".into(),
        gebruiker: "proef".into(),
        thuis: thuis.to_path_buf(),
        verhuis_versie: "1.0.0".into(),
    }
}

pub fn omgeving(os: Os, thuis: &Path, uit: Arc<dyn Uitvoerder>) -> Omgeving {
    Omgeving { apparaat: apparaat(os, thuis), thuis: thuis.to_path_buf(), programmas: thuis.join("Applications"), volledige_schijftoegang: true, uitvoerder: uit, proef: false }
}

pub fn herstel(bron: Os, doel: Os, wortel: &Path, uit: Arc<dyn Uitvoerder>) -> Herstel {
    let thuis = wortel.join("doel");
    std::fs::create_dir_all(&thuis).unwrap();
    Herstel::new(apparaat(doel, &thuis), apparaat(bron, &wortel.join("bron")), thuis.clone(), thuis.join("Applications"), wortel.join("terug"), uit)
}

/// Scan, kies het onderdeel met `id`, pak het in naar `wortel/bundel`.
pub fn pak_in(v: &dyn Verzamelaar, omg: &Omgeving, id: &str, wortel: &Path) -> (Onderdeel, OnderdeelInhoud, PathBuf) {
    let onderdelen = v.scan(omg).unwrap();
    let o = onderdelen.into_iter().find(|o| o.id == id).unwrap_or_else(|| panic!("{id} niet gevonden bij scannen"));
    let inhoud_map = wortel.join("bundel").join(verhuis_kern::bundel::onderdeel_map(&o.id));
    let mut pak = MapInpakker::new(&inhoud_map);
    let inhoud = v.inpakken(&o, &mut pak, omg).unwrap();
    (o, inhoud, inhoud_map)
}

pub fn zet_neer(hs: &dyn Hersteller, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Uitkomst {
    assert!(hs.codes().contains(&inhoud.code.as_str()));
    hs.neerzetten(inhoud, map, h).unwrap()
}

/// Eén aanroep: programma, argumenten, stdin.
#[derive(Debug, Clone)]
pub struct Aanroep {
    pub prog: String,
    pub args: Vec<String>,
    pub invoer: Option<String>,
}

impl Aanroep {
    pub fn regel(&self) -> String {
        let mut r = vec![self.prog.clone()];
        r.extend(self.args.iter().cloned());
        r.join(" ")
    }
    /// Het script achter `-EncodedCommand`, als het er is.
    pub fn script(&self) -> Option<String> {
        let i = self.args.iter().position(|a| a == "-EncodedCommand")?;
        let b = base64::engine::general_purpose::STANDARD.decode(&self.args[i + 1]).ok()?;
        let u: Vec<u16> = b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16(&u).ok()
    }
}

type Antwoord = dyn Fn(&Aanroep) -> Uitvoer + Send + Sync;

/// Een uitvoerder die elke aanroep met stdin bewaart en een functie laat antwoorden.
pub struct Nep {
    pub aanroepen: Mutex<Vec<Aanroep>>,
    pub antwoord: Box<Antwoord>,
}

impl Nep {
    pub fn new(f: impl Fn(&Aanroep) -> Uitvoer + Send + Sync + 'static) -> Nep {
        Nep { aanroepen: Mutex::new(vec![]), antwoord: Box::new(f) }
    }
    pub fn lijst(&self) -> Vec<Aanroep> {
        self.aanroepen.lock().unwrap().clone()
    }
}

impl Uitvoerder for Nep {
    fn draai(&self, prog: &str, args: &[&str], invoer: Option<&[u8]>) -> anyhow::Result<Uitvoer> {
        let a = Aanroep { prog: prog.into(), args: args.iter().map(|s| s.to_string()).collect(), invoer: invoer.map(|i| String::from_utf8_lossy(i).into_owned()) };
        self.aanroepen.lock().unwrap().push(a.clone());
        Ok((self.antwoord)(&a))
    }
}

pub fn ok(s: &str) -> Uitvoer {
    Uitvoer { code: 0, stdout: s.as_bytes().to_vec(), stderr: vec![] }
}

/// Geen lange streepjes in teksten voor de gebruiker.
pub fn geen_streepjes(teksten: &[&Tekst]) {
    for t in teksten {
        for s in [&t.nl, &t.en] {
            assert!(!s.contains('\u{2013}') && !s.contains('\u{2014}'), "lang streepje in: {s}");
        }
    }
}

pub fn alle_teksten(u: &Uitkomst) -> Vec<&Tekst> {
    u.regels.iter().chain(u.handmatig.iter().map(|s| &s.tekst)).chain(u.handmatig.iter().filter_map(|s| s.knop.as_ref())).collect()
}
