//! Proeven voor de GitHub-runners (`.github/workflows/b-proef.yml`): een echt
//! Chrome-profiel inpakken tot een bundel (artefact) en een bundel neerzetten.
//! Alles op `#[ignore]`; de workflow geeft de mappen via omgevingsvariabelen.
//! Geen echte gegevens: een nepcookie op localhost en een testsleutelhanger.

mod b_gemeen;

use b_gemeen::*;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use verhuis_kern::model::{OnderdeelInhoud, Os};
use verhuis_kern::platform::browsers::chromium::{ChromiumHersteller, ChromiumVerzamelaar};
use verhuis_kern::platform::browsers::firefox::{FirefoxHersteller, FirefoxVerzamelaar};
use verhuis_kern::platform::browsers::Diensten;
use verhuis_kern::platform::{Hersteller, Verzamelaar};
use verhuis_kern::uitvoer::Echt;

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

fn diensten() -> Diensten {
    let mut d = Diensten { sleutelhanger: env("B_SLEUTELHANGER").map(PathBuf::from), ..Diensten::default() };
    // De kop die de Chrome op het doel met een eigen map schrijft (de workflow meet hem).
    if let Some(k) = env("B_MAC_KOP") {
        if let Ok(k) = <[u8; 3]>::try_from(k.as_bytes()) {
            d.mac_kop = k;
        }
    }
    d
}

/// B_ONDERDEEL: "browser:chrome" (standaard) of "browser:firefox".
fn onderdeel() -> String {
    env("B_ONDERDEEL").unwrap_or_else(|| "browser:chrome".into())
}

/// B_BRON_THUIS: thuismap met een browserprofiel. B_ARTEFACT: lege map voor de bundel.
#[test]
#[ignore]
fn pak_artefact() {
    let thuis = PathBuf::from(env("B_BRON_THUIS").unwrap());
    let artefact = PathBuf::from(env("B_ARTEFACT").unwrap());
    let omg = omgeving(Os::huidig(), &thuis, Arc::new(Echt));
    let id = onderdeel();
    let v: Box<dyn Verzamelaar> = if id == "browser:chrome" { Box::new(ChromiumVerzamelaar { d: diensten() }) } else { Box::new(FirefoxVerzamelaar) };
    let (_, inhoud, map) = pak_in(v.as_ref(), &omg, &id, &artefact.join("werk"));
    verhuis_kern::herstel::kopieer_recursief(&map, &artefact.join("map")).unwrap();
    fs::remove_dir_all(artefact.join("werk")).unwrap();
    fs::write(artefact.join("inhoud.json"), serde_json::to_vec_pretty(&inhoud).unwrap()).unwrap();
    println!("ingepakt op {:?}: {}", Os::huidig(), inhoud.meta);
}

/// B_ARTEFACT: een bundel van `pak_artefact`. B_DOEL: lege map; de thuismap wordt B_DOEL/doel.
#[test]
#[ignore]
fn zet_artefact_neer() {
    let artefact = PathBuf::from(env("B_ARTEFACT").unwrap());
    let wortel = PathBuf::from(env("B_DOEL").unwrap());
    let inhoud: OnderdeelInhoud = serde_json::from_slice(&fs::read(artefact.join("inhoud.json")).unwrap()).unwrap();
    let bron_os = if inhoud.meta["os"] == "windows" { Os::Windows } else { Os::Mac };
    let map = wortel.join("ontvangen");
    verhuis_kern::herstel::kopieer_recursief(&artefact.join("map"), &map).unwrap();
    let mut h = herstel(bron_os, Os::huidig(), &wortel, Arc::new(Echt));
    if Os::huidig() == Os::Mac {
        fs::create_dir_all(&h.programmas).unwrap();
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink("/Applications/Google Chrome.app", h.programmas.join("Google Chrome.app"));
    }
    let hs: Box<dyn Hersteller> = if inhoud.code == "browser.firefox" { Box::new(FirefoxHersteller) } else { Box::new(ChromiumHersteller { d: diensten() }) };
    let u = hs.neerzetten(&inhoud, &map, &mut h).unwrap();
    println!("neergezet van {bron_os:?} naar {:?}: {:?}", Os::huidig(), u.status);
    for r in &u.regels {
        println!("  regel: {}", r.nl);
    }
    for s in &u.handmatig {
        println!("  stap: {}", s.tekst.nl);
    }
}
