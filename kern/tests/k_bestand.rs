mod k_gemeen;

use k_gemeen::*;
use std::fs;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::werk::{self, Klus};

#[test]
fn rondgang_bestand_goed_en_fout_wachtwoord() {
    let t = tempfile::tempdir().unwrap();
    let oud = t.path().join("oud");
    maak_bestanden(&oud.join("Proef"), 5, 300_000);
    let omg = omgeving(&oud);
    let v: Vec<Box<dyn Verzamelaar>> = vec![Box::new(NepVerzamelaar)];
    let scan = werk::scan(&v, &omg, &Klus::stil());
    let keuze = vec!["bestanden:proef".to_string(), "systeem:proef".to_string()];
    let pad = t.path().join("Mijn verhuizing.verhuis");
    werk::verstuur_bestand(&pad, "paard batterij nietje", &scan, &keuze, &v, &omg, &Klus::stil()).unwrap();
    assert!(pad.exists());
    assert!(!t.path().join("Mijn verhuizing.verhuis.deel").exists());
    // Geen klare tekst in het bestand.
    let ruw = fs::read(&pad).unwrap();
    assert!(!ruw.windows(11).any(|w| w == b"hallo van h"), "inhoud staat onversleuteld in het bestand");
    assert!(!ruw.windows(9).any(|w| w == b"plan.json"));

    let wortel = t.path().join("ontvangen");
    // Fout wachtwoord: duidelijke melding, niets uitgepakt.
    let e = werk::ontvang_bestand(&pad, "paard batterij", &wortel, &Klus::stil()).unwrap_err();
    assert_eq!(werk::als_tekst(&e).nl, "Het wachtwoord klopt niet.");
    assert!(!wortel.exists() || fs::read_dir(&wortel).unwrap().next().is_none());

    // Goed wachtwoord.
    let sessie = werk::ontvang_bestand(&pad, "paard batterij nietje", &wortel, &Klus::stil()).unwrap();
    let map = wortel.join(&sessie);
    assert_eq!(inhoud_van(&oud.join("Proef")), inhoud_van(&map.join("onderdelen/bestanden_proef/inhoud")));
    assert_eq!(fs::read(map.join("onderdelen/systeem_proef/instelling.json")).unwrap(), br#"{"donker": true}"#);

    // Afgekapt bestand.
    let kort = t.path().join("kort.verhuis");
    fs::write(&kort, &ruw[..ruw.len() - 100]).unwrap();
    let e = werk::ontvang_bestand(&kort, "paard batterij nietje", &wortel, &Klus::stil()).unwrap_err();
    let tekst = werk::als_tekst(&e).nl;
    assert!(tekst.contains("niet compleet") || tekst.contains("verbinding"), "{tekst}");

    // Geen Verhuis-bestand.
    let nep = t.path().join("nep.verhuis");
    fs::write(&nep, "dit is iets anders").unwrap();
    let e = werk::ontvang_bestand(&nep, "x", &wortel, &Klus::stil()).unwrap_err();
    assert!(werk::als_tekst(&e).nl.contains("geen Verhuis-bestand"));
}

#[test]
fn leeg_wachtwoord_mag_niet() {
    let t = tempfile::tempdir().unwrap();
    let omg = omgeving(t.path());
    let v: Vec<Box<dyn Verzamelaar>> = vec![Box::new(NepVerzamelaar)];
    let scan = werk::scan(&v, &omg, &Klus::stil());
    let e = werk::verstuur_bestand(&t.path().join("a.verhuis"), "", &scan, &[], &v, &omg, &Klus::stil()).unwrap_err();
    assert_eq!(werk::als_tekst(&e).nl, "Kies een wachtwoord.");
}
