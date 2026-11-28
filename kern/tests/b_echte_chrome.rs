#![cfg(target_os = "macos")]
//! Echte proef met Google Chrome op deze Mac. Draait alleen via
//! `scripts/b-echte-chrome.sh` (zet de omgeving klaar en start Chrome), nooit in
//! de gewone testronde. Raakt het echte Chrome-profiel en de echte sleutelhanger
//! niet: alles staat in de map uit B_PROEF, met eigen testsleutelhangers.
//!
//! Chrome draait met `--use-mock-keychain` (wachtwoord "mock_password", gemeten) en
//! een eigen `--user-data-dir`, dus schrijft Chrome "v11" met zout "pepper".

mod b_gemeen;

use b_gemeen::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use verhuis_kern::model::Os;
use verhuis_kern::platform::browsers::chromium::{ChromiumHersteller, ChromiumVerzamelaar};
use verhuis_kern::platform::browsers::sqlite::{lees_cookie, zet_om};
use verhuis_kern::platform::browsers::versleuteling::BrowserSleutel;
use verhuis_kern::platform::browsers::Diensten;
use verhuis_kern::platform::{Hersteller, Verzamelaar};
use verhuis_kern::uitvoer::Echt;

const CHROME: &str = "Library/Application Support/Google/Chrome";

/// De kop die deze Chrome zelf schrijft (gemeten aan de bron): Chrome 158 schrijft met
/// een eigen map "v11", Chrome 157 nog "v10" (gemeten op de runner).
static KOP: std::sync::OnceLock<[u8; 3]> = std::sync::OnceLock::new();

fn d(kc: &Path) -> Diensten {
    Diensten { sleutelhanger: Some(kc.to_path_buf()), mac_kop: *KOP.get().unwrap_or(b"v10"), ..Diensten::default() }
}

fn doel(proef: &Path, naam: &str, kc: &Path, inhoud: &verhuis_kern::model::OnderdeelInhoud, map: &Path) -> PathBuf {
    let wortel = proef.join(naam);
    let mut h = herstel(Os::Mac, Os::Mac, &wortel, Arc::new(Echt));
    fs::create_dir_all(&h.programmas).unwrap();
    let _ = std::os::unix::fs::symlink("/Applications/Google Chrome.app", h.programmas.join("Google Chrome.app"));
    // Een kopie van de bundel, want neerzetten verplaatst.
    let kopie = wortel.join("ontvangen");
    verhuis_kern::herstel::kopieer_recursief(map, &kopie).unwrap();
    let u = ChromiumHersteller { d: d(kc) }.neerzetten(inhoud, &kopie, &mut h).unwrap();
    println!("{naam}: {:?} {:?}", u.status, u.regels.iter().map(|r| &r.nl).collect::<Vec<_>>());
    h.thuis.join(CHROME)
}

#[test]
#[ignore]
fn echte_chrome() {
    let proef = PathBuf::from(std::env::var("B_PROEF").expect("B_PROEF"));
    let bron_thuis = proef.join("bron");
    let mock = BrowserSleutel::mac(b"mock_password");
    let kop = verhuis_kern::platform::browsers::sqlite::eerste_kop(&bron_thuis.join(CHROME).join("Default/Cookies")).expect("cookie van de bron");
    println!("kop van deze Chrome: {}", String::from_utf8_lossy(&kop));
    let _ = KOP.set(kop);

    // Inpakken met de echte `security` op een testsleutelhanger.
    let omg = omgeving(Os::Mac, &bron_thuis, Arc::new(Echt));
    let v = ChromiumVerzamelaar { d: d(&proef.join("bron.keychain-db")) };
    let (_, inhoud, map) = pak_in(&v, &omg, "browser:chrome", &proef);
    assert!(map.join("geheim.json").is_file(), "sleutel gelezen uit de testsleutelhanger");
    let c = lees_cookie(&map.join("data/Default/Cookies"), &mock, "verhuis").unwrap();
    assert_eq!(c.as_deref(), Some("ingelogd-42"), "kopie via de backup-API is leesbaar");
    println!("bundel: cookie gelezen: {c:?}");

    // A: doel zonder sleutel. Wij zetten het wachtwoord van de bron terug.
    doel(&proef, "doel-a", &proef.join("doel-a.keychain-db"), &inhoud, &map);

    // B: bron met een andere sleutel, doel heeft al "mock_password": wij zetten om.
    let map_b = proef.join("bundel-b");
    verhuis_kern::herstel::kopieer_recursief(&map, &map_b).unwrap();
    let anders = BrowserSleutel::mac(b"anders");
    zet_om(&map_b.join("data/Default/Cookies"), &mock, &anders, b"v10").unwrap();
    fs::write(map_b.join("geheim.json"), r#"{"soort":"mac","dienst":"Chrome Safe Storage","account":"Chrome","wachtwoord":"anders"}"#).unwrap();
    doel(&proef, "doel-b", &proef.join("doel-b.keychain-db"), &inhoud, &map_b);

    // D: alsof de bron Windows was (AES-256-GCM), doel Mac met "mock_password".
    let map_d = proef.join("bundel-d");
    verhuis_kern::herstel::kopieer_recursief(&map, &map_d).unwrap();
    let win = BrowserSleutel::Gcm([9u8; 32]);
    zet_om(&map_d.join("data/Default/Cookies"), &mock, &win, b"v10").unwrap();
    use base64::Engine;
    let k = base64::engine::general_purpose::STANDARD.encode([9u8; 32]);
    fs::write(map_d.join("geheim.json"), format!(r#"{{"soort":"windows","sleutel":"{k}"}}"#)).unwrap();
    let mut inhoud_d = inhoud.clone();
    inhoud_d.meta["os"] = serde_json::json!("windows");
    let pad_d = doel(&proef, "doel-d", &proef.join("doel-d.keychain-db"), &inhoud_d, &map_d);
    let c = lees_cookie(&pad_d.join("Default/Cookies"), &mock, "verhuis").unwrap();
    assert_eq!(c.as_deref(), Some("ingelogd-42"));
    let _ = v.naam();
}
