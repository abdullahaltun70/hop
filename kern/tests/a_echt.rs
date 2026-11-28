//! Echte proeven op deze Mac, met netwerk. Niet standaard: `cargo test -p verhuis-kern
//! --test a_echt -- --ignored --test-threads=1`. Installeert in een TIJDELIJKE
//! programmamap, nooit in /Applications.
#![cfg(target_os = "macos")]

mod a_hulp;

use a_hulp::*;
use std::fs;
use std::sync::{Arc, Mutex};
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{OnderdeelInhoud, Os, Soort, Status, Tekst};
use verhuis_kern::platform::apps::{AppHersteller, AppMeta, AppsVerzamelaar, Curl, Diensten};
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::uitvoer::{Echt, Uitvoerder};

fn installeer_echt(token: &str, app: &str) {
    let p = Proef::new();
    let thuis = p.pad("thuis");
    fs::create_dir_all(&thuis).unwrap();
    fs::create_dir_all(p.pad("doel/Applications")).unwrap();
    let cat = NepCatalogus::met(vec![cat_app(token, token, Some(token), None, &[], &[app], None)]);
    let d = Diensten { catalogus: cat, net: Arc::new(Curl), mas_paden: vec![] };
    let meta = AppMeta { os: Some(Os::Mac), naam: token.into(), sleutel: Some(token.into()), ..Default::default() };
    let id = format!("app:{token}");
    let inh = OnderdeelInhoud {
        id: id.clone(),
        soort: Soort::Apps,
        naam: Tekst::new(token, token),
        code: "app".into(),
        map: verhuis_kern::bundel::onderdeel_map(&id),
        hoort_bij: None,
        grootte: 0,
        meta: meta.json(),
    };
    let bundel = p.pad("bundel");
    fs::create_dir_all(bundel.join(&inh.map)).unwrap();
    let mut h = herstel(apparaat(Os::Mac, &thuis, std::env::consts::ARCH), apparaat(Os::Mac, &thuis, "aarch64"), &p, Arc::new(Echt));
    h.doel.os_versie = String::from_utf8(std::process::Command::new("sw_vers").arg("-productVersion").output().unwrap().stdout).unwrap().trim().into();
    let meldingen = Arc::new(Mutex::new(vec![]));
    let m2 = meldingen.clone();
    h.melder = Arc::new(move |v| m2.lock().unwrap().push(v));
    let begin = std::time::Instant::now();
    let u = zet_neer(&AppHersteller::new(d), &inh, &bundel, &mut h);
    println!("{token}: {:?} in {:?}: {:?}", u.status, begin.elapsed(), u.regels.iter().map(|r| &r.nl).collect::<Vec<_>>());
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    let pad = p.pad("doel/Applications").join(app);
    assert!(pad.join("Contents/Info.plist").is_file());
    let ps = pad.display().to_string();
    let e = Echt;
    let c = e.draai("codesign", &["--verify", "--deep", "--strict", &ps], None).unwrap();
    assert!(c.ok(), "handtekening heel na installeren: {}", c.fout());
    assert!(e.draai("xattr", &["-p", "com.apple.quarantine", &ps], None).unwrap().ok(), "quarantaine-vlag staat erop");
    let info = e.draai("hdiutil", &["info"], None).unwrap().tekst();
    assert!(!info.contains(&p.wortel.display().to_string()), "schijfkopie weer losgekoppeld");
    let m = meldingen.lock().unwrap();
    assert!(m.iter().any(|v| v.gedaan > 0 && v.totaal > 0), "voortgang van de download gemeld");
    drop(m);
    let fouten = terugdraaien(&p.pad("terug"), &Echt).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert!(!pad.exists());
}

#[test]
#[ignore]
fn echt_cask_uit_dmg() {
    installeer_echt("rectangle", "Rectangle.app");
}

#[test]
#[ignore]
fn echt_cask_uit_zip() {
    installeer_echt("maccy", "Maccy.app");
}

/// Alleen lezen: de echte programmamap en thuismap van deze Mac, zonder Volledige
/// schijftoegang (dus geen systeemvragen). Meet hoe lang de scan duurt.
#[test]
#[ignore]
fn echte_scan_deze_mac() {
    let thuis = std::path::PathBuf::from(std::env::var("HOME").unwrap());
    let omg = omgeving(Os::Mac, &thuis, std::path::Path::new("/Applications"), Arc::new(Echt), false);
    let v = AppsVerzamelaar::new(Diensten::standaard());
    let begin = std::time::Instant::now();
    let lijst = v.scan(&omg).unwrap();
    let duur = begin.elapsed();
    let apps: Vec<_> = lijst.iter().filter(|o| o.id.starts_with("app:")).collect();
    let data: Vec<_> = lijst.iter().filter(|o| o.id.starts_with("appdata:")).collect();
    println!("{} apps, {} appdata in {duur:?}", apps.len(), data.len());
    for o in &lijst {
        println!("  {} | {} | {} bytes | icoon {} | {:?}", o.id, o.naam.nl, o.grootte, o.icoon.is_some(), o.hoort_bij);
    }
    assert!(!apps.is_empty());
    assert!(apps.iter().all(|o| !o.id.starts_with("app:com.apple.") || verhuis_kern::platform::apps::AppMeta::van(&o.meta).app_store));
    assert!(apps.iter().filter(|o| o.icoon.is_some()).count() * 2 > apps.len(), "de meeste apps hebben een pictogram");
}
