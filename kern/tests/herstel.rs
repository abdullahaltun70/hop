use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use verhuis_kern::herstel::{terugdraaien, Herstel};
use verhuis_kern::model::{Apparaat, Os};
use verhuis_kern::uitvoer::Opname;

fn app(thuis: PathBuf) -> Apparaat {
    Apparaat { os: Os::Mac, os_versie: "27.2".into(), arch: "aarch64".into(), naam: "proef".into(), gebruiker: "proef".into(), thuis, verhuis_versie: "1.0.0".into() }
}

#[test]
fn plaatsen_en_terugdraaien() {
    let t = tempfile::tempdir().unwrap();
    let thuis = t.path().join("thuis");
    let ontvangen = t.path().join("ontvangen");
    fs::create_dir_all(thuis.join("Documents")).unwrap();
    fs::write(thuis.join("Documents/a.txt"), "nieuw apparaat").unwrap();
    fs::create_dir_all(ontvangen.join("Documents/sub")).unwrap();
    fs::write(ontvangen.join("Documents/a.txt"), "oud apparaat").unwrap();
    fs::write(ontvangen.join("Documents/sub/b.txt"), "b").unwrap();
    fs::write(ontvangen.join(".zshrc"), "export X=1").unwrap();

    let uit = Arc::new(Opname::default());
    let mut h = Herstel::new(app(thuis.clone()), app(thuis.clone()), thuis.clone(), t.path().join("apps"), t.path().join("terug"), uit.clone());
    let (gezet, zelfde) = h.voeg_samen(&ontvangen.join("Documents"), &thuis.join("Documents")).unwrap();
    assert_eq!((gezet, zelfde), (2, 0));
    h.plaats(&ontvangen.join(".zshrc"), &thuis.join(".zshrc")).unwrap();
    h.bij_terugdraaien("defaults", &["delete", "com.voorbeeld"]);
    assert_eq!(fs::read_to_string(thuis.join("Documents/a.txt")).unwrap(), "oud apparaat");

    let fouten = terugdraaien(&t.path().join("terug"), uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert_eq!(fs::read_to_string(thuis.join("Documents/a.txt")).unwrap(), "nieuw apparaat");
    assert!(!thuis.join("Documents/sub").exists());
    assert!(!thuis.join(".zshrc").exists());
    assert_eq!(uit.regels(), vec!["defaults delete com.voorbeeld"]);
}

#[test]
fn nieuwe_mappen_verdwijnen_bij_terugdraaien() {
    let t = tempfile::tempdir().unwrap();
    let thuis = t.path().join("thuis");
    fs::create_dir_all(&thuis).unwrap();
    let bron = t.path().join("bron.txt");
    fs::write(&bron, "x").unwrap();
    let uit = Arc::new(Opname::default());
    let mut h = Herstel::new(app(thuis.clone()), app(thuis.clone()), thuis.clone(), t.path().join("apps"), t.path().join("terug"), uit.clone());
    h.plaats(&bron, &thuis.join("a/b/c/d.txt")).unwrap();
    h.schrijf(&thuis.join("e/f.txt"), b"y").unwrap();
    let ontvangen = t.path().join("ontv");
    fs::create_dir_all(ontvangen.join("x/y")).unwrap();
    fs::write(ontvangen.join("x/y/z.txt"), "z").unwrap();
    h.voeg_samen(&ontvangen, &thuis.join("g/h")).unwrap();
    terugdraaien(&t.path().join("terug"), uit.as_ref()).unwrap();
    let over: Vec<_> = fs::read_dir(&thuis).unwrap().collect();
    assert!(over.is_empty(), "achtergebleven: {over:?}");
}
