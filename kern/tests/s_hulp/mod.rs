//! Gedeelde hulpjes voor de tests van stroom S.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use verhuis_kern::bundel::onderdeel_map;
use verhuis_kern::herstel::Herstel;
use verhuis_kern::model::{Apparaat, Onderdeel, OnderdeelInhoud, Os};
use verhuis_kern::pak::MapInpakker;
use verhuis_kern::platform::{Hersteller, Omgeving, Verzamelaar};
use verhuis_kern::uitvoer::{Opname, Uitvoer};

/// Thuismap zoals het apparaat hem zelf noemt (staat in `Apparaat.thuis`).
pub fn eigen_thuis(os: Os) -> PathBuf {
    match os {
        Os::Mac => PathBuf::from("/Users/oud"),
        Os::Windows => PathBuf::from("C:\\Users\\oud"),
    }
}

pub fn apparaat(os: Os, thuis: PathBuf) -> Apparaat {
    Apparaat {
        os,
        os_versie: "proef".into(),
        arch: "aarch64".into(),
        naam: "Oude computer".into(),
        gebruiker: "oud".into(),
        thuis,
        verhuis_versie: "1.0.0".into(),
    }
}

pub fn omgeving(os: Os, thuis: &Path, uit: Arc<Opname>) -> Omgeving {
    Omgeving {
        apparaat: apparaat(os, eigen_thuis(os)),
        thuis: thuis.to_path_buf(),
        programmas: thuis.join("Applications-bron"),
        volledige_schijftoegang: true,
        uitvoerder: uit,
        proef: false,
    }
}

/// Herstel op `<t>/doel`, programma's in `<t>/apps`, terugzetmap `<t>/terug`.
pub fn herstel(bron: Os, doel: Os, t: &Path, uit: Arc<Opname>) -> Herstel {
    let thuis = t.join("doel");
    fs::create_dir_all(&thuis).unwrap();
    fs::create_dir_all(t.join("apps")).unwrap();
    let mut d = apparaat(doel, thuis.clone());
    d.naam = "Nieuwe computer".into();
    d.gebruiker = "nieuw".into();
    Herstel::new(d, apparaat(bron, eigen_thuis(bron)), thuis, t.join("apps"), t.join("terug"), uit)
}

/// Scan en geef het onderdeel met dit id.
pub fn zoek(v: &dyn Verzamelaar, omg: &Omgeving, id: &str) -> Onderdeel {
    let lijst = v.scan(omg).unwrap();
    lijst.iter().find(|o| o.id == id).cloned().unwrap_or_else(|| panic!("{id} niet gevonden in {:?}", lijst.iter().map(|o| &o.id).collect::<Vec<_>>()))
}

/// Pak in naar `<staging>/onderdelen/<id>` en geef de inhoud plus die map.
pub fn inpak(v: &dyn Verzamelaar, o: &Onderdeel, omg: &Omgeving, staging: &Path) -> (OnderdeelInhoud, PathBuf) {
    let map = staging.join(onderdeel_map(&o.id));
    let mut p = MapInpakker::new(&map);
    let inh = v.inpakken(o, &mut p, omg).unwrap();
    assert_eq!(inh.map, onderdeel_map(&o.id));
    // Het manifest gaat als JSON over de lijn; doe dat hier ook.
    let inh: OnderdeelInhoud = serde_json::from_str(&serde_json::to_string(&inh).unwrap()).unwrap();
    (inh, map)
}

/// De hersteller die deze code neerzet.
pub fn hersteller(code: &str) -> Box<dyn Hersteller> {
    verhuis_kern::platform::systeem::herstellers().into_iter().find(|h| h.codes().contains(&code)).unwrap_or_else(|| panic!("geen hersteller voor {code}"))
}

/// Een antwoord met een eigen afsluitcode.
pub fn antwoord_code(op: &Opname, voor: &str, code: i32, stdout: &str) {
    op.antwoorden.lock().unwrap().push((voor.to_string(), Uitvoer { code, stdout: stdout.as_bytes().to_vec(), stderr: vec![] }));
}

pub fn schrijf(p: &Path, inhoud: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, inhoud).unwrap();
}

pub fn plist(binnen: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">{binnen}</plist>\n"
    )
}

/// Opdrachten in het logboek die terugdraaien zou draaien (in volgorde van het logboek).
pub fn tegen(h: &Herstel) -> Vec<String> {
    h.logboek()
        .iter()
        .filter_map(|t| match t {
            verhuis_kern::herstel::Terug::Opdracht { prog, args } => Some(format!("{prog} {}", args.join(" "))),
            _ => None,
        })
        .collect()
}

/// Een heel klein bmp-bestand (2 bij 2 pixels, blauw).
pub fn bmp() -> Vec<u8> {
    let mut b = vec![];
    let pixels: Vec<u8> = [0xffu8, 0, 0, 0xff, 0, 0, 0, 0].repeat(2);
    let grootte = 54 + pixels.len() as u32;
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&grootte.to_le_bytes());
    b.extend_from_slice(&[0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0]);
    b.extend_from_slice(&2i32.to_le_bytes());
    b.extend_from_slice(&2i32.to_le_bytes());
    b.extend_from_slice(&[1, 0, 24, 0, 0, 0, 0, 0]);
    b.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    b.extend_from_slice(&pixels);
    b
}

