//! Rondgangen voor Mac-bronnen: scan op een nagemaakte thuismap en programmamap,
//! inpakken met MapInpakker, neerzetten met Herstel op een tijdelijke map.

mod a_hulp;

use a_hulp::*;
use std::fs;
use std::sync::{Arc, Mutex};
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status, Toestemming};
use verhuis_kern::platform::apps::{AppHersteller, AppMeta, AppsVerzamelaar};
use verhuis_kern::platform::apps::gegevens::GegevensHersteller;
use verhuis_kern::platform::Verzamelaar;

const RECTANGLE_JSON: &str = r#"{
  "token": "rectangle", "name": ["Rectangle"], "homepage": "https://rectangleapp.com/",
  "url": "https://github.com/rxhanson/Rectangle/releases/download/v2.0.5/Rectangle2.0.5.dmg",
  "version": "2.0.5", "sha256": "SHA",
  "artifacts": [{"uninstall": [{"quit": "com.knollsoft.Rectangle"}]},
                {"app": ["Rectangle.app"], "target": "/Applications/Rectangle.app"},
                {"zap": [{"trash": ["~/Library/Preferences/com.knollsoft.Rectangle.plist"]}]}],
  "depends_on": {"macos": {">=": ["14"]}},
  "supported_platforms": ["golden_gate", "arm64_golden_gate", "tahoe", "arm64_tahoe"]
}"#;

fn rectangle_catalogus() -> Arc<NepCatalogus> {
    NepCatalogus::met(vec![cat_app(
        "rectangle",
        "Rectangle",
        Some("rectangle"),
        None,
        &["com.knollsoft.Rectangle"],
        &["Rectangle.app"],
        None,
    )])
}

fn mdls(n: &Nep, id: &str, grootte: u64) {
    n.antwoord("mdls", &format!("kMDItemAppStoreAdamID = {id}\nkMDItemLogicalSize    = {grootte}\n"));
}

#[test]
fn mac_app_via_catalogus_dmg() {
    let p = Proef::new();
    let (thuis, progs) = (p.pad("bron/thuis"), p.pad("bron/Applications"));
    maak_app(&progs, "Rectangle.app", "com.knollsoft.Rectangle", "0.98", "arm64", false);
    maak_app(&progs, "Safari.app", "com.apple.Safari", "26.0", "arm64", false);
    fs::create_dir_all(&thuis).unwrap();
    let nep = Arc::new(Nep::default());
    mdls(&nep, "(null)", 9_000_000);

    let dmg = nep_dmg();
    let url = "https://github.com/rxhanson/Rectangle/releases/download/v2.0.5/Rectangle2.0.5.dmg";
    let mut net = NepNet::default();
    net.teksten.push(("cask/rectangle.json".into(), RECTANGLE_JSON.replace("SHA", &sha256(&dmg))));
    net.downloads.insert(url.into(), dmg.clone());
    let net = Arc::new(net);
    let d = diensten(rectangle_catalogus(), net.clone());

    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Mac, &thuis, &progs, nep.clone(), true);
    let lijst = v.scan(&omg).unwrap();
    assert!(lijst.iter().all(|o| !o.id.contains("safari")), "Apple-apps horen er niet bij");
    let o = vind(&lijst, "app:rectangle");
    assert_eq!(o.naar_mac, Dekking::Volledig);
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));
    assert_eq!(o.grootte, 0, "met een cask gaat de bundel niet mee");
    let meta = AppMeta::van(&o.meta);
    assert_eq!(meta.cask.as_deref(), Some("rectangle"));
    assert_eq!(meta.archs, vec!["arm64"]);
    assert!(!meta.bundel_mee);

    let bundel = p.pad("bundel");
    let inh = inpakken(&v, o, &omg, &bundel);
    assert_eq!(inh.code, "app");
    assert!(!bundel.join(&inh.map).join("bundel").exists());

    // Neerzetten op een nieuwe Mac.
    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let uit = Arc::new(Nep::default());
    uit.inhoud.lock().unwrap().extend([
        ("Rectangle.app/Contents/Info.plist".to_string(), "<plist/>".to_string()),
        ("Rectangle.app/Contents/MacOS/Rectangle".to_string(), "exe".to_string()),
    ]);
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "aarch64"), omg.apparaat.clone(), &p, uit.clone());
    let meldingen = Arc::new(Mutex::new(vec![]));
    let m2 = meldingen.clone();
    h.melder = Arc::new(move |v| m2.lock().unwrap().push(v));
    let hs = AppHersteller::new(d.clone());
    let u = zet_neer(&hs, &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(p.pad("doel/Applications/Rectangle.app/Contents/MacOS/Rectangle").is_file());
    assert!(uit.heeft("hdiutil attach -nobrowse -readonly -noautoopen -mountpoint"));
    assert!(uit.heeft("hdiutil detach"));
    assert!(uit.heeft("xattr -w com.apple.quarantine"));
    assert!(!uit.heeft("codesign --verify"), "met sha256 geen extra ondertekeningscontrole");
    assert!(meldingen.lock().unwrap().iter().any(|v| v.fase == "installeren" && v.gedaan == dmg.len() as u64));
    assert!(net.opgehaald.lock().unwrap().iter().any(|u| u == "https://formulae.brew.sh/api/cask/rectangle.json"));

    // Nog een keer: stond er al.
    let u2 = zet_neer(&hs, &inh, &bundel, &mut h);
    assert_eq!(u2.status, Status::Overgeslagen);

    // Ongedaan maken haalt de app weer weg.
    let fouten = terugdraaien(&p.pad("terug"), uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert!(!p.pad("doel/Applications/Rectangle.app").exists());
}

#[test]
fn mac_cask_verkeerde_sha256_installeert_niets() {
    let p = Proef::new();
    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let dmg = nep_dmg();
    let url = "https://github.com/rxhanson/Rectangle/releases/download/v2.0.5/Rectangle2.0.5.dmg";
    let mut net = NepNet::default();
    net.teksten.push(("cask/rectangle.json".into(), RECTANGLE_JSON.replace("SHA", &"0".repeat(64))));
    net.downloads.insert(url.into(), dmg);
    let d = diensten(rectangle_catalogus(), Arc::new(net));
    let uit = Arc::new(Nep::default());
    uit.inhoud.lock().unwrap().push(("Rectangle.app/Contents/Info.plist".into(), "x".into()));
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "aarch64"), apparaat(Os::Mac, &doel_thuis, "aarch64"), &p, uit.clone());
    let meta = AppMeta { os: Some(Os::Mac), naam: "Rectangle".into(), sleutel: Some("rectangle".into()), ..Default::default() };
    let inh = verhuis_kern::model::OnderdeelInhoud {
        id: "app:rectangle".into(),
        soort: verhuis_kern::model::Soort::Apps,
        naam: verhuis_kern::model::Tekst::new("Rectangle", "Rectangle"),
        code: "app".into(),
        map: "onderdelen/app_rectangle".into(),
        hoort_bij: None,
        grootte: 0,
        meta: meta.json(),
    };
    let bundel = p.pad("bundel");
    fs::create_dir_all(bundel.join(&inh.map)).unwrap();
    let u = zet_neer(&AppHersteller::new(d), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Mislukt);
    assert!(!uit.heeft("hdiutil"), "niets openen bij een verkeerde download");
    assert!(!p.pad("doel/Applications/Rectangle.app").exists());
    assert!(!u.handmatig.is_empty());
}

#[test]
fn mac_cask_zip_zonder_controlegetal_vraagt_ondertekening() {
    let p = Proef::new();
    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let json = r#"{"token":"hiddenbar","name":["Hidden Bar"],"url":"https://voorbeeld.nl/Hidden.zip","version":"1.9","sha256":"no_check",
      "artifacts":[{"app":["Hidden Bar.app"],"target":"/Applications/Hidden Bar.app"}],"depends_on":{}}"#;
    let mut net = NepNet::default();
    net.teksten.push(("cask/hiddenbar.json".into(), json.into()));
    net.downloads.insert("https://voorbeeld.nl/Hidden.zip".into(), b"PK\x03\x04rest".to_vec());
    let cat = NepCatalogus::met(vec![cat_app("hiddenbar", "Hidden Bar", Some("hiddenbar"), None, &["com.dwarvesv.minimalbar"], &["Hidden Bar.app"], None)]);
    let d = diensten(cat, Arc::new(net));
    let uit = Arc::new(Nep::default());
    uit.inhoud.lock().unwrap().push(("Hidden Bar.app/Contents/Info.plist".into(), "x".into()));
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "aarch64"), apparaat(Os::Windows, &doel_thuis, "x86_64"), &p, uit.clone());
    let meta = AppMeta { os: Some(Os::Windows), naam: "Hidden Bar".into(), sleutel: Some("hiddenbar".into()), ..Default::default() };
    let inh = verhuis_kern::model::OnderdeelInhoud {
        id: "app:hiddenbar".into(),
        soort: verhuis_kern::model::Soort::Apps,
        naam: verhuis_kern::model::Tekst::new("Hidden Bar", "Hidden Bar"),
        code: "app".into(),
        map: "onderdelen/app_hiddenbar".into(),
        hoort_bij: None,
        grootte: 0,
        meta: meta.json(),
    };
    let bundel = p.pad("bundel");
    fs::create_dir_all(bundel.join(&inh.map)).unwrap();
    let u = zet_neer(&AppHersteller::new(d), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(uit.heeft("ditto -x -k"));
    assert!(uit.heeft("codesign --verify --deep --strict"));
    assert!(uit.heeft("spctl --assess --type execute"));
    assert!(p.pad("doel/Applications/Hidden Bar.app/Contents/Info.plist").is_file());
}

#[test]
fn app_store_app() {
    let p = Proef::new();
    let (thuis, progs) = (p.pad("bron/thuis"), p.pad("bron/Applications"));
    fs::create_dir_all(&thuis).unwrap();
    maak_app(&progs, "Pages.app", "com.apple.iWork.Pages", "14.4", "arm64", true);
    let nep = Arc::new(Nep::default());
    mdls(&nep, "409201541", 700_000_000);
    let d = diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Mac, &thuis, &progs, nep.clone(), true);
    let lijst = v.scan(&omg).unwrap();
    let o = vind(&lijst, "app:com.apple.iwork.pages");
    assert_eq!(o.naar_mac, Dekking::Volledig);
    let meta = AppMeta::van(&o.meta);
    assert!(meta.app_store && !meta.bundel_mee);
    assert_eq!(meta.mas, Some(409201541));
    let bundel = p.pad("bundel");
    let inh = inpakken(&v, o, &omg, &bundel);
    assert!(!bundel.join(&inh.map).join("bundel").exists(), "App Store-apps nooit als bundel");

    // Zonder mas: een stap met de knop naar de App Store.
    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let uit = Arc::new(Nep::default());
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "aarch64"), omg.apparaat.clone(), &p, uit.clone());
    let u = zet_neer(&AppHersteller::new(d.clone()), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Deels);
    assert_eq!(u.handmatig[0].open.as_deref(), Some("macappstore://apps.apple.com/app/id409201541"));

    // Met mas: installeren.
    let mas = p.pad("mas");
    fs::write(&mas, "").unwrap();
    let mut d2 = d.clone();
    d2.mas_paden = vec![mas.clone()];
    let u = zet_neer(&AppHersteller::new(d2), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt);
    assert!(uit.heeft(&format!("{} install 409201541", mas.display())));
}

#[test]
fn app_zonder_treffer_bundel_gaat_mee() {
    let p = Proef::new();
    let (thuis, progs) = (p.pad("bron/thuis"), p.pad("bron/Applications"));
    fs::create_dir_all(&thuis).unwrap();
    maak_app(&progs.join("Hulpmiddelen"), "Eigen.app", "nl.voorbeeld.eigen", "1.0", "arm64", false);
    let nep = Arc::new(Nep::default());
    mdls(&nep, "(null)", 4321);
    let d = diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Mac, &thuis, &progs, nep, true);
    let lijst = v.scan(&omg).unwrap();
    let o = vind(&lijst, "app:nl.voorbeeld.eigen");
    assert_eq!(o.grootte, 4321);
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));
    assert!(AppMeta::van(&o.meta).bundel_mee);
    let bundel = p.pad("bundel");
    let inh = inpakken(&v, o, &omg, &bundel);
    let in_bundel = bundel.join(&inh.map).join("bundel/Eigen.app");
    assert!(in_bundel.join("Contents/Resources/Caches/hoort-bij-de-app.txt").is_file(), "bundel heel, ook mappen die Caches heten");
    assert!(AppMeta::van(&inh.meta).pad.is_none(), "geen bronpad in het manifest");

    // Intel-Mac als doel: arm64-app kan niet.
    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let uit = Arc::new(Nep::default());
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, uit.clone());
    let u = zet_neer(&AppHersteller::new(d.clone()), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Mislukt);

    // Apple silicon: neerzetten.
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "aarch64"), omg.apparaat.clone(), &p, uit.clone());
    let u = zet_neer(&AppHersteller::new(d.clone()), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(fs::read(p.pad("doel/Applications/Eigen.app/Contents/MacOS/Eigen")).unwrap(), macho("arm64"));

    // Windows als doel: een stap met zoekknop.
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, uit);
    let u = zet_neer(&AppHersteller::new(d), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Deels);
    assert!(u.handmatig[0].open.as_deref().unwrap().starts_with("https://"));
}

#[test]
fn appdata_mac() {
    let p = Proef::new();
    let (thuis, progs) = (p.pad("bron/thuis"), p.pad("bron/Applications"));
    maak_app(&progs, "Rectangle.app", "com.knollsoft.Rectangle", "0.98", "arm64", false);
    maak_app(&progs, "Google Chrome.app", "com.google.Chrome", "131", "arm64", false);
    schrijf(&thuis.join("Library/Preferences/com.knollsoft.Rectangle.plist"), "binair");
    schrijf(&thuis.join("Library/Application Support/Rectangle/instellingen.json"), "{\"a\":1}");
    schrijf(&thuis.join("Library/Application Support/Rectangle/Caches/weg.bin"), "weg");
    schrijf(&thuis.join("Library/Containers/com.knollsoft.Rectangle/Data/Library/Preferences/x.plist"), "c");
    schrijf(&thuis.join("Library/Group Containers/ABCDE12345.com.knollsoft/gedeeld.db"), "g");
    schrijf(&thuis.join("Library/Application Support/Google/Chrome/Default/Bookmarks"), "van stroom B");
    let nep = Arc::new(Nep::default());
    mdls(&nep, "(null)", 1);
    nep.antwoord(
        "codesign -d --entitlements - --xml",
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>com.apple.security.application-groups</key><array><string>ABCDE12345.com.knollsoft</string></array></dict></plist>"#,
    );
    nep.antwoord("defaults export com.knollsoft.Rectangle -", "<?xml version=\"1.0\"?><plist><dict/></plist>");
    let d = diensten(rectangle_catalogus(), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d);
    let omg = omgeving(Os::Mac, &thuis, &progs, nep.clone(), false);
    let lijst = v.scan(&omg).unwrap();
    assert!(lijst.iter().all(|o| !o.id.starts_with("appdata:com.google")), "browsergegevens zijn van stroom B");
    let o = vind(&lijst, "appdata:com.knollsoft.Rectangle");
    assert_eq!(o.hoort_bij.as_deref(), Some("app:rectangle"));
    assert!(o.vraagt.contains(&Toestemming::VolledigeSchijftoegang));
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));
    assert_eq!(o.sluit_eerst, vec!["Rectangle"]);

    let bundel = p.pad("bundel");
    let inh = inpakken(&v, o, &omg, &bundel);
    assert_eq!(inh.code, "appdata.mac");
    let m = bundel.join(&inh.map);
    assert!(m.join("defaults.plist").is_file());
    assert!(!m.join("Library/Application Support/Rectangle/Caches").exists(), "zonder caches");

    let doel_thuis = p.pad("doel/thuis");
    schrijf(&doel_thuis.join("Library/Application Support/Rectangle/instellingen.json"), "nieuw apparaat");
    let uit = Arc::new(Nep::default());
    uit.code("defaults read", 1);
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "aarch64"), omg.apparaat.clone(), &p, uit.clone());
    let u = zet_neer(&GegevensHersteller, &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(fs::read_to_string(doel_thuis.join("Library/Application Support/Rectangle/instellingen.json")).unwrap(), "{\"a\":1}");
    assert!(doel_thuis.join("Library/Containers/com.knollsoft.Rectangle/Data/Library/Preferences/x.plist").is_file());
    assert!(doel_thuis.join("Library/Group Containers/ABCDE12345.com.knollsoft/gedeeld.db").is_file());
    assert!(uit.heeft("defaults import com.knollsoft.Rectangle "));

    let fouten = terugdraaien(&p.pad("terug"), uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert_eq!(fs::read_to_string(doel_thuis.join("Library/Application Support/Rectangle/instellingen.json")).unwrap(), "nieuw apparaat");
    assert!(!doel_thuis.join("Library/Containers/com.knollsoft.Rectangle").exists());
    assert!(uit.heeft("defaults delete com.knollsoft.Rectangle"));

    // Naar Windows: overgeslagen met uitleg.
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, uit);
    let u = zet_neer(&GegevensHersteller, &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Overgeslagen);
}

/// Echte `defaults`, op een proefdomein dat na afloop weer weg is.
#[test]
#[cfg(target_os = "macos")]
fn defaults_echt_op_proefdomein() {
    use verhuis_kern::uitvoer::{Echt, Uitvoerder};
    let dom = format!("nl.aaltun.verhuis.proef.a{}", std::process::id());
    let e = Echt;
    assert!(e.draai("defaults", &["write", &dom, "sleutel", "-string", "oud apparaat"], None).unwrap().ok());
    let p = Proef::new();
    let thuis = p.pad("thuis");
    fs::create_dir_all(&thuis).unwrap();
    // Inpakken: export.
    let o = verhuis_kern::model::Onderdeel {
        id: "appdata:proef".into(),
        soort: verhuis_kern::model::Soort::AppGegevens,
        naam: verhuis_kern::model::Tekst::new("proef", "proef"),
        uitleg: None,
        grootte: 0,
        aantal: None,
        standaard_aan: true,
        hoort_bij: None,
        naar_mac: Dekking::Volledig,
        naar_windows: Dekking::Volledig,
        icoon: None,
        vraagt: vec![],
        sluit_eerst: vec![],
        meta: serde_json::json!({"os": "mac", "domein": dom, "mappen": []}),
    };
    let omg = omgeving(Os::Mac, &thuis, &thuis, Arc::new(Echt), true);
    let bundel = p.pad("bundel");
    let inh = inpakken(&AppsVerzamelaar::new(diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()))), &o, &omg, &bundel);
    // Op het "nieuwe" apparaat staat al iets anders; neerzetten en terugdraaien.
    assert!(e.draai("defaults", &["write", &dom, "sleutel", "-string", "nieuw apparaat"], None).unwrap().ok());
    let mut h = herstel(apparaat(Os::Mac, &thuis, "aarch64"), apparaat(Os::Mac, &thuis, "aarch64"), &p, Arc::new(Echt));
    let u = zet_neer(&GegevensHersteller, &inh, &bundel, &mut h);
    let lees = || e.draai("defaults", &["read", &dom, "sleutel"], None).unwrap().tekst().trim().to_string();
    let na_zetten = lees();
    let fouten = terugdraaien(&p.pad("terug"), &Echt).unwrap();
    let na_terug = lees();
    let _ = e.draai("defaults", &["delete", &dom], None);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(na_zetten, "oud apparaat");
    assert!(fouten.is_empty(), "{fouten:?}");
    assert_eq!(na_terug, "nieuw apparaat");
}

/// Oude Intel-Mac met macOS 11 als bron: `codesign --xml` bestaat daar niet.
#[test]
fn oude_intel_mac_als_bron() {
    let p = Proef::new();
    let (thuis, progs) = (p.pad("bron/thuis"), p.pad("bron/Applications"));
    maak_app(&progs, "Rectangle.app", "com.knollsoft.Rectangle", "0.50", "x86_64", false);
    maak_app(&progs, "Hop.app", "nl.aaltun.hop", "1.0", "x86_64", false);
    schrijf(&thuis.join("Library/Group Containers/ABCDE12345.com.knollsoft/gedeeld.db"), "g");
    let nep = Arc::new(Nep::default());
    mdls(&nep, "(null)", 1);
    nep.code("codesign -d --entitlements - --xml", 1);
    nep.antwoord(
        "codesign -d --entitlements :-",
        r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict><key>com.apple.security.application-groups</key><array><string>ABCDE12345.com.knollsoft</string></array></dict></plist>"#,
    );
    let d = diensten(rectangle_catalogus(), Arc::new(NepNet::default()));
    let mut omg = omgeving(Os::Mac, &thuis, &progs, nep, true);
    omg.apparaat.os_versie = "11.7.10".into();
    omg.apparaat.arch = "x86_64".into();
    let lijst = AppsVerzamelaar::new(d).scan(&omg).unwrap();
    assert!(lijst.iter().all(|o| !o.id.contains("hop")), "Hop zelf hoort niet in de lijst");
    assert_eq!(AppMeta::van(&vind(&lijst, "app:rectangle").meta).archs, vec!["x86_64"]);
    let data = vind(&lijst, "appdata:com.knollsoft.Rectangle");
    assert_eq!(data.meta["mappen"], serde_json::json!(["Library/Group Containers/ABCDE12345.com.knollsoft"]));
}
