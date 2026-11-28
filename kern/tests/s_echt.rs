//! Echte proef met `defaults` op deze Mac, ALLEEN op het domein `nl.aaltun.verhuis.proef.s`.
//! Staat op `#[ignore]`: draai bewust met
//! `cargo test -p verhuis-kern --test s_echt -- --ignored`.
//! Schrijft, leest terug, draait terug via het logboek en ruimt het domein op.

#![cfg(target_os = "macos")]

mod s_hulp;

use plist::Value;
use std::sync::Arc;
use verhuis_kern::herstel::{terugdraaien, Herstel};
use verhuis_kern::model::Os;
use verhuis_kern::platform::systeem::defaults;
use verhuis_kern::uitvoer::{Echt, Uitvoerder};

const DOMEIN: &str = "nl.aaltun.verhuis.proef.s";

fn d(args: &[&str]) {
    let u = Echt.draai("defaults", args, None).unwrap();
    assert!(u.ok(), "defaults {args:?}: {}", u.fout());
}

#[test]
#[ignore]
fn defaults_echt_schrijven_en_terugdraaien() {
    let t = tempfile::tempdir().unwrap();
    // Beginstand op het proefdomein.
    let _ = Echt.draai("defaults", &["delete", DOMEIN], None);
    d(&["write", DOMEIN, "bestaand", "-int", "5"]);
    d(&["write", DOMEIN, "weg", "-string", "blijf terug"]);
    for host in [false, true] {
        if host {
            let _ = Echt.draai("defaults", &["-currentHost", "delete", DOMEIN], None);
        }
        let echt: Arc<dyn Uitvoerder> = Arc::new(Echt);
        let mut h = Herstel::new(
            s_hulp::apparaat(Os::Mac, t.path().join("doel")),
            s_hulp::apparaat(Os::Mac, s_hulp::eigen_thuis(Os::Mac)),
            t.path().join("doel"),
            t.path().join("apps"),
            t.path().join(if host { "terug-host" } else { "terug" }),
            echt,
        );
        let mut genest = plist::Dictionary::new();
        genest.insert("a".into(), Value::Array(vec![Value::String("x & y".into()), Value::Boolean(true)]));
        genest.insert("b".into(), Value::Data(vec![0, 1, 2]));
        genest.insert("c".into(), Value::Real(1.5));
        let w: defaults::Wijziging = vec![
            ("bestaand".into(), Some(Value::Integer(7.into()))),
            ("nieuw".into(), Some(Value::Dictionary(genest.clone()))),
            ("weg".into(), None),
        ];
        let (gelukt, mis) = defaults::schrijf(&mut h, DOMEIN, host, &w).unwrap();
        assert!(mis.is_empty(), "{mis:?}");
        let na = defaults::lees(&Echt, DOMEIN, host).unwrap();
        assert_eq!(na.get("bestaand").and_then(|v| v.as_signed_integer()), Some(7));
        assert_eq!(na.get("nieuw"), Some(&Value::Dictionary(genest)));
        assert!(na.get("weg").is_none());
        if !host {
            assert_eq!(gelukt, 3);
        }

        let fouten = terugdraaien(&t.path().join(if host { "terug-host" } else { "terug" }), &Echt).unwrap();
        assert!(fouten.is_empty(), "{fouten:?}");
        let terug = defaults::lees(&Echt, DOMEIN, host).unwrap();
        if host {
            assert!(terug.get("bestaand").is_none() && terug.get("nieuw").is_none(), "{terug:?}");
        } else {
            assert_eq!(terug.get("bestaand").and_then(|v| v.as_signed_integer()), Some(5));
            assert!(terug.get("nieuw").is_none());
            assert_eq!(terug.get("weg").and_then(|v| v.as_string()), Some("blijf terug"));
        }
    }
    // Opruimen.
    let _ = Echt.draai("defaults", &["delete", DOMEIN], None);
    let _ = Echt.draai("defaults", &["-currentHost", "delete", DOMEIN], None);
    assert!(defaults::lees(&Echt, DOMEIN, false).unwrap().is_empty());
}

/// Alleen lezen: scan de echte systeeminstellingen en ontwikkelaarsspullen van deze Mac en
/// laat zien wat er herkend wordt (namen en tellingen, geen waarden). Verandert niets.
#[test]
#[ignore]
fn echte_scan_alleen_lezen() {
    use verhuis_kern::platform::systeem::{dev::DevVerzamelaar, instellingen::SysteemVerzamelaar};
    use verhuis_kern::platform::{Omgeving, Verzamelaar};
    let thuis = std::path::PathBuf::from(std::env::var("HOME").unwrap());
    let omg = Omgeving {
        apparaat: s_hulp::apparaat(Os::Mac, thuis.clone()),
        thuis,
        programmas: "/Applications".into(),
        volledige_schijftoegang: false,
        uitvoerder: Arc::new(Echt),
        proef: true,
    };
    let begin = std::time::Instant::now();
    for v in [&SysteemVerzamelaar as &dyn Verzamelaar, &DevVerzamelaar] {
        for o in v.scan(&omg).unwrap() {
            println!("{:<28} {}", o.id, o.uitleg.map(|u| u.nl).unwrap_or_default());
        }
    }
    println!("scan in {:?}", begin.elapsed());
}

fn wacht(seconden: u64) {
    std::thread::sleep(std::time::Duration::from_secs(seconden));
}

fn op_runner() -> bool {
    std::env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
}

fn dock_tilesize() -> Option<i64> {
    defaults::lees(&Echt, "com.apple.dock", false).ok()?.get("tilesize")?.as_signed_integer()
}

fn huidige_achtergrond() -> String {
    let js = "ObjC.import('AppKit');var u=$.NSWorkspace.sharedWorkspace.desktopImageURLForScreen($.NSScreen.mainScreen);u.isNil()?'':u.path.js";
    Echt.draai("osascript", &["-l", "JavaScript", "-e", js], None).map(|u| u.tekst().trim().to_string()).unwrap_or_default()
}

/// ALLEEN op een GitHub-runner (wegwerpmachine): Dock, trackpad en achtergrond echt zetten
/// via de hersteller, controleren en terugdraaien. Op elke andere Mac doet hij niets.
#[test]
#[ignore]
fn runner_dock_trackpad_achtergrond_echt() {
    use verhuis_kern::model::{OnderdeelInhoud, Soort, Status, Tekst};
    use verhuis_kern::platform::systeem::instellingen::SysteemVerzamelaar;
    use verhuis_kern::platform::{Omgeving, Verzamelaar};
    if !op_runner() {
        eprintln!("overgeslagen: alleen op een GitHub-runner");
        return;
    }
    let thuis = std::path::PathBuf::from(std::env::var("HOME").unwrap());
    let versie = Echt.draai("sw_vers", &["-productVersion"], None).unwrap().tekst().trim().to_string();
    println!("macOS {versie}");
    let mut app = s_hulp::apparaat(Os::Mac, thuis.clone());
    app.os_versie = versie;
    let omg = Omgeving { apparaat: app.clone(), thuis: thuis.clone(), programmas: "/Applications".into(), volledige_schijftoegang: false, uitvoerder: Arc::new(Echt), proef: false };
    let t = tempfile::tempdir().unwrap();

    // Dock: echte scan en inpakken, dan een andere tegelgrootte neerzetten.
    let voor_tile = dock_tilesize();
    let voor_achtergrond = huidige_achtergrond();
    println!("voor: tilesize {voor_tile:?}, achtergrond {voor_achtergrond}");
    let lijst = SysteemVerzamelaar.scan(&omg).unwrap();
    let dock = lijst.iter().find(|o| o.id == "systeem:dock").expect("Dock gevonden");
    let (inh, map) = s_hulp::inpak(&SysteemVerzamelaar, dock, &omg, &t.path().join("staging"));
    let pl = map.join("mac/0.plist");
    let mut dict = defaults::parse(&std::fs::read(&pl).unwrap()).unwrap();
    let nieuw = if voor_tile == Some(61) { 62 } else { 61 };
    dict.insert("tilesize".into(), Value::Integer(nieuw.into()));
    std::fs::write(&pl, defaults::naar_xml(&dict).unwrap()).unwrap();

    let echt: Arc<dyn Uitvoerder> = Arc::new(Echt);
    let mut h = Herstel::new(app.clone(), app.clone(), thuis.clone(), "/Applications".into(), t.path().join("terug"), echt);
    let u = s_hulp::hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    println!("dock: {:?}", u.regels);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(dock_tilesize(), Some(nieuw));

    // Trackpad: tikken om te klikken aan.
    let (_, mis) = defaults::schrijf(&mut h, "com.apple.AppleMultitouchTrackpad", false, &vec![("Clicking".into(), Some(Value::Boolean(true)))]).unwrap();
    assert!(mis.is_empty());

    // Achtergrond.
    let bundel = t.path().join("bundel");
    std::fs::create_dir_all(bundel.join("afbeelding")).unwrap();
    std::fs::write(bundel.join("afbeelding/hop-proef.bmp"), s_hulp::bmp()).unwrap();
    let ach = OnderdeelInhoud {
        id: "systeem:achtergrond".into(),
        soort: Soort::Systeem,
        naam: Tekst::new("Achtergrond", "Wallpaper"),
        code: "systeem.achtergrond".into(),
        map: "onderdelen/systeem_achtergrond".into(),
        hoort_bij: None,
        grootte: 0,
        meta: serde_json::json!({ "afbeelding": "hop-proef.bmp", "systeem": false }),
    };
    let ua = s_hulp::hersteller(&ach.code).neerzetten(&ach, &bundel, &mut h).unwrap();
    println!("achtergrond: {:?} nu {}", ua.regels, huidige_achtergrond());
    assert_eq!(ua.status, Status::Gelukt, "{ua:?}");
    assert!(huidige_achtergrond().ends_with("hop-proef.bmp"));

    for o in h.na_opdrachten() {
        let a: Vec<&str> = o[1..].iter().map(|s| s.as_str()).collect();
        let r = Echt.draai(&o[0], &a, None).unwrap();
        println!("na: {o:?} -> {}", r.code);
    }

    let fouten = terugdraaien(&t.path().join("terug"), &Echt).unwrap();
    println!("terugdraaien: {fouten:?}");
    assert!(fouten.iter().all(|f| f.contains("WallpaperAgent") || f.contains("killall")), "{fouten:?}");
    assert_eq!(dock_tilesize(), voor_tile);
    assert!(!thuis.join("Pictures/Achtergronden/hop-proef.bmp").exists());
    // WallpaperAgent leest de oude keuze opnieuw; geef hem even.
    wacht(3);
    let na_achtergrond = huidige_achtergrond();
    println!("na terugdraaien: achtergrond {na_achtergrond}");
    assert!(!na_achtergrond.ends_with("hop-proef.bmp"), "achtergrond is niet teruggezet");
    let _ = Echt.draai("killall", &["Dock"], None);
}
