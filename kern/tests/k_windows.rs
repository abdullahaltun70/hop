//! Echte Windows-proeven van stroom K. Draaien alleen op Windows (GitHub-runner).
#![cfg(windows)]

mod k_gemeen;

use k_gemeen::*;
use std::fs;
use std::sync::Arc;
use verhuis_kern::herstel::BeheerderStap;
use verhuis_kern::model::*;
use verhuis_kern::uitvoer::Echt;
use verhuis_kern::werk::{self, Doel};

#[test]
fn beheerdersstappen_via_verhoogde_powershell() {
    let t = tempfile::tempdir().unwrap();
    // Een map met spatie en apostrof, om het aanhalen te testen.
    let terug = t.path().join("terug met 'apostrof'");
    let uit = t.path().join("uit.txt");
    let mut a = apparaat("Windows", t.path());
    a.os = Os::Windows;
    let d = Doel {
        apparaat: a,
        thuis: t.path().to_path_buf(),
        programmas: t.path().join("Programs"),
        terugmap: terug.clone(),
        uitvoerder: Arc::new(Echt),
        proef: false,
        nl: true,
    };
    let stappen = vec![
        BeheerderStap {
            wat: Tekst::new("schrijf", "write"),
            opdracht: vec!["cmd".into(), "/c".into(), format!("echo hoi> \"{}\"", uit.display())],
            onderdeel: "a".into(),
        },
        BeheerderStap { wat: Tekst::new("faal", "fail"), opdracht: vec!["cmd".into(), "/c".into(), "exit 3".into()], onderdeel: "b".into() },
    ];
    let r = werk::voer_beheer_uit(&stappen, &d);
    assert!(r[0].is_ok(), "{:?} script: {}", r, fs::read_to_string(terug.join("beheer/beheer.ps1")).unwrap_or_default());
    assert!(fs::read_to_string(&uit).unwrap().contains("hoi"));
    assert_eq!(r[1].as_ref().unwrap_err().nl, "foutcode 3");
}

#[test]
fn draaiende_programmas_op_windows() {
    let open = werk::draaiende_apps(&["svchost".into(), "bestaat-zeker-niet".into()], &Echt);
    assert_eq!(open, vec!["svchost".to_string()]);
}

#[test]
fn mappen_onder_localappdata() {
    let l = std::env::var("LOCALAPPDATA").unwrap();
    assert_eq!(werk::ontvangen_map(), std::path::PathBuf::from(l).join("Verhuis").join("ontvangen"));
    let a = werk::apparaat(&Echt);
    assert_eq!(a.os, Os::Windows);
    assert!(a.os_versie.starts_with("10.0."), "{}", a.os_versie);
}
