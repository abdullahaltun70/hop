//! Echte proef met `defaults` op deze Mac, ALLEEN op het domein `nl.aaltun.verhuis.proef.s`.
//! Staat op `#[ignore]`: draai bewust met
//! `cargo test -p verhuis-kern --test s_echt -- --ignored`.
//! Schrijft, leest terug, draait terug via het logboek en ruimt het domein op.

#![cfg(target_os = "macos")]

mod s_hulp;

use plist_s::Value;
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
        let mut genest = plist_s::Dictionary::new();
        genest.insert("a".into(), Value::Array(vec![Value::String("x & y".into()), Value::Boolean(true)]));
        genest.insert("b".into(), Value::Data(vec![0, 1, 2]));
        genest.insert("c".into(), Value::Real(1.5));
        let w: defaults::Wijziging = vec![
            ("bestaand".into(), Some(Value::Integer(7.into()))),
            ("nieuw".into(), Some(Value::Dictionary(genest.clone()))),
            ("weg".into(), if host { None } else { None }),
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
