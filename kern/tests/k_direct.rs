mod k_gemeen;

use k_gemeen::*;
use std::fs;
use std::io::Write;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use verhuis_kern::bundel::{BundelSchrijver, Plan};
use verhuis_kern::pak::Inpakker;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::route::direct::{self, Gebeurtenis};
use verhuis_kern::werk::{self, DirectOntvangst, DirectOpties, Klus};

fn verzamelaars() -> Vec<Box<dyn Verzamelaar>> {
    vec![Box::new(NepVerzamelaar)]
}

fn andere_code(code: &str) -> String {
    let n: u32 = code.parse().unwrap();
    format!("{:06}", (n + 1) % 1_000_000)
}

type Log = Arc<Mutex<Vec<String>>>;

/// Start een ontvanger in een eigen draad. Geeft (code, poort, gebeurtenissen, draad).
fn start_ontvanger(
    wortel: &Path,
    poort: u16,
) -> (Arc<DirectOntvangst>, Log, std::thread::JoinHandle<anyhow::Result<String>>) {
    let thuis = wortel.join("nieuw");
    let o = Arc::new(DirectOntvangst::start_op(&apparaat("Nieuwe Mac", &thuis), &wortel.join("ontvangen"), false, poort).unwrap());
    let log = Arc::new(Mutex::new(vec![]));
    let (o2, log2) = (o.clone(), log.clone());
    let draad = std::thread::spawn(move || {
        o2.wacht(&Klus::stil(), &|g| {
            let t = match g {
                Gebeurtenis::Verbonden { van } => format!("verbonden {}", van.naam),
                Gebeurtenis::FouteCode { over } => format!("fout {over}"),
                Gebeurtenis::NieuweCode { .. } => "nieuwe code".to_string(),
                Gebeurtenis::Verbroken => "verbroken".to_string(),
            };
            log2.lock().unwrap().push(t);
        })
    });
    (o, log, draad)
}

#[test]
fn rondgang_direct_met_foute_code_en_hervatten() {
    let t = tempfile::tempdir().unwrap();
    let oud = t.path().join("oud");
    // 8 bestanden van 1 MiB, zodat afbreken na 3 MiB echt halverwege is.
    maak_bestanden(&oud.join("Proef"), 8, 1 << 20);
    let omg = omgeving(&oud);
    let v = verzamelaars();
    let scan = werk::scan(&v, &omg, &Klus::stil());
    let keuze: Vec<String> = vec!["bestanden:proef".into(), "systeem:proef".into(), "dev:kapot".into()];

    let (o, log, draad) = start_ontvanger(t.path(), 0);
    let adres = &format!("127.0.0.1:{}", o.poort());
    let code = o.code();

    // Verkeerde code: duidelijke melding, geen nieuwe poging.
    let e = werk::verstuur_direct(adres, &andere_code(&code), &scan, &keuze, &v, &omg, &Klus::stil(), &DirectOpties::default())
        .unwrap_err();
    assert_eq!(werk::als_tekst(&e).nl, "Die code klopt niet. Kijk nog eens op het nieuwe apparaat.");

    // Goede code, maar de eerste verbinding breekt na 3 MiB: hij verbindt opnieuw en hervat.
    let opties = DirectOpties { pogingen: 3, wacht: Duration::from_millis(200), breek_na: Some(3 << 20) };
    werk::verstuur_direct(adres, &code, &scan, &keuze, &v, &omg, &Klus::stil(), &opties).unwrap();
    let sessie = draad.join().unwrap().unwrap();

    let map = t.path().join("ontvangen").join(&sessie);
    assert_eq!(inhoud_van(&oud.join("Proef")), inhoud_van(&map.join("onderdelen/bestanden_proef/inhoud")));
    let m = verhuis_kern::bundel::lees_manifest(&map).unwrap();
    assert_eq!(m.onderdelen.len(), 2);
    assert_eq!(m.mislukt.len(), 1);
    assert!(!map.join(".zending").exists());
    let log = log.lock().unwrap().clone();
    assert_eq!(log[0], "fout 2", "{log:?}");
    assert!(log.contains(&"verbroken".to_string()), "{log:?}");
    assert_eq!(log.iter().filter(|l| *l == "verbonden Oude Mac").count(), 2, "{log:?}");
}

#[test]
fn drie_foute_codes_geven_een_nieuwe_code() {
    let t = tempfile::tempdir().unwrap();
    let oud = t.path().join("oud");
    maak_bestanden(&oud.join("Proef"), 2, 1000);
    let omg = omgeving(&oud);
    let v = verzamelaars();
    let scan = werk::scan(&v, &omg, &Klus::stil());
    let keuze = vec!["bestanden:proef".to_string()];
    let (o, log, draad) = start_ontvanger(t.path(), 0);
    let adres = &format!("127.0.0.1:{}", o.poort());
    let code = o.code();
    let fout = andere_code(&code);
    let mut teksten = vec![];
    for _ in 0..3 {
        let e = werk::verstuur_direct(adres, &fout, &scan, &keuze, &v, &omg, &Klus::stil(), &DirectOpties::default()).unwrap_err();
        teksten.push(werk::als_tekst(&e).nl);
    }
    assert!(teksten[2].contains("drie keer"), "{teksten:?}");
    let nieuw = o.code();
    assert_ne!(nieuw, code, "na drie fouten hoort er een nieuwe code te zijn");
    assert_eq!(*log.lock().unwrap(), vec!["fout 2", "fout 1", "nieuwe code"]);
    // De oude code werkt niet meer, de nieuwe wel.
    assert!(werk::verstuur_direct(adres, &code, &scan, &keuze, &v, &omg, &Klus::stil(), &DirectOpties::default()).is_err());
    werk::verstuur_direct(adres, &nieuw, &scan, &keuze, &v, &omg, &Klus::stil(), &DirectOpties::default()).unwrap();
    draad.join().unwrap().unwrap();
}

#[test]
fn hervatten_slaat_complete_bestanden_over() {
    let t = tempfile::tempdir().unwrap();
    let oud = t.path().join("oud");
    maak_bestanden(&oud.join("Proef"), 6, 1 << 20);
    let (o, _log, draad) = start_ontvanger(t.path(), 0);
    let adressen: Vec<SocketAddr> = vec![format!("127.0.0.1:{}", o.poort()).parse().unwrap()];
    let app = apparaat("Oude Mac", &oud);
    let zending = "0123456789abcdef0123456789abcdef";
    let stop = Arc::new(AtomicBool::new(false));
    let plan = Plan::new(app.clone(), &[onderdeel("bestanden:proef", verhuis_kern::model::Soort::Bestanden, 6 << 20)]);

    // Eerste poging: halverwege afgebroken.
    let verb = direct::verbind(&adressen, &o.code(), &app, zending, &stop).unwrap();
    assert!(verb.compleet.is_empty());
    assert_eq!(verb.ontvanger.naam, "Nieuwe Mac");
    let r = verb.verstuur(stop.clone(), |w| {
        let mut b = BundelSchrijver::new(w, &plan)?;
        b.begin_onderdeel("bestanden:proef");
        b.bestand("inhoud/bestand-0.bin", &oud.join("Proef/bestand-0.bin"))?;
        b.bestand("inhoud/bestand-2.bin", &oud.join("Proef/bestand-2.bin"))?;
        b.binnen_mut().flush()?;
        anyhow::bail!(std::io::Error::new(std::io::ErrorKind::BrokenPipe, "proef"))
    });
    assert!(r.is_err());

    // Tweede poging: de ontvanger noemt wat compleet is en dat wordt overgeslagen.
    let mut verb = None;
    for _ in 0..50 {
        match direct::verbind(&adressen, &o.code(), &app, zending, &stop) {
            Ok(v) if !v.compleet.is_empty() => {
                verb = Some(v);
                break;
            }
            _ => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    let verb = verb.expect("tweede verbinding met complete bestanden");
    let paden: Vec<&str> = verb.compleet.iter().map(|c| c.pad.as_str()).collect();
    assert!(paden.contains(&"onderdelen/bestanden_proef/inhoud/bestand-0.bin"), "{paden:?}");
    let compleet = verb.compleet.clone();
    let overgeslagen = Arc::new(Mutex::new(0u64));
    let ov = overgeslagen.clone();
    verb.verstuur(stop.clone(), |w| {
        let mut b = BundelSchrijver::new(w, &plan)?.met_overslaan(&compleet);
        b.begin_onderdeel("bestanden:proef");
        b.map("inhoud", &oud.join("Proef"), &verhuis_kern::pak::standaard_filter)?;
        *ov.lock().unwrap() = b.overgeslagen();
        let m = verhuis_kern::model::Manifest {
            versie: 1,
            bron: app.clone(),
            gemaakt: "2026-11-28T00:00:00Z".into(),
            onderdelen: vec![],
            mislukt: vec![],
        };
        b.afsluiten(&m)?;
        Ok(())
    })
    .unwrap();
    // Het tweede bestand zat bij het afbreken nog deels in het framebuffer; het eerste was compleet.
    assert!(*overgeslagen.lock().unwrap() >= 1 << 20, "minstens het eerste bestand van 1 MiB overgeslagen");
    let sessie = draad.join().unwrap().unwrap();
    let map = t.path().join("ontvangen").join(sessie);
    assert_eq!(inhoud_van(&oud.join("Proef")), inhoud_van(&map.join("onderdelen/bestanden_proef/inhoud")));
}

#[test]
fn annuleren_stopt_het_wachten() {
    let t = tempfile::tempdir().unwrap();
    let o = DirectOntvangst::start_op(&apparaat("Nieuw", t.path()), &t.path().join("ontvangen"), false, 0).unwrap();
    let klus = Klus::stil();
    let stop = klus.stop.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let e = o.wacht(&klus, &|_| {}).unwrap_err();
    assert_eq!(werk::als_tekst(&e).nl, "Gestopt.");
}

#[test]
fn verkeerd_adres() {
    let e = direct::adressen_voor("bestaat-niet._verhuis._tcp.local.").unwrap_err();
    assert!(werk::als_tekst(&e).nl.contains("niet meer vinden"));
    assert_eq!(direct::adressen_voor("192.168.1.20:5000").unwrap().len(), 1);
    assert_eq!(direct::adressen_voor("[fe80::1%5]:5000").unwrap().len(), 1);
    // Niemand luistert op deze poort.
    let stop = AtomicBool::new(false);
    let app = apparaat("x", Path::new("/tmp"));
    let e = direct::verbind(&["127.0.0.1:47199".parse().unwrap()], "123456", &app, "00", &stop).err().unwrap();
    assert!(werk::als_tekst(&e).nl.contains("niet bereiken"));
    let _ = fs::metadata("/");
}

/// mDNS op deze Mac: de ontvanger meldt zich en de zoeker vindt hem. Roept echt op het
/// lokale netwerk, dus alleen op verzoek: `cargo test --test k_direct -- --ignored mdns`.
#[test]
#[ignore]
fn mdns_vindt_de_ontvanger() {
    let t = tempfile::tempdir().unwrap();
    let mut a = apparaat("MacBook van Proef", t.path());
    a.naam = "MacBook van Proef".into();
    let o = DirectOntvangst::start_op(&a, &t.path().join("ontvangen"), true, 47114).unwrap();
    let z = direct::Zoeker::start().unwrap();
    let eind = std::time::Instant::now() + Duration::from_secs(10);
    let mut gevonden = None;
    while std::time::Instant::now() < eind {
        if let Some(direct::Zoekbericht::Gevonden(g)) = z.volgende(Duration::from_millis(500)) {
            if g.naam == "MacBook van Proef" {
                gevonden = Some(g);
                break;
            }
        }
    }
    let g = gevonden.expect("ontvanger niet gevonden via mDNS");
    assert_eq!(g.os, Some(verhuis_kern::model::Os::Mac));
    assert!(g.adressen.iter().all(|a| a.port() == 47114));
    assert_eq!(direct::gevonden(&g.id).unwrap().naam, "MacBook van Proef");
    assert!(o.adres().ends_with(":47114"));
}
