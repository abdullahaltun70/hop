//! Echte proeven op Windows (GitHub-runner `windows-latest`). Op de Mac compileert dit
//! bestand leeg. Inventaris draait altijd; de echte winget-installatie alleen met
//! `--include-ignored` (de workflow `a-windows.yml` doet dat).
#![cfg(windows)]

mod a_hulp;

use a_hulp::*;
use std::sync::Arc;
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{OnderdeelInhoud, Os, Soort, Status, Tekst};
use verhuis_kern::platform::apps::{windows, AppHersteller, AppMeta, AppsVerzamelaar, Diensten};
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::uitvoer::{Echt, Uitvoerder};

fn thuis() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap())
}

#[test]
fn echte_inventaris_windows() {
    let omg = omgeving(Os::Windows, &thuis(), std::path::Path::new("C:/Program Files"), Arc::new(Echt), true);
    let v = AppsVerzamelaar::new(Diensten::standaard());
    let begin = std::time::Instant::now();
    let lijst = v.scan(&omg).unwrap();
    println!("{} onderdelen in {:?}", lijst.len(), begin.elapsed());
    for o in &lijst {
        let m = AppMeta::van(&o.meta);
        println!("  {} | {} | winget {:?} | msstore {:?} | {:?}", o.id, o.naam.nl, m.winget, m.msstore, o.hoort_bij);
    }
    let apps: Vec<_> = lijst.iter().filter(|o| o.id.starts_with("app:")).collect();
    assert!(!apps.is_empty(), "het register van de runner is niet leeg");
    // Ruwe winget-uitvoer van de runner, om de lezer te kunnen bijstellen.
    if let Ok(o) = windows::winget(&Echt, &["list", "--accept-source-agreements", "--disable-interactivity"]) {
        let t = o.tekst();
        println!("winget list: code {}, {} bytes, {} regels gelezen", o.code, t.len(), windows::lees_winget_list(&t).len());
        for r in t.split('\n').take(12) {
            println!("  |{}|", r.escape_debug());
        }
    }
    for o in &apps {
        let n = o.naam.nl.to_lowercase();
        assert!(!n.contains("visual c++") && !n.contains("(kb") && !n.contains(".net runtime"), "hoort er niet bij: {n}");
        assert!(!n.contains("maintenance service") && !n.contains("compatibility fix"), "hoort er niet bij: {n}");
        let versie = |t: &str| t.as_bytes().windows(3).any(|x| x[0].is_ascii_digit() && x[1] == b'.' && x[2].is_ascii_digit());
        assert!(!versie(&n), "versie in naam: {n}");
        let m = AppMeta::van(&o.meta);
        if m.winget.is_none() && m.msstore.is_none() {
            assert!(!versie(&o.id), "versie in id: {}", o.id);
        }
    }
    if windows::heeft_winget(&Echt) {
        assert!(apps.iter().any(|o| AppMeta::van(&o.meta).winget.is_some()), "winget herkent minstens één programma");
    }
}

#[test]
#[ignore]
fn echte_winget_installatie() {
    assert!(windows::heeft_winget(&Echt), "winget ontbreekt op de runner");
    let p = Proef::new();
    let pakket = "jqlang.jq";
    let meta = AppMeta { os: Some(Os::Mac), naam: "jq".into(), winget: Some(pakket.into()), ..Default::default() };
    let inh = OnderdeelInhoud {
        id: "app:jq".into(),
        soort: Soort::Apps,
        naam: Tekst::new("jq", "jq"),
        code: "app".into(),
        map: "onderdelen/app_jq".into(),
        hoort_bij: None,
        grootte: 0,
        meta: meta.json(),
    };
    let bundel = p.pad("bundel");
    std::fs::create_dir_all(bundel.join(&inh.map)).unwrap();
    let mut h = herstel(apparaat(Os::Windows, &thuis(), "x86_64"), apparaat(Os::Mac, &thuis(), "aarch64"), &p, Arc::new(Echt));
    let u = zet_neer(&AppHersteller::new(Diensten::standaard()), &inh, &bundel, &mut h);
    println!("{u:?}");
    assert!(matches!(u.status, Status::Gelukt | Status::Overgeslagen), "{u:?}");
    let lijst = Echt.draai("winget", &["list", "--id", pakket, "-e", "--accept-source-agreements", "--disable-interactivity"], None).unwrap();
    assert!(lijst.ok() && lijst.tekst().contains(pakket), "{}", lijst.tekst());
    if u.status == Status::Gelukt {
        let fouten = terugdraaien(&p.pad("terug"), &Echt).unwrap();
        assert!(fouten.is_empty(), "{fouten:?}");
        let na = Echt.draai("winget", &["list", "--id", pakket, "-e", "--accept-source-agreements", "--disable-interactivity"], None).unwrap();
        // -1978335212 (0x8A150014) = "geen geïnstalleerd pakket gevonden": weg, zoals bedoeld.
        println!("na ongedaan maken: winget list geeft code {}", na.code);
        assert!(!na.ok() || !na.tekst().contains(pakket), "ongedaan maken verwijdert het pakket weer");
    }
}
