//! Echte proeven voor certificaten en passkeys (`.github/workflows/m-proef.yml` en
//! `kern/tests/m_mac_proef.sh`). Alles op `#[ignore]`; mappen komen via
//! omgevingsvariabelen. Alleen zelfgemaakte proefcertificaten in een eigen
//! proefsleutelhanger (Mac) of `Cert:\CurrentUser\My` van een wegwerp-runner.

mod m_gemeen;

use m_gemeen::*;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use verhuis_kern::herstel::{kopieer_recursief, terugdraaien};
use verhuis_kern::model::{OnderdeelInhoud, Os};
use verhuis_kern::platform::browsers::certificaten::{CertificatenHersteller, CertificatenVerzamelaar, ID};
use verhuis_kern::platform::browsers::wachtwoordbeheer::{PasskeysHersteller, PasskeysVerzamelaar, ID as PASSKEYS};
use verhuis_kern::platform::{Hersteller, Verzamelaar};
use verhuis_kern::uitvoer::Echt;

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

fn pad(k: &str) -> PathBuf {
    PathBuf::from(env(k).unwrap_or_else(|| panic!("{k} ontbreekt")))
}

/// M_SLEUTELHANGER (Mac): proefsleutelhanger met een proefcertificaat. M_ARTEFACT: lege map.
#[test]
#[ignore]
fn m_pak() {
    let artefact = pad("M_ARTEFACT");
    let werk = artefact.join("werk");
    let omg = omgeving(Os::huidig(), &werk.join("thuis"), Arc::new(Echt));
    let v = CertificatenVerzamelaar::echt(env("M_SLEUTELHANGER").map(PathBuf::from));
    let o = v.scan(&omg).unwrap();
    println!("scan: {}", serde_json::to_string_pretty(&o).unwrap());
    let (o, inhoud, map) = pak_in(&v, &omg, ID, &werk);
    println!("onderdeel: {} ({} stuks)", o.uitleg.unwrap().nl, o.aantal.unwrap_or(0));
    kopieer_recursief(&map, &artefact.join("map")).unwrap();
    fs::remove_dir_all(&werk).unwrap();
    fs::write(artefact.join("inhoud.json"), serde_json::to_vec_pretty(&inhoud).unwrap()).unwrap();
    println!("ingepakt op {:?}: {}", Os::huidig(), inhoud.meta);
    assert!(inhoud.meta["aantal"].as_u64().unwrap() >= 1, "niets ingepakt");
}

/// M_ARTEFACT: map van `m_pak`. M_DOEL: lege map. M_SLEUTELHANGER (Mac): de doelsleutelhanger.
#[test]
#[ignore]
fn m_zet_neer() {
    let artefact = pad("M_ARTEFACT");
    let wortel = pad("M_DOEL");
    let inhoud: OnderdeelInhoud = serde_json::from_slice(&fs::read(artefact.join("inhoud.json")).unwrap()).unwrap();
    let bron_os = if inhoud.meta["os"] == "windows" { Os::Windows } else { Os::Mac };
    let map = wortel.join("ontvangen");
    kopieer_recursief(&artefact.join("map"), &map).unwrap();
    let mut h = herstel(bron_os, Os::huidig(), &wortel, Arc::new(Echt));
    let hs = CertificatenHersteller { sleutelhanger: env("M_SLEUTELHANGER").map(PathBuf::from) };
    let u = hs.neerzetten(&inhoud, &map, &mut h).unwrap();
    println!("neergezet van {bron_os:?} naar {:?}: {:?}", Os::huidig(), u.status);
    for r in &u.regels {
        println!("  regel: {}", r.nl);
    }
    for s in &u.handmatig {
        println!("  stap: {}", s.tekst.nl);
    }
    fs::write(wortel.join("uitkomst.json"), serde_json::to_vec_pretty(&u).unwrap()).unwrap();
    assert!(u.regels.iter().any(|r| r.nl.contains("certificaten gezet")), "niets gezet: {u:?}");
}

/// M_DOEL: map van `m_zet_neer`. Draait alles terug met de echte opdrachten.
#[test]
#[ignore]
fn m_terug() {
    let wortel = pad("M_DOEL");
    let fouten = terugdraaien(&wortel.join("terug"), &Echt).unwrap();
    println!("teruggedraaid, fouten: {fouten:?}");
    assert!(fouten.is_empty());
}

/// Passkeys op de echte runner: vaststellen met de echte opdrachten (defaults, certutil)
/// in de echte thuismap, en de stappen voor beide doelen tonen. Leest geen geheimen.
#[test]
#[ignore]
fn m_passkeys_echt() {
    let thuis = PathBuf::from(env("HOME").or_else(|| env("USERPROFILE")).unwrap());
    let mut omg = omgeving(Os::huidig(), &thuis, Arc::new(Echt));
    if Os::huidig() == Os::Mac {
        omg.programmas = "/Applications".into();
    } else {
        omg.programmas = env("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| r"C:\Program Files".into());
    }
    let t = tempfile::tempdir().unwrap();
    let (o, inhoud, map) = pak_in(&PasskeysVerzamelaar, &omg, PASSKEYS, t.path());
    println!("uitleg: {}", o.uitleg.as_ref().unwrap().nl);
    println!("bevindingen: {}", fs::read_to_string(map.join("bevindingen.json")).unwrap());
    for doel in [Os::Mac, Os::Windows] {
        let mut h = herstel(Os::huidig(), doel, &t.path().join(format!("{doel:?}")), Arc::new(Echt));
        let u = PasskeysHersteller.neerzetten(&inhoud, &map, &mut h).unwrap();
        println!("naar {doel:?}: {:?}", u.status);
        for s in &u.handmatig {
            println!("  stap: {} [{}]", s.tekst.nl, s.open.clone().unwrap_or_default());
        }
        geen_streepjes(&alle_teksten(&u));
    }
}
