//! Rondgangstests Firefox-familie en Safari.

mod b_gemeen;

use b_gemeen::*;
use plist::{Dictionary, Value};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status};
use verhuis_kern::platform::browsers::firefox::{profielen, FirefoxHersteller, FirefoxVerzamelaar, Ini};
use verhuis_kern::platform::browsers::safari::{SafariHersteller, SafariVerzamelaar};
use verhuis_kern::uitvoer::Opname;

fn maak_firefox(basis: &Path) {
    let p = basis.join("Profiles/abc.default-release");
    fs::create_dir_all(p.join("cache2/entries")).unwrap();
    fs::create_dir_all(p.join("storage/default")).unwrap();
    fs::write(p.join("cache2/entries/x"), "cache").unwrap();
    fs::write(p.join("logins.json"), r#"{"logins":[]}"#).unwrap();
    fs::write(p.join("key4.db"), "sleutel").unwrap();
    fs::write(p.join("prefs.js"), "user_pref(\"a\", 1);").unwrap();
    fs::write(p.join("compatibility.ini"), "[Compatibility]\nLastPlatformDir=/Applications/Firefox.app\n").unwrap();
    fs::write(p.join("parent.lock"), "").unwrap();
    let c = rusqlite::Connection::open(p.join("cookies.sqlite")).unwrap();
    c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE moz_cookies(name TEXT, value TEXT, host TEXT); INSERT INTO moz_cookies VALUES('sessie','ingelogd','.voorbeeld.nl');").unwrap();
    // Verbinding blijft open: zoals een draaiende browser met WAL. Op Windows niet:
    // daar houdt een open verbinding het bestand vast (en vraagt Hop eerst om sluiten).
    #[cfg(not(windows))]
    std::mem::forget(c);
    #[cfg(windows)]
    drop(c);
    fs::create_dir_all(basis.join("Profiles/werk")).unwrap();
    fs::write(basis.join("Profiles/werk/prefs.js"), "").unwrap();
    fs::write(
        basis.join("profiles.ini"),
        "[General]\nStartWithLastProfile=1\nVersion=2\n\n[Profile1]\nName=werk\nIsRelative=1\nPath=Profiles/werk\n\n[Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/abc.default-release\n\n[Install308046B0AF4A39CB]\nDefault=Profiles/abc.default-release\nLocked=1\n",
    )
    .unwrap();
}

#[test]
fn firefox_mac_naar_mac_met_bestaand_profiel() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    let basis = bron.join("Library/Application Support/Firefox");
    maak_firefox(&basis);
    let profs = profielen(&basis);
    assert_eq!(profs.len(), 2);
    assert!(profs.iter().find(|p| p.map == "abc.default-release").unwrap().standaard, "standaard uit [Install]");

    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let (o, inhoud, map) = pak_in(&FirefoxVerzamelaar, &omg, "browser:firefox", t.path());
    assert_eq!(o.naar_windows, Dekking::Volledig);
    assert_eq!(o.sluit_eerst, vec!["firefox"]);
    let p = map.join("profielen/abc.default-release");
    assert!(p.join("logins.json").is_file() && p.join("key4.db").is_file());
    assert!(!p.join("cache2").exists() && !p.join("parent.lock").exists());
    assert!(!p.join("cookies.sqlite-wal").exists());
    // De kopie bevat wat nog in de WAL stond.
    {
        // Eigen blok: op Windows houdt een open verbinding de map vast.
        let c = rusqlite::Connection::open(p.join("cookies.sqlite")).unwrap();
        let v: String = c.query_row("SELECT value FROM moz_cookies", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "ingelogd");
    }

    // Doel: Firefox draaide al met een eigen profiel.
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Opname::default()));
    let doel = h.thuis.join("Library/Application Support/Firefox");
    fs::create_dir_all(doel.join("Profiles/nieuw.default-release")).unwrap();
    let oud_ini = "[General]\nStartWithLastProfile=1\nVersion=2\n\n[Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/nieuw.default-release\nDefault=1\n\n[InstallAAAA]\nDefault=Profiles/nieuw.default-release\nLocked=1\n";
    fs::write(doel.join("profiles.ini"), oud_ini).unwrap();
    fs::write(doel.join("installs.ini"), "[AAAA]\nDefault=Profiles/nieuw.default-release\nLocked=1\n").unwrap();
    let u = zet_neer(&FirefoxHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt);
    let ini = Ini::lees(&fs::read_to_string(doel.join("profiles.ini")).unwrap());
    assert_eq!(ini.waarde("InstallAAAA", "Default"), Some("Profiles/abc.default-release"));
    assert_eq!(ini.secties.iter().filter(|(n, _)| n.starts_with("Profile")).count(), 3, "eigen profiel blijft staan");
    assert!(fs::read_to_string(doel.join("installs.ini")).unwrap().contains("Default=Profiles/abc.default-release"));
    assert!(doel.join("Profiles/abc.default-release/compatibility.ini").is_file(), "zelfde OS: blijft");
    assert!(doel.join("Profiles/nieuw.default-release").is_dir());

    assert!(terugdraaien(&h.terugmap, &Opname::default()).unwrap().is_empty());
    assert_eq!(fs::read_to_string(doel.join("profiles.ini")).unwrap(), oud_ini);
    assert!(!doel.join("Profiles/abc.default-release").exists());
}

#[test]
fn firefox_windows_naar_mac_en_terug() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    maak_firefox(&bron.join("AppData/Roaming/zen"));
    let omg = omgeving(Os::Windows, &bron, Arc::new(Opname::default()));
    let (o, inhoud, map) = pak_in(&FirefoxVerzamelaar, &omg, "browser:zen", t.path());
    assert_eq!(o.sluit_eerst, vec!["zen"]);
    let mut h = herstel(Os::Windows, Os::Mac, t.path(), Arc::new(Opname::default()));
    let u = zet_neer(&FirefoxHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt);
    let doel = h.thuis.join("Library/Application Support/zen");
    let ini = Ini::lees(&fs::read_to_string(doel.join("profiles.ini")).unwrap());
    // Nieuw bestand: General plus onze twee profielen, de standaard met Default=1.
    assert_eq!(ini.waarde("General", "StartWithLastProfile"), Some("1"));
    let std = ini.secties.iter().find(|(_, kv)| kv.iter().any(|(k, v)| k == "Path" && v == "Profiles/abc.default-release")).unwrap();
    assert!(std.1.iter().any(|(k, v)| k == "Default" && v == "1"));
    assert!(!doel.join("Profiles/abc.default-release/compatibility.ini").exists(), "ander OS: caches opnieuw");
    assert!(doel.join("Profiles/abc.default-release/key4.db").is_file());

    // Mac-bron naar Windows: paden onder AppData/Roaming.
    let t2 = tempfile::tempdir().unwrap();
    let bron2 = t2.path().join("bron");
    maak_firefox(&bron2.join("Library/Application Support/Firefox"));
    let omg2 = omgeving(Os::Mac, &bron2, Arc::new(Opname::default()));
    let (_, inhoud2, map2) = pak_in(&FirefoxVerzamelaar, &omg2, "browser:firefox", t2.path());
    let mut h2 = herstel(Os::Mac, Os::Windows, t2.path(), Arc::new(Opname::default()));
    zet_neer(&FirefoxHersteller, &inhoud2, &map2, &mut h2);
    assert!(h2.thuis.join("AppData/Roaming/Mozilla/Firefox/Profiles/abc.default-release/logins.json").is_file());
    assert!(h2.thuis.join("AppData/Roaming/Mozilla/Firefox/profiles.ini").is_file());
}

fn blad(titel: &str, url: &str) -> Value {
    let mut uri = Dictionary::new();
    uri.insert("title".into(), Value::String(titel.into()));
    let mut d = Dictionary::new();
    d.insert("WebBookmarkType".into(), Value::String("WebBookmarkTypeLeaf".into()));
    d.insert("URLString".into(), Value::String(url.into()));
    d.insert("URIDictionary".into(), Value::Dictionary(uri));
    Value::Dictionary(d)
}

fn lijst(titel: &str, kinderen: Vec<Value>) -> Value {
    let mut d = Dictionary::new();
    d.insert("WebBookmarkType".into(), Value::String("WebBookmarkTypeList".into()));
    d.insert("Title".into(), Value::String(titel.into()));
    d.insert("Children".into(), Value::Array(kinderen));
    Value::Dictionary(d)
}

fn maak_safari(thuis: &Path) {
    let s = thuis.join("Library/Safari");
    fs::create_dir_all(&s).unwrap();
    let root = lijst("", vec![
        lijst("History", vec![]),
        lijst("BookmarksBar", vec![blad("Voorbeeld", "https://voorbeeld.nl/"), lijst("Werk", vec![blad("Werk & co", "https://werk.nl/?a=1&b=2")])]),
        lijst("BookmarksMenu", vec![]),
        lijst("com.apple.ReadingList", vec![blad("Later lezen", "https://later.nl/")]),
    ]);
    root.to_file_binary(s.join("Bookmarks.plist")).unwrap();
    let c = rusqlite::Connection::open(s.join("History.db")).unwrap();
    c.execute_batch("CREATE TABLE history_items(url TEXT); INSERT INTO history_items VALUES('https://voorbeeld.nl/');").unwrap();
    let cookies = thuis.join("Library/Containers/com.apple.Safari/Data/Library/Cookies");
    fs::create_dir_all(&cookies).unwrap();
    fs::write(cookies.join("Cookies.binarycookies"), b"cook").unwrap();
}

#[test]
fn safari_mac_naar_mac() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    maak_safari(&bron);
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let (o, inhoud, map) = pak_in(&SafariVerzamelaar, &omg, "browser:safari", t.path());
    assert!(o.uitleg.unwrap().nl.starts_with("3 bladwijzers"));
    assert!(o.vraagt.is_empty(), "heeft al volledige schijftoegang");
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Opname::default()));
    let u = zet_neer(&SafariHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt);
    assert!(h.thuis.join("Library/Safari/Bookmarks.plist").is_file());
    assert!(h.thuis.join("Library/Safari/History.db").is_file());
    assert!(h.thuis.join("Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies").is_file());
    assert!(u.handmatig[0].tekst.nl.contains("iCloud"));
}

#[test]
fn safari_naar_windows_in_edge_of_als_bestand() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    maak_safari(&bron);
    let mut omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    omg.volledige_schijftoegang = false;
    let (o, inhoud, map) = pak_in(&SafariVerzamelaar, &omg, "browser:safari", t.path());
    assert!(matches!(o.naar_windows, Dekking::Deels(_)));
    assert_eq!(o.vraagt, vec![verhuis_kern::model::Toestemming::VolledigeSchijftoegang]);

    // Standaardbrowser onbekend: Edge (staat altijd op Windows).
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Nep::default()));
    let u = zet_neer(&SafariHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels, "{u:?}");
    let bm: serde_json::Value = serde_json::from_slice(&fs::read(h.thuis.join("AppData/Local/Microsoft/Edge/User Data/Default/Bookmarks")).unwrap()).unwrap();
    let map0 = &bm["roots"]["bookmark_bar"]["children"][0];
    assert_eq!(map0["name"], "Uit Safari");
    let namen: Vec<&str> = map0["children"].as_array().unwrap().iter().map(|k| k["name"].as_str().unwrap()).collect();
    assert_eq!(namen, vec!["Favorieten", "Leeslijst"]);
    assert!(bm.get("checksum").is_none());

    // Firefox als standaard: HTML-bestand in Documenten met een stap.
    let t2 = tempfile::tempdir().unwrap();
    let nep = Nep::default();
    nep.antwoord("reg query", "    ProgId    REG_SZ    FirefoxURL-308046B0AF4A39CB\r\n");
    let mut h2 = herstel(Os::Mac, Os::Windows, t2.path(), Arc::new(nep));
    let map2 = t2.path().join("kopie");
    verhuis_kern::herstel::kopieer_recursief(&map, &map2).unwrap();
    let u2 = zet_neer(&SafariHersteller, &inhoud, &map2, &mut h2);
    let html = fs::read_to_string(h2.thuis.join("Documents/Bladwijzers uit Safari.html")).unwrap();
    assert!(html.contains("<A HREF=\"https://werk.nl/?a=1&amp;b=2\">Werk &amp; co</A>"));
    assert!(u2.handmatig.iter().any(|s| s.open.as_deref().unwrap_or("").starts_with("file://")));
}
