mod k_gemeen;

use k_gemeen::*;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use verhuis_kern::bundel::{self, UitpakOpties};
use verhuis_kern::model::*;
use verhuis_kern::platform::{Hersteller, Verzamelaar};
use verhuis_kern::werk::{self, Doel, Klus};

fn verzamelaars() -> Vec<Box<dyn Verzamelaar>> {
    vec![Box::new(KapotteVerzamelaar), Box::new(NepVerzamelaar)]
}

fn herstellers() -> Vec<Box<dyn Hersteller>> {
    vec![Box::new(NepHersteller), Box::new(SlechteHersteller)]
}

/// Scan en pak in naar een map zoals de ontvanger hem ziet. Geeft de sessiemap.
fn ontvangen(t: &Path, keuze: &[&str]) -> std::path::PathBuf {
    let oud = t.join("oud");
    maak_bestanden(&oud.join("Proef"), 6, 1000);
    let omg = omgeving(&oud);
    let v = verzamelaars();
    let scan = werk::scan(&v, &omg, &Klus::stil());
    assert_eq!(scan.onderdelen.len(), 5, "kapotte verzamelaar mag de rest niet stoppen");
    assert_eq!(scan.mislukt.len(), 1);
    assert!(scan.voor_scherm()["onderdelen"][0].get("meta").is_none());
    let keuze: Vec<String> = keuze.iter().map(|s| s.to_string()).collect();
    let (data, manifest) = werk::inpakken(Vec::new(), &scan, &keuze, &v, &omg, &Klus::stil(), &[], "inpakken").unwrap();
    assert_eq!(manifest.mislukt.len(), keuze.iter().filter(|k| k.starts_with("dev:")).count());
    let sessie = t.join("ontvangen/proef-sessie");
    bundel::pak_uit(&data[..], &sessie, &UitpakOpties::default()).unwrap();
    sessie
}

fn doel(t: &Path, uit: Arc<Proef>) -> Doel {
    let thuis = t.join("nieuw");
    fs::create_dir_all(thuis.join("Documenten")).unwrap();
    Doel {
        apparaat: apparaat("Nieuwe Mac", &thuis),
        thuis: thuis.clone(),
        programmas: t.join("Programmas"),
        terugmap: t.join("terug/proef-sessie"),
        uitvoerder: uit,
        proef: true,
        nl: true,
    }
}

#[test]
fn neerzetten_en_terugdraaien_van_begin_tot_eind() {
    let t = tempfile::tempdir().unwrap();
    let alles = ["bestanden:proef", "systeem:proef", "app:proef", "dev:kapot", "dev:paniek"];
    let sessie = ontvangen(t.path(), &alles);

    // Wat er komt.
    let o = werk::ontvangst(&sessie, &herstellers()).unwrap();
    assert_eq!(o.onderdelen.len(), 5);
    assert_eq!(o.sluit_eerst, vec!["Systeeminstellingen".to_string()]);
    assert_eq!(o.mislukt.len(), 2);
    assert_eq!(o.bron.naam, "Oude Mac");

    // Er staat al een eigen bestand op het nieuwe apparaat met dezelfde naam.
    let uit = Arc::new(Proef::default());
    let d = doel(t.path(), uit.clone());
    fs::write(d.thuis.join("Documenten/notitie.txt"), "van het nieuwe apparaat").unwrap();
    let seintjes = Arc::new(Mutex::new(vec![]));
    let s2 = seintjes.clone();
    let klus = Klus::new(Arc::new(move |v: Voortgang| s2.lock().unwrap().push(v)));
    let keuze: Vec<String> = alles.iter().map(|s| s.to_string()).collect();
    let v = werk::neerzetten_in(&sessie, "proef-sessie", &keuze, &herstellers(), &d, &klus).unwrap();

    // Volgorde van SPEC 3.4: Apps voor Systeem voor Bestanden.
    let volgorde = fs::read_to_string(d.thuis.join("volgorde.txt")).unwrap();
    assert_eq!(volgorde, "app:proef\nsysteem:proef\nbestanden:proef\n");
    let status = |id: &str| v.uitkomsten.iter().find(|u| u.id == id).map(|u| u.status);
    assert_eq!(status("app:proef"), Some(Status::Gelukt));
    assert_eq!(status("bestanden:proef"), Some(Status::Gelukt));
    // Eén van de twee beheerdersstappen faalt: deels.
    assert_eq!(status("systeem:proef"), Some(Status::Deels));
    assert_eq!(status("dev:kapot"), Some(Status::Mislukt));
    assert_eq!(status("dev:paniek"), Some(Status::Mislukt));
    if cfg!(unix) {
        assert!(d.thuis.join("beheer-gedaan").exists(), "beheerdersstap is uitgevoerd");
    }
    assert_eq!(v.handmatig.len(), 1);
    assert_eq!(fs::read_to_string(d.thuis.join("Documenten/notitie.txt")).unwrap(), "hallo van het oude apparaat");
    assert!(d.thuis.join("Documenten/sub/bestand-1.bin").exists());
    assert!(seintjes.lock().unwrap().iter().any(|s| s.fase == "neerzetten"));

    // Eén wachtwoordvraag voor alle stappen, `na` één keer.
    let regels = uit.opname.regels();
    assert_eq!(regels.iter().filter(|r| r.starts_with("osascript")).count(), 1, "{regels:?}");
    let vraag = regels.iter().find(|r| r.starts_with("osascript")).unwrap();
    assert!(vraag.contains("with administrator privileges with prompt \"Hop zet"), "{vraag}");
    assert_eq!(regels.iter().filter(|r| *r == "echo na").count(), 1);

    // Verslag als html.
    let pad = werk::bewaar_verslag_in(&sessie, t.path(), true).unwrap();
    let html = fs::read_to_string(pad).unwrap();
    assert!(html.contains("Proef bestanden:proef") && html.contains("Niet gelukt") && html.contains("Kies een achtergrond"));
    assert!(!html.contains('\u{2014}') && !html.contains('\u{2013}'));

    // Ongedaan maken: alles terug zoals het was.
    let fouten = werk::terugdraaien_in(&d.terugmap, uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert_eq!(fs::read_to_string(d.thuis.join("Documenten/notitie.txt")).unwrap(), "van het nieuwe apparaat");
    assert!(!d.thuis.join("Documenten/sub").exists());
    assert!(uit.opname.regels().contains(&"echo terug".to_string()));
    // Twee keer terugdraaien kan niet.
    assert!(werk::terugdraaien_in(&d.terugmap, uit.as_ref()).is_err());
}

#[test]
fn beheerdersvraag_geweigerd() {
    let t = tempfile::tempdir().unwrap();
    let sessie = ontvangen(t.path(), &["systeem:proef"]);
    let uit = Arc::new(Proef { weiger: true, ..Default::default() });
    let d = doel(t.path(), uit.clone());
    let v = werk::neerzetten_in(&sessie, "proef-sessie", &["systeem:proef".into()], &herstellers(), &d, &Klus::stil()).unwrap();
    let u = &v.uitkomsten[0];
    assert_eq!(u.status, Status::Deels);
    assert!(u.regels.iter().any(|r| r.nl.contains("je gaf geen toestemming")), "{:?}", u.regels);
    assert!(!d.thuis.join("beheer-gedaan").exists());
}

#[test]
fn onbekende_code_en_keuze() {
    let t = tempfile::tempdir().unwrap();
    let sessie = ontvangen(t.path(), &["bestanden:proef", "app:proef"]);
    let uit = Arc::new(Proef::default());
    let d = doel(t.path(), uit);
    // Alleen app:proef gekozen; zonder herstellers wordt het eerlijk "kan nog niet".
    let v = werk::neerzetten_in(&sessie, "proef-sessie", &["app:proef".into()], &[], &d, &Klus::stil()).unwrap();
    assert_eq!(v.uitkomsten.len(), 1);
    assert_eq!(v.uitkomsten[0].status, Status::Mislukt);
    assert!(v.uitkomsten[0].regels[0].nl.contains("kan dit nog niet"));
}

#[test]
fn stoppen_slaat_de_rest_over() {
    let t = tempfile::tempdir().unwrap();
    let sessie = ontvangen(t.path(), &["bestanden:proef", "app:proef"]);
    let d = doel(t.path(), Arc::new(Proef::default()));
    let klus = Klus::stil();
    klus.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let v = werk::neerzetten_in(&sessie, "proef-sessie", &[], &herstellers(), &d, &klus).unwrap();
    assert!(v.uitkomsten.iter().all(|u| u.status == Status::Overgeslagen));
}

#[test]
fn windows_beheer_script() {
    // De Windows-variant wordt alleen opgebouwd en via de opname gecontroleerd.
    let t = tempfile::tempdir().unwrap();
    let uit = Arc::new(Proef::default());
    let mut d = doel(t.path(), uit.clone());
    d.apparaat.os = Os::Windows;
    let stappen = vec![verhuis_kern::herstel::BeheerderStap {
        wat: Tekst::new("Wifi", "Wifi"),
        opdracht: vec!["netsh".into(), "wlan".into(), "add".into(), "profile".into(), "filename=C:\\a b\\it's.xml".into()],
        onderdeel: "wifi".into(),
    }];
    let r = werk::voer_beheer_uit(&stappen, &d);
    assert!(r[0].is_err(), "zonder echte Windows komt er geen uitkomst");
    let ruw = fs::read(d.terugmap.join("beheer/beheer.ps1")).unwrap();
    assert_eq!(&ruw[..3], &[0xEF, 0xBB, 0xBF], "script met BOM voor PowerShell 5.1");
    let script = String::from_utf8(ruw[3..].to_vec()).unwrap();
    assert!(script.contains("$si.FileName = 'netsh'"), "{script}");
    assert!(script.contains(r#"$si.Arguments = 'wlan add profile "filename=C:\a b\it''s.xml"'"#), "{script}");
    assert!(script.contains("Set-Content -LiteralPath"));
    let regel = &uit.opname.regels()[0];
    assert!(regel.starts_with("powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -EncodedCommand "), "{regel}");
}

#[test]
fn windows_opdrachtregel_en_codering() {
    let a: Vec<String> = ["a b", "x\"y", "c:\\d\\", "", "c:\\e f\\", "gewoon"].iter().map(|s| s.to_string()).collect();
    assert_eq!(werk::windows_opdrachtregel(&a), r#""a b" "x\"y" c:\d\ "" "c:\e f\\" gewoon"#);
    assert_eq!(werk::ps_gecodeerd("a"), "YQA=");
    assert_eq!(werk::ps_gecodeerd("ab"), "YQBiAA==");
    assert_eq!(werk::ps_gecodeerd("abc"), "YQBiAGMA");
}

#[test]
#[cfg(target_os = "macos")]
fn apps_sluiten_netjes() {
    let uit = verhuis_kern::uitvoer::Opname::default();
    uit.antwoord("ps -axo comm=", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome\n/usr/sbin/cfprefsd\n");
    let open = werk::draaiende_apps(&["Google Chrome".into(), "Slack".into()], &uit);
    assert_eq!(open, vec!["Google Chrome".to_string()]);
    let nog = werk::sluit_apps(&["Google Chrome".into()], &uit, std::time::Duration::from_millis(10));
    assert_eq!(nog, vec!["Google Chrome".to_string()], "de opname blijft Chrome tonen");
    assert!(uit.regels().contains(&"osascript -e tell application \"Google Chrome\" to quit".to_string()));
    assert!(!uit.regels().iter().any(|r| r.contains("kill")), "nooit hard doden");
}

#[test]
fn fouttekst_uit_de_keten() {
    let e = verhuis_kern::route::melding("Die code klopt niet.", "Wrong code.");
    assert_eq!(werk::als_tekst(&e).nl, "Die code klopt niet.");
    let io = std::io::Error::other(verhuis_kern::route::Melding(Tekst::new("binnen", "inside")));
    let e = anyhow::Error::new(io).context("buiten");
    assert_eq!(werk::als_tekst(&e).nl, "binnen");
}
