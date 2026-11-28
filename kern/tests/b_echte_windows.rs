#![cfg(windows)]
//! Echte proeven op Windows (GitHub-runner, `.github/workflows/b-windows.yml`).
//! Nooit in de gewone testronde: alles staat op `#[ignore]`.

mod b_gemeen;

use b_gemeen::*;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use verhuis_kern::model::{Os, OnderdeelInhoud};
use verhuis_kern::platform::browsers::chromium::{ChromiumHersteller, ChromiumVerzamelaar};
use verhuis_kern::platform::browsers::dpapi_win::{Dpapi, EchtDpapi};
use verhuis_kern::platform::browsers::referenties_win::{EchtReferenties, Referentie, Referenties};
use verhuis_kern::platform::browsers::Diensten;
use verhuis_kern::platform::Hersteller;
use verhuis_kern::uitvoer::{Echt, Uitvoerder};

#[test]
#[ignore]
fn dpapi_echt() {
    let blob = EchtDpapi.beschermen(b"proef-sleutel").unwrap();
    assert_ne!(blob, b"proef-sleutel");
    assert_eq!(EchtDpapi.ontgrendelen(&blob).unwrap(), b"proef-sleutel");
}

#[test]
#[ignore]
fn referenties_echt_en_terugdraaien() {
    let doel = "nl.aaltun.verhuis.proef:gh";
    let r = Referentie { doel: doel.into(), gebruiker: "proef".into(), geheim: "Z2VoZWlt".into(), bewaren: 2, opmerking: None };
    EchtReferenties.schrijf(&r).unwrap();
    assert!(EchtReferenties.bestaat(doel).unwrap());
    assert!(EchtReferenties.lijst().unwrap().iter().any(|x| x.doel == doel && x.geheim == "Z2VoZWlt"));
    let u = Echt.draai("cmdkey", &[&format!("/delete:{doel}")], None).unwrap();
    println!("cmdkey: {} {}", u.tekst(), u.fout());
    assert!(!EchtReferenties.bestaat(doel).unwrap(), "de tegen-opdracht van het terugdraaien werkt");
}

fn zet_neer_echt(wortel: &Path, bron: Os, inhoud: &OnderdeelInhoud, map: &Path) {
    let mut h = herstel(bron, Os::Windows, wortel, Arc::new(Echt));
    let u = ChromiumHersteller { d: Diensten::default() }.neerzetten(inhoud, map, &mut h).unwrap();
    println!("{}: {:?} {:?}", wortel.display(), u.status, u.regels.iter().map(|r| &r.nl).collect::<Vec<_>>());
}

#[test]
#[ignore]
fn chrome_windows_naar_windows() {
    let proef = PathBuf::from(std::env::var("B_PROEF").unwrap());
    let omg = omgeving(Os::Windows, &proef.join("bron"), Arc::new(Echt));
    let (_, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: Diensten::default() }, &omg, "browser:chrome", &proef.join("w"));
    println!("ingepakt: {}", inhoud.meta);
    zet_neer_echt(&proef.join("w"), Os::Windows, &inhoud, &map);
}

#[test]
#[ignore]
fn chrome_mac_bundel_naar_windows() {
    let proef = PathBuf::from(std::env::var("B_PROEF").unwrap());
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/b_data/mac-chrome");
    let map = proef.join("m/ontvangen");
    verhuis_kern::herstel::kopieer_recursief(&fixture, &map).unwrap();
    let inhoud: OnderdeelInhoud = serde_json::from_slice(&std::fs::read(fixture.join("inhoud.json")).unwrap()).unwrap();
    zet_neer_echt(&proef.join("m"), Os::Mac, &inhoud, &map);
}
