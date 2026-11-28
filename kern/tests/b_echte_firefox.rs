#![cfg(target_os = "macos")]
//! Echte proef met de Firefox-familie (Zen) op deze Mac, via
//! `kern/tests/b_echte_firefox.sh`. Nooit in de gewone testronde.

mod b_gemeen;

use b_gemeen::*;
use std::path::PathBuf;
use std::sync::Arc;
use verhuis_kern::model::Os;
use verhuis_kern::platform::browsers::firefox::{FirefoxHersteller, FirefoxVerzamelaar};
use verhuis_kern::platform::Hersteller;
use verhuis_kern::uitvoer::Echt;

#[test]
#[ignore]
fn echte_firefox() {
    let proef = PathBuf::from(std::env::var("B_PROEF").expect("B_PROEF"));
    let omg = omgeving(Os::Mac, &proef.join("bron"), Arc::new(Echt));
    let (_, inhoud, map) = pak_in(&FirefoxVerzamelaar, &omg, "browser:zen", &proef);
    let mut h = herstel(Os::Mac, Os::Mac, &proef, Arc::new(Echt));
    let u = FirefoxHersteller.neerzetten(&inhoud, &map, &mut h).unwrap();
    println!("doel: {:?} {:?}", u.status, u.regels.iter().map(|r| &r.nl).collect::<Vec<_>>());
    println!("profiles.ini:\n{}", std::fs::read_to_string(h.thuis.join("Library/Application Support/zen/profiles.ini")).unwrap());
}
