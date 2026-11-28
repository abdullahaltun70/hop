//! Stroom C: een nieuwere catalogus laden. Eigen testbestand (eigen proces), omdat
//! `ververs` de catalogus voor het hele proces vervangt.

use std::io::Write;
use verhuis_kern::catalogus::{op_sleutel, stand, ververs, zoek_mac, zoek_windows};

const KLEIN: &str = r#"{"versie":1,"datum":"2030-01-02","apps":[
 {"s":"proef-app","n":"Proef App","p":2,"c":"proef-app","a":["Proef App.app"],"b":["nl.aaltun.verhuis.proef.app"],
  "w":"Aaltun.ProefApp","wn":["Proef App"]},
 {"s":"winget:Aaltun.Alleen","n":"Alleen Windows","w":"Aaltun.Alleen","wn":["Alleen Windows"]}
]}"#;

#[test]
fn ververs_vervangt_en_weigert_kapotte_invoer() {
    // De meegebakken catalogus werkt eerst.
    let chrome = op_sleutel("google-chrome").expect("ingebakken catalogus");
    let oude_datum = stand().datum;

    // Kapot of leeg: fout, en de oude catalogus blijft.
    assert!(ververs(b"geen json").is_err());
    assert!(ververs(br#"{"versie":1,"datum":"2030-01-01","apps":[]}"#).is_err());
    assert!(ververs(&[0x1f, 0x8b, 0, 1, 2]).is_err());
    assert_eq!(stand().datum, oude_datum);
    assert!(op_sleutel("google-chrome").is_some());

    // Gzip werkt net zo goed als gewone JSON.
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(KLEIN.as_bytes()).unwrap();
    let gz = gz.finish().unwrap();
    let s = ververs(&gz).expect("nieuwe catalogus");
    assert_eq!(s.datum, "2030-01-02");
    assert_eq!(s.apps, 2);
    assert_eq!(s.gekoppeld, 1);

    let a = zoek_mac(Some("nl.aaltun.verhuis.proef.app"), "x.app").expect("op bundel-id");
    assert_eq!(a.sleutel, "proef-app");
    assert_eq!(zoek_mac(None, "Proef App.app").map(|a| a.sleutel.as_str()), Some("proef-app"));
    assert_eq!(zoek_windows(None, "Proef App 2.0 (x64)").map(|a| a.sleutel.as_str()), Some("proef-app"));
    assert_eq!(zoek_windows(Some("aaltun.alleen"), "").map(|a| a.sleutel.as_str()), Some("winget:Aaltun.Alleen"));
    assert!(op_sleutel("google-chrome").is_none(), "oude inhoud is vervangen");

    // Een eerder gegeven verwijzing blijft geldig.
    assert_eq!(chrome.naam, "Google Chrome");

    // Gewone JSON.
    ververs(KLEIN.as_bytes()).expect("gewone json");
}
