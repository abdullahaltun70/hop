mod k_gemeen;

use k_gemeen::*;
use verhuis_kern::crypto::{self, InternetCode};
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::route::internet::{self, Relay};
use verhuis_kern::werk::{self, Klus};

#[test]
fn delen_met_index_en_laatste_vlag() {
    let k = crypto::willekeurig::<32>();
    let d = internet::verzegel_deel(&k, 3, false, b"deel drie");
    assert_eq!(internet::open_deel(&k, 3, &d).unwrap(), (b"deel drie".to_vec(), false));
    // Verwisseld: de relay geeft deel 3 als deel 4.
    assert!(internet::open_deel(&k, 4, &d).is_err());
    let l = internet::verzegel_deel(&k, 0, true, b"");
    assert_eq!(internet::open_deel(&k, 0, &l).unwrap(), (vec![], true));
    // Andere code, andere sleutel.
    assert!(internet::open_deel(&crypto::willekeurig::<32>(), 3, &d).is_err());
    assert!(internet::past(1 << 30));
    assert!(!internet::past(25_000_000_000));
}

/// Rondgang tegen de echte relay op workers.dev. Maakt één zending (telt mee voor de grens
/// van tien per IP per dag) en wist hem na afloop. Alleen op verzoek:
/// `cargo test -p verhuis-kern --test k_internet -- --ignored`.
#[test]
#[ignore]
fn rondgang_internet_via_de_relay() {
    let basis = std::env::var("VERHUIS_RELAY").unwrap_or_else(|_| internet::RELAY_RESERVE.to_string());
    let relay = Relay::new(&basis).unwrap();
    let t = tempfile::tempdir().unwrap();
    let oud = t.path().join("oud");
    // Ruim 20 MiB, dus minstens drie delen (plan, een vol deel, de rest).
    maak_bestanden(&oud.join("Proef"), 6, 3_500_000);
    let omg = omgeving(&oud);
    let v: Vec<Box<dyn Verzamelaar>> = vec![Box::new(NepVerzamelaar)];
    let scan = werk::scan(&v, &omg, &Klus::stil());
    let keuze = vec!["bestanden:proef".to_string(), "systeem:proef".to_string()];
    let code = InternetCode::nieuw();

    // De ontvanger begint terwijl de verzender nog bezig is.
    let (r2, c2) = (relay.clone(), code.clone());
    let wortel = t.path().join("ontvangen");
    let w2 = wortel.clone();
    let ontvanger = std::thread::spawn(move || {
        let ingetypt = c2.weergave().to_lowercase().replace('-', " ");
        werk::ontvang_internet(&ingetypt, &r2, &w2, &Klus::stil())
    });
    werk::verstuur_internet(&code, &relay, &scan, &keuze, &v, &omg, &Klus::stil()).unwrap();
    let sessie = ontvanger.join().unwrap().unwrap();
    let map = wortel.join(&sessie);
    assert_eq!(inhoud_van(&oud.join("Proef")), inhoud_van(&map.join("onderdelen/bestanden_proef/inhoud")));
    // Na een geslaagde ontvangst is de zending gewist.
    assert!(relay.status(&code.zending_id()).unwrap().is_none());
}

/// Een code die niet bestaat: na het geduld een duidelijke melding. Maakt geen zending.
#[test]
#[ignore]
fn onbekende_code_via_de_relay() {
    let relay = Relay::new(internet::RELAY_RESERVE).unwrap();
    let code = InternetCode::nieuw();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let e = internet::Ophaler::new(relay, &code, stop, std::time::Duration::from_secs(1)).err().unwrap();
    assert!(werk::als_tekst(&e).nl.contains("ken ik niet"));
    let e = werk::ontvang_internet("ABC", &Relay::new(internet::RELAY_RESERVE).unwrap(), std::path::Path::new("/tmp"), &Klus::stil())
        .unwrap_err();
    assert!(werk::als_tekst(&e).nl.contains("20 tekens"));
}
