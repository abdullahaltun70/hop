//! Echte proeven op een Windows-runner (GitHub Actions, `windows-latest`). Staan op `#[ignore]`;
//! de workflow `s-windows.yml` draait ze met `--ignored`. Ze veranderen het register onder
//! `HKCU\Software\nl.aaltun.verhuis.proef` en de achtergrond van de runner, en zetten alles terug.

#![cfg(windows)]

mod s_hulp;

use s_hulp::*;
use std::fs;
use std::sync::Arc;
use verhuis_kern::herstel::{terugdraaien, Herstel};
use verhuis_kern::model::{OnderdeelInhoud, Os, Soort, Status, Tekst};
use verhuis_kern::platform::systeem::wolk::{EchteWolk, Wolk};
use verhuis_kern::platform::systeem::{dev::DevVerzamelaar, instellingen::SysteemVerzamelaar, register};
use verhuis_kern::platform::{Omgeving, Verzamelaar};
use verhuis_kern::uitvoer::{Echt, Uitvoerder};

const PROEF: &str = r"HKCU\Software\nl.aaltun.verhuis.proef";

fn echt_herstel(t: &std::path::Path, bron: Os) -> Herstel {
    let thuis = t.join("doel");
    fs::create_dir_all(&thuis).unwrap();
    let echt: Arc<dyn Uitvoerder> = Arc::new(Echt);
    Herstel::new(apparaat(Os::Windows, thuis.clone()), apparaat(bron, eigen_thuis(bron)), thuis, t.join("apps"), t.join("terug"), echt)
}

#[test]
#[ignore]
fn register_echt_schrijven_lezen_terugdraaien() {
    let _ = Echt.draai("reg", &["delete", PROEF, "/f"], None);
    assert!(Echt.draai("reg", &["add", PROEF, "/v", "bestaand", "/t", "REG_SZ", "/d", "oud", "/f"], None).unwrap().ok());
    let t = tempfile::tempdir().unwrap();
    let mut h = echt_herstel(t.path(), Os::Windows);
    let waarden = vec![
        register::Waarde::tekst("bestaand", "nieuw € é"),
        register::Waarde::dword("getal", u32::MAX),
        register::Waarde { n: "groot".into(), t: "QWord".into(), v: u64::MAX.to_string() },
        register::Waarde { n: "lijst".into(), t: "MultiString".into(), v: "a\0b c".into() },
        register::Waarde { n: "bytes".into(), t: "Binary".into(), v: "00ff10".into() },
        register::Waarde { n: "pad".into(), t: "ExpandString".into(), v: "%USERPROFILE%\\x".into() },
    ];
    let (gelukt, mis) = register::schrijf(&mut h, PROEF, &waarden, &[]).unwrap();
    assert!(mis.is_empty(), "{mis:?}");
    assert_eq!(gelukt, waarden.len());
    let gelezen = register::lees(&Echt, &[PROEF]).unwrap().remove(PROEF).unwrap();
    for w in &waarden {
        assert!(gelezen.contains(w), "{w:?} niet terug in {gelezen:?}");
    }
    let fouten = terugdraaien(&t.path().join("terug"), &Echt).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    let na = register::lees(&Echt, &[PROEF]).unwrap().remove(PROEF).unwrap();
    assert_eq!(na, vec![register::Waarde::tekst("bestaand", "oud")]);
    let _ = Echt.draai("reg", &["delete", PROEF, "/f"], None);
}

#[test]
#[ignore]
fn echte_scan_van_de_runner() {
    let thuis = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap());
    let omg = Omgeving {
        apparaat: apparaat(Os::Windows, thuis.clone()),
        thuis,
        programmas: "C:\\Program Files".into(),
        volledige_schijftoegang: true,
        uitvoerder: Arc::new(Echt),
        proef: true,
    };
    let lijst = SysteemVerzamelaar.scan(&omg).unwrap();
    for o in &lijst {
        println!("{:<28} {}", o.id, o.uitleg.as_ref().map(|u| u.nl.clone()).unwrap_or_default());
    }
    assert!(lijst.iter().any(|o| o.id == "systeem:uiterlijk" || o.id == "systeem:regio"), "register niet gelezen");
    for o in DevVerzamelaar.scan(&omg).unwrap() {
        println!("{:<28} {}", o.id, o.uitleg.map(|u| u.nl).unwrap_or_default());
    }
}

/// Een heel klein bmp-bestand (2 bij 2 pixels, blauw).
fn bmp() -> Vec<u8> {
    let mut b = vec![];
    let pixels: Vec<u8> = [0xffu8, 0, 0, 0xff, 0, 0, 0, 0].repeat(2);
    let grootte = 54 + pixels.len() as u32;
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&grootte.to_le_bytes());
    b.extend_from_slice(&[0, 0, 0, 0, 54, 0, 0, 0, 40, 0, 0, 0]);
    b.extend_from_slice(&2i32.to_le_bytes());
    b.extend_from_slice(&2i32.to_le_bytes());
    b.extend_from_slice(&[1, 0, 24, 0, 0, 0, 0, 0]);
    b.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
    b.extend_from_slice(&[0; 16]);
    b.extend_from_slice(&pixels);
    b
}

fn huidige_achtergrond() -> String {
    register::lees(&Echt, &[r"HKCU\Control Panel\Desktop"])
        .unwrap()
        .remove(r"HKCU\Control Panel\Desktop")
        .unwrap_or_default()
        .into_iter()
        .find(|w| w.n.eq_ignore_ascii_case("WallPaper"))
        .map(|w| w.v)
        .unwrap_or_default()
}

#[test]
#[ignore]
fn achtergrond_echt_zetten_en_terug() {
    let voor = huidige_achtergrond();
    let t = tempfile::tempdir().unwrap();
    let map = t.path().join("bundel");
    fs::create_dir_all(map.join("afbeelding")).unwrap();
    fs::write(map.join("afbeelding/proef.bmp"), bmp()).unwrap();
    let inh = OnderdeelInhoud {
        id: "systeem:achtergrond".into(),
        soort: Soort::Systeem,
        naam: Tekst::new("Achtergrond", "Wallpaper"),
        code: "systeem.achtergrond".into(),
        map: "onderdelen/systeem_achtergrond".into(),
        hoort_bij: None,
        grootte: 0,
        meta: serde_json::json!({ "afbeelding": "proef.bmp", "systeem": false }),
    };
    let mut h = echt_herstel(t.path(), Os::Mac);
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(huidige_achtergrond().ends_with("proef.bmp"), "{}", huidige_achtergrond());
    let fouten = terugdraaien(&t.path().join("terug"), &Echt).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert_eq!(huidige_achtergrond(), voor);
}

#[test]
#[ignore]
fn offline_bestand_wordt_herkend_zonder_lezen() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("wolk.txt");
    fs::write(&p, "x").unwrap();
    let ps = format!("$f=Get-Item -LiteralPath '{}'; $f.Attributes = $f.Attributes -bor [IO.FileAttributes]::Offline", p.display());
    assert!(Echt.draai("powershell", &["-NoProfile", "-Command", &ps], None).unwrap().ok());
    assert!(EchteWolk.alleen_in_wolk(&p, &p.symlink_metadata().unwrap()));
    let gewoon = t.path().join("gewoon.txt");
    fs::write(&gewoon, "x").unwrap();
    assert!(!EchteWolk.alleen_in_wolk(&gewoon, &gewoon.symlink_metadata().unwrap()));
}

#[test]
#[ignore]
fn ssh_sleutel_krijgt_eigen_rechten() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join(".ssh/id_ed25519"), "NEP");
    schrijf(&bron.join(".ssh/id_ed25519.pub"), "ssh-ed25519 nep");
    let omg = omgeving(Os::Mac, &bron, Arc::new(verhuis_kern::uitvoer::Opname::default()));
    let o = zoek(&DevVerzamelaar, &omg, "dev:ssh");
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));
    let mut h = echt_herstel(t.path(), Os::Mac);
    h.doel.gebruiker = std::env::var("USERNAME").unwrap();
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    let sleutel = h.thuis.join(".ssh/id_ed25519");
    let uit = Echt.draai("icacls", &[&sleutel.to_string_lossy()], None).unwrap();
    let tekst = uit.tekst();
    println!("{tekst}");
    assert!(!tekst.contains("(I)"), "geen overgeërfde rechten meer: {tekst}");
}
