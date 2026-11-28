#![cfg(windows)]
//! Echte proeven op Windows (GitHub-runner, `.github/workflows/b-windows.yml`).
//! Nooit in de gewone testronde: alles staat op `#[ignore]`.

use verhuis_kern::platform::browsers::dpapi_win::{Dpapi, EchtDpapi};
use verhuis_kern::platform::browsers::referenties_win::{EchtReferenties, Referentie, Referenties};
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
    let doel = "nl.aaltun.hop.proef:gh";
    let r = Referentie { doel: doel.into(), gebruiker: "proef".into(), geheim: "Z2VoZWlt".into(), bewaren: 2, opmerking: None };
    EchtReferenties.schrijf(&r).unwrap();
    assert!(EchtReferenties.bestaat(doel).unwrap());
    assert!(EchtReferenties.lijst().unwrap().iter().any(|x| x.doel == doel && x.geheim == "Z2VoZWlt"));
    let u = Echt.draai("cmdkey", &[&format!("/delete:{doel}")], None).unwrap();
    println!("cmdkey: {} {}", u.tekst(), u.fout());
    assert!(!EchtReferenties.bestaat(doel).unwrap(), "de tegen-opdracht van het terugdraaien werkt");
}
