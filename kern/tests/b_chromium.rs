//! Rondgangstests Chromium: scan, inpakken (MapInpakker), neerzetten (Herstel op
//! een tijdelijke map), voor alle vier OS-paren.

mod b_gemeen;

use b_gemeen::*;
use rusqlite::Connection;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Os, Status};
use verhuis_kern::platform::browsers::chromium::{ChromiumHersteller, ChromiumVerzamelaar};
use verhuis_kern::platform::browsers::dpapi_win::{sleutel_in_local_state, sleutel_uit_local_state, Dpapi, NepDpapi};
use verhuis_kern::platform::browsers::sqlite::lees_cookie;
use verhuis_kern::platform::browsers::versleuteling::{host_hash, BrowserSleutel, Ontsleuteld};
use verhuis_kern::platform::browsers::Diensten;

const MAC: &str = "Library/Application Support/Google/Chrome";
const WIN: &str = "AppData/Local/Google/Chrome/User Data";

fn diensten(machine: &[u8]) -> Diensten {
    Diensten { dpapi: Arc::new(NepDpapi { machine: machine.to_vec() }), ..Diensten::default() }
}

/// Maak een Cookies-database zoals Chrome (versie 24: SHA-256 van de host ervoor).
fn maak_cookies(pad: &Path, sleutel: &BrowserSleutel, kop: &[u8; 3], cookies: &[(&str, &str, &str)], extra: &[(&str, &str, Vec<u8>)]) {
    let c = Connection::open(pad).unwrap();
    c.execute_batch(
        "CREATE TABLE meta(key LONGVARCHAR NOT NULL UNIQUE PRIMARY KEY, value LONGVARCHAR);
         INSERT INTO meta VALUES('version','24'),('last_compatible_version','24');
         CREATE TABLE cookies(creation_utc INTEGER NOT NULL, host_key TEXT NOT NULL, name TEXT NOT NULL, value TEXT NOT NULL, encrypted_value BLOB NOT NULL, path TEXT NOT NULL);",
    )
    .unwrap();
    for (host, naam, waarde) in cookies {
        let mut plat = host_hash(host).to_vec();
        plat.extend_from_slice(waarde.as_bytes());
        let enc = sleutel.versleutel(&plat, kop).unwrap();
        c.execute("INSERT INTO cookies VALUES(1, ?1, ?2, '', ?3, '/')", rusqlite::params![host, naam, enc]).unwrap();
    }
    for (host, naam, ruw) in extra {
        c.execute("INSERT INTO cookies VALUES(1, ?1, ?2, '', ?3, '/')", rusqlite::params![host, naam, ruw]).unwrap();
    }
}

fn maak_logins(pad: &Path, waarden: &[(&str, Vec<u8>)]) {
    let c = Connection::open(pad).unwrap();
    c.execute_batch("CREATE TABLE logins(origin_url VARCHAR NOT NULL, username_value VARCHAR, password_value BLOB);").unwrap();
    for (url, w) in waarden {
        c.execute("INSERT INTO logins VALUES(?1, 'ik', ?2)", rusqlite::params![url, w]).unwrap();
    }
}

fn lees_wachtwoord(pad: &Path, sleutel: &BrowserSleutel, url: &str) -> Option<String> {
    let c = Connection::open(pad).unwrap();
    let w: Vec<u8> = c.query_row("SELECT password_value FROM logins WHERE origin_url = ?1", [url], |r| r.get(0)).ok()?;
    match sleutel.ontsleutel(&w) {
        Ontsleuteld::Plat(p) => Some(String::from_utf8(p).unwrap()),
        _ => None,
    }
}

/// Een profielmap met Local State, Default (Preferences, Bookmarks, cache) en Profile 1.
fn maak_profiel(basis: &Path, local_state: serde_json::Value) {
    fs::create_dir_all(basis.join("Default/Cache/Cache_Data")).unwrap();
    fs::create_dir_all(basis.join("Default/Network")).unwrap();
    fs::create_dir_all(basis.join("Profile 1")).unwrap();
    fs::create_dir_all(basis.join("component_crx_cache")).unwrap();
    fs::write(basis.join("component_crx_cache/x.crx"), "weg").unwrap();
    fs::write(basis.join("Default/Cache/Cache_Data/data_0"), "cache").unwrap();
    fs::write(basis.join("Local State"), serde_json::to_vec(&local_state).unwrap()).unwrap();
    fs::write(basis.join("Default/Preferences"), r#"{"download":{"default_directory":"C:\\Users\\oud\\Downloads","prompt_for_download":false}}"#).unwrap();
    fs::write(basis.join("Profile 1/Preferences"), "{}").unwrap();
    fs::write(
        basis.join("Default/Bookmarks"),
        r#"{"roots":{"bookmark_bar":{"children":[{"id":"5","name":"Voorbeeld","type":"url","url":"https://voorbeeld.nl/"}],"id":"1","name":"Bookmarks bar","type":"folder"},"other":{"children":[],"id":"2","name":"Other","type":"folder"},"synced":{"children":[],"id":"3","name":"Mobile","type":"folder"}},"version":1}"#,
    )
    .unwrap();
}

fn info_cache() -> serde_json::Value {
    serde_json::json!({"profile": {"info_cache": {"Default": {"name": "Persoon 1"}, "Profile 1": {"name": "Werk"}}}})
}

#[test]
fn mac_naar_mac_zet_sleutel_terug() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    let basis = bron_thuis.join(MAC);
    maak_profiel(&basis, info_cache());
    let bron_sleutel = BrowserSleutel::mac(b"bronwachtwoord");
    maak_cookies(&basis.join("Default/Cookies"), &bron_sleutel, b"v10", &[(".voorbeeld.nl", "sessie", "ingelogd-1")], &[]);
    maak_logins(&basis.join("Default/Login Data"), &[("https://voorbeeld.nl/", bron_sleutel.versleutel(b"geheim1", b"v10").unwrap())]);

    let bron_uit = Arc::new(Nep::default().met_sleutel("Chrome Safe Storage", "Chrome", b"bronwachtwoord"));
    let v = ChromiumVerzamelaar { d: diensten(b"-") };
    let omg = omgeving(Os::Mac, &bron_thuis, bron_uit.clone());
    let (o, inhoud, map) = pak_in(&v, &omg, "browser:chrome", t.path());
    assert_eq!(o.sluit_eerst, vec!["Google Chrome"]);
    assert!(o.uitleg.unwrap().nl.contains("2 profielen, 1 bladwijzers"));
    assert!(map.join("geheim.json").is_file());
    assert!(map.join("data/Local State").is_file());
    assert!(map.join("data/Default/Cookies").is_file());
    assert!(map.join("data/Profile 1/Preferences").is_file());
    assert!(!map.join("data/Default/Cache").exists(), "cache mag niet mee");
    assert!(!map.join("data/component_crx_cache").exists());

    // Doel: Chrome net geïnstalleerd, nog nooit gestart (geen sleutel).
    let doel_uit = Arc::new(Nep::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel_uit.clone());
    fs::create_dir_all(h.programmas.join("Google Chrome.app")).unwrap();
    let hs = ChromiumHersteller { d: diensten(b"-") };
    let u = zet_neer(&hs, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");

    let item = doel_uit.sleutel("Chrome Safe Storage").expect("sleutel teruggezet");
    assert_eq!(item.geheim, b"bronwachtwoord");
    assert_eq!(item.account, "Chrome");
    assert!(item.apps[0].ends_with("Google Chrome.app"), "{:?}", item.apps);
    let doel = h.thuis.join(MAC);
    // Zelfde sleutel: niets omgezet, de cookie is gewoon leesbaar.
    assert_eq!(lees_cookie(&doel.join("Default/Cookies"), &bron_sleutel, "sessie").unwrap().as_deref(), Some("ingelogd-1"));
    assert_eq!(lees_wachtwoord(&doel.join("Default/Login Data"), &bron_sleutel, "https://voorbeeld.nl/").as_deref(), Some("geheim1"));
    // Geen geheim in een opdrachtregel.
    assert!(doel_uit.regels().iter().all(|r| !r.contains("bronwachtwoord")));

    // Ongedaan maken: profiel weg, sleutel weg.
    let fouten = terugdraaien(&h.terugmap, doel_uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert!(!doel.join("Default").exists());
    assert!(doel_uit.sleutel("Chrome Safe Storage").is_none());
}

#[test]
fn mac_naar_mac_met_bestaande_sleutel_zet_om() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    let basis = bron_thuis.join(MAC);
    maak_profiel(&basis, info_cache());
    let bron_sleutel = BrowserSleutel::mac(b"bron");
    maak_cookies(&basis.join("Default/Cookies"), &bron_sleutel, b"v10", &[(".a.nl", "c", "waarde-a")], &[]);
    let bron_uit = Arc::new(Nep::default().met_sleutel("Chrome Safe Storage", "Chrome", b"bron"));
    let omg = omgeving(Os::Mac, &bron_thuis, bron_uit);
    let (_, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"-") }, &omg, "browser:chrome", t.path());

    // Doel: Chrome draaide al en heeft een eigen sleutel en een eigen profiel.
    let doel_uit = Arc::new(Nep::default().met_sleutel("Chrome Safe Storage", "Chrome", b"doel"));
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel_uit.clone());
    let doel = h.thuis.join(MAC);
    fs::create_dir_all(doel.join("Default")).unwrap();
    fs::write(doel.join("Default/Preferences"), "{\"oud\":1}").unwrap();
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"-") }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(doel_uit.sleutel("Chrome Safe Storage").unwrap().geheim, b"doel", "bestaande sleutel blijft");
    let doel_sleutel = BrowserSleutel::mac(b"doel");
    assert_eq!(lees_cookie(&doel.join("Default/Cookies"), &doel_sleutel, "c").unwrap().as_deref(), Some("waarde-a"));
    assert!(u.regels.iter().any(|r| r.nl.contains("1 cookies")));
    // Het oude profiel van het doel staat in de terugzetmap.
    let fouten = terugdraaien(&h.terugmap, doel_uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert_eq!(fs::read_to_string(doel.join("Default/Preferences")).unwrap(), "{\"oud\":1}");
}

#[test]
fn mac_geweigerd_geeft_eerlijke_melding() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    maak_profiel(&bron_thuis.join(MAC), info_cache());
    let nep = Nep::default().met_sleutel("Chrome Safe Storage", "Chrome", b"x");
    nep.weiger.lock().unwrap().push("Chrome Safe Storage".into());
    let omg = omgeving(Os::Mac, &bron_thuis, Arc::new(nep));
    let (_, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"-") }, &omg, "browser:chrome", t.path());
    assert!(!map.join("geheim.json").exists());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Nep::default()));
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"-") }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels);
    assert!(u.regels.iter().any(|r| r.nl.contains("Zonder de sleutel")));
    assert!(!u.handmatig.is_empty());
}

#[test]
fn mac_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    let basis = bron_thuis.join(MAC);
    maak_profiel(&basis, info_cache());
    let bron_sleutel = BrowserSleutel::mac(b"bron");
    maak_cookies(&basis.join("Default/Cookies"), &bron_sleutel, b"v10", &[(".a.nl", "c", "waarde-a"), ("b.nl", "d", "waarde-b")], &[]);
    maak_logins(&basis.join("Default/Login Data"), &[("https://a.nl/", bron_sleutel.versleutel(b"pw-a", b"v10").unwrap())]);
    let omg = omgeving(Os::Mac, &bron_thuis, Arc::new(Nep::default().met_sleutel("Chrome Safe Storage", "Chrome", b"bron")));
    let (o, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"-") }, &omg, "browser:chrome", t.path());
    assert!(matches!(o.naar_windows, verhuis_kern::model::Dekking::Deels(_)));

    let dpapi = NepDpapi { machine: b"DOEL".to_vec() };
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Nep::default()));
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"DOEL") }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    let doel = h.thuis.join(WIN);
    let ls: serde_json::Value = serde_json::from_slice(&fs::read(doel.join("Local State")).unwrap()).unwrap();
    let k = sleutel_uit_local_state(&ls, &dpapi).unwrap().expect("os_crypt-sleutel in Local State");
    let ws = BrowserSleutel::Gcm(k);
    assert_eq!(lees_cookie(&doel.join("Default/Cookies"), &ws, "c").unwrap().as_deref(), Some("waarde-a"));
    assert_eq!(lees_cookie(&doel.join("Default/Cookies"), &ws, "d").unwrap().as_deref(), Some("waarde-b"));
    assert_eq!(lees_wachtwoord(&doel.join("Default/Login Data"), &ws, "https://a.nl/").as_deref(), Some("pw-a"));
    // Paden van de Mac in de voorkeuren zijn weg, de rest blijft.
    let pref: serde_json::Value = serde_json::from_slice(&fs::read(doel.join("Default/Preferences")).unwrap()).unwrap();
    assert!(pref.pointer("/download/default_directory").is_none());
    assert_eq!(pref.pointer("/download/prompt_for_download"), Some(&serde_json::json!(false)));
    assert!(u.handmatig.iter().any(|s| s.tekst.nl.contains("synchronisatie")));
}

/// Een Windows-bron: Local State met DPAPI-sleutel, v10, v20 en een oude rauwe DPAPI-waarde.
fn windows_bron(thuis: &Path, machine: &[u8]) -> BrowserSleutel {
    let basis = thuis.join(WIN);
    let k = [7u8; 32];
    let mut ls = info_cache();
    sleutel_in_local_state(&mut ls, &k, &NepDpapi { machine: machine.to_vec() }).unwrap();
    ls["os_crypt"]["app_bound_encrypted_key"] = serde_json::json!("QVBQQgAAAA==");
    maak_profiel(&basis, ls);
    let s = BrowserSleutel::Gcm(k);
    let mut v20 = b"v20".to_vec();
    v20.extend([1u8; 40]);
    maak_cookies(&basis.join("Default/Network/Cookies"), &s, b"v10", &[(".a.nl", "c", "waarde-a")], &[(".google.com", "SID", v20)]);
    let oud = NepDpapi { machine: machine.to_vec() }.beschermen(b"heel-oud").unwrap();
    maak_logins(&basis.join("Default/Login Data"), &[("https://a.nl/", s.versleutel(b"pw-a", b"v10").unwrap()), ("https://oud.nl/", oud)]);
    s
}

#[test]
fn windows_naar_mac() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    windows_bron(&bron_thuis, b"BRON");
    let omg = omgeving(Os::Windows, &bron_thuis, Arc::new(Nep::default()));
    let (o, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"BRON") }, &omg, "browser:chrome", t.path());
    assert_eq!(o.sluit_eerst, vec!["chrome"]);
    assert!(o.vraagt.is_empty());

    let doel_uit = Arc::new(Nep::default());
    let mut h = herstel(Os::Windows, Os::Mac, t.path(), doel_uit.clone());
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"-") }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels, "v20 kan niet mee: {u:?}");
    let item = doel_uit.sleutel("Chrome Safe Storage").expect("nieuwe sleutel op de Mac");
    let ms = BrowserSleutel::mac(&item.geheim);
    let doel = h.thuis.join(MAC);
    assert_eq!(lees_cookie(&doel.join("Default/Network/Cookies"), &ms, "c").unwrap().as_deref(), Some("waarde-a"));
    assert_eq!(lees_cookie(&doel.join("Default/Network/Cookies"), &ms, "SID").unwrap(), None, "app-gebonden cookie is weg");
    assert_eq!(lees_wachtwoord(&doel.join("Default/Login Data"), &ms, "https://a.nl/").as_deref(), Some("pw-a"));
    assert_eq!(lees_wachtwoord(&doel.join("Default/Login Data"), &ms, "https://oud.nl/").as_deref(), Some("heel-oud"), "oude DPAPI-waarde op de bron omgezet");
    let ls: serde_json::Value = serde_json::from_slice(&fs::read(doel.join("Local State")).unwrap()).unwrap();
    assert!(ls.get("os_crypt").is_none());
    assert!(u.regels.iter().any(|r| r.nl.contains("1 inloggegevens waren aan het oude apparaat gebonden")), "{:?}", u.regels);
}

#[test]
fn windows_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    let s = windows_bron(&bron_thuis, b"BRON");
    let omg = omgeving(Os::Windows, &bron_thuis, Arc::new(Nep::default()));
    let (_, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"BRON") }, &omg, "browser:chrome", t.path());
    let mut h = herstel(Os::Windows, Os::Windows, t.path(), Arc::new(Nep::default()));
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"DOEL") }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels);
    let doel = h.thuis.join(WIN);
    let ls: serde_json::Value = serde_json::from_slice(&fs::read(doel.join("Local State")).unwrap()).unwrap();
    // Opnieuw beschermd voor het nieuwe apparaat, zelfde sleutel; app-gebonden sleutel weg.
    let k = sleutel_uit_local_state(&ls, &NepDpapi { machine: b"DOEL".to_vec() }).unwrap().unwrap();
    assert_eq!(BrowserSleutel::Gcm(k), s);
    assert!(sleutel_uit_local_state(&ls, &NepDpapi { machine: b"BRON".to_vec() }).is_err());
    assert!(ls.pointer("/os_crypt/app_bound_encrypted_key").is_none());
    assert_eq!(lees_cookie(&doel.join("Default/Network/Cookies"), &s, "c").unwrap().as_deref(), Some("waarde-a"));
    assert_eq!(lees_cookie(&doel.join("Default/Network/Cookies"), &s, "SID").unwrap(), None);
}

#[test]
fn arc_naar_windows_alleen_bladwijzers() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    maak_profiel(&bron_thuis.join("Library/Application Support/Arc/User Data"), info_cache());
    let omg = omgeving(Os::Mac, &bron_thuis, Arc::new(Nep::default().met_sleutel("Arc Safe Storage", "Arc", b"arc")));
    let (o, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"-") }, &omg, "browser:arc", t.path());
    assert!(matches!(o.naar_windows, verhuis_kern::model::Dekking::Deels(_)));
    let doel_uit = Arc::new(Nep::default());
    doel_uit.antwoord("reg query", "\r\nHKEY_CURRENT_USER\\...\\UserChoice\r\n    ProgId    REG_SZ    ChromeHTML\r\n");
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), doel_uit);
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"DOEL") }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels, "{u:?}");
    let bm: serde_json::Value = serde_json::from_slice(&fs::read(h.thuis.join(WIN).join("Default/Bookmarks")).unwrap()).unwrap();
    let balk = bm.pointer("/roots/bookmark_bar/children").unwrap().as_array().unwrap();
    assert_eq!(balk[0]["name"], "Uit Arc");
    assert_eq!(balk[0]["children"][0]["url"], "https://voorbeeld.nl/");
    // Ongedaan maken haalt het nieuwe bladwijzerbestand weg.
    assert!(terugdraaien(&h.terugmap, &verhuis_kern::uitvoer::Opname::default()).unwrap().is_empty());
    assert!(!h.thuis.join(WIN).join("Default/Bookmarks").exists());
}

/// De vastgelegde bundel van een echte Chrome 158 op de Mac (v11, meta.version 24)
/// naar Windows: het cookie is daarna met de Windows-sleutel te lezen.
#[test]
fn echte_mac_bundel_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/b_data/mac-chrome");
    let map = t.path().join("ontvangen");
    verhuis_kern::herstel::kopieer_recursief(&fixture, &map).unwrap();
    let inhoud: verhuis_kern::model::OnderdeelInhoud = serde_json::from_slice(&fs::read(fixture.join("inhoud.json")).unwrap()).unwrap();
    let mock = BrowserSleutel::mac(b"mock_password");
    assert_eq!(lees_cookie(&map.join("data/Default/Cookies"), &mock, "verhuis").unwrap().as_deref(), Some("ingelogd-42"));
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Nep::default()));
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"DOEL") }, &inhoud, &map, &mut h);
    assert!(u.regels.iter().any(|r| r.nl == "1 cookies (ingelogde sites)"), "{u:?}");
    let doel = h.thuis.join(WIN);
    let ls: serde_json::Value = serde_json::from_slice(&fs::read(doel.join("Local State")).unwrap()).unwrap();
    let k = sleutel_uit_local_state(&ls, &NepDpapi { machine: b"DOEL".to_vec() }).unwrap().unwrap();
    assert_eq!(lees_cookie(&doel.join("Default/Cookies"), &BrowserSleutel::Gcm(k), "verhuis").unwrap().as_deref(), Some("ingelogd-42"));
}

/// Cookiedatabase van een oudere Chrome: zonder SHA-256 van de host (versie < 24).
fn maak_oude_cookies(pad: &Path, versie: u32, rijen: &[(&str, &str, Vec<u8>)]) {
    let c = Connection::open(pad).unwrap();
    c.execute_batch(&format!(
        "CREATE TABLE meta(key LONGVARCHAR NOT NULL UNIQUE PRIMARY KEY, value LONGVARCHAR);
         INSERT INTO meta VALUES('version','{versie}');
         CREATE TABLE cookies(creation_utc INTEGER NOT NULL, host_key TEXT NOT NULL, name TEXT NOT NULL, value TEXT NOT NULL, encrypted_value BLOB NOT NULL, path TEXT NOT NULL);"
    ))
    .unwrap();
    for (host, naam, enc) in rijen {
        c.execute("INSERT INTO cookies VALUES(1, ?1, ?2, '', ?3, '/')", rusqlite::params![host, naam, enc]).unwrap();
    }
}

/// Windows 10 met een Chrome van voor versie 80: geen os_crypt-sleutel, alles rauwe DPAPI.
#[test]
fn oude_windows_chrome_naar_mac_en_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    let basis = bron_thuis.join(WIN);
    maak_profiel(&basis, info_cache());
    let dp = NepDpapi { machine: b"BRON".to_vec() };
    maak_oude_cookies(&basis.join("Default/Cookies"), 11, &[(".a.nl", "c", dp.beschermen(b"oud-a").unwrap())]);
    maak_logins(&basis.join("Default/Login Data"), &[("https://a.nl/", dp.beschermen(b"pw-oud").unwrap())]);
    let omg = omgeving(Os::Windows, &bron_thuis, Arc::new(Nep::default()));
    let (_, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"BRON") }, &omg, "browser:chrome", t.path());
    assert!(map.join("geheim.json").is_file(), "op de bron een sleutel gemaakt");

    // Naar een nieuwe Mac.
    let kopie = t.path().join("kopie");
    verhuis_kern::herstel::kopieer_recursief(&map, &kopie).unwrap();
    let doel_uit = Arc::new(Nep::default());
    let mut h = herstel(Os::Windows, Os::Mac, t.path(), doel_uit.clone());
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"-") }, &inhoud, &kopie, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(!u.handmatig.is_empty(), "kruislings: stap voor opnieuw inloggen waar nodig");
    let ms = BrowserSleutel::mac(&doel_uit.sleutel("Chrome Safe Storage").unwrap().geheim);
    let doel = h.thuis.join(MAC);
    assert_eq!(lees_cookie(&doel.join("Default/Cookies"), &ms, "c").unwrap().as_deref(), Some("oud-a"));
    assert_eq!(lees_wachtwoord(&doel.join("Default/Login Data"), &ms, "https://a.nl/").as_deref(), Some("pw-oud"));

    // Naar een nieuwe Windows-computer.
    let t2 = tempfile::tempdir().unwrap();
    let mut h2 = herstel(Os::Windows, Os::Windows, t2.path(), Arc::new(Nep::default()));
    let u2 = zet_neer(&ChromiumHersteller { d: diensten(b"DOEL") }, &inhoud, &map, &mut h2);
    assert_eq!(u2.status, Status::Gelukt, "{u2:?}");
    let ls: serde_json::Value = serde_json::from_slice(&fs::read(h2.thuis.join(WIN).join("Local State")).unwrap()).unwrap();
    let k = sleutel_uit_local_state(&ls, &NepDpapi { machine: b"DOEL".to_vec() }).unwrap().unwrap();
    assert_eq!(lees_cookie(&h2.thuis.join(WIN).join("Default/Cookies"), &BrowserSleutel::Gcm(k), "c").unwrap().as_deref(), Some("oud-a"));
}

/// Oudere Chrome op een Intel-Mac met macOS 11: cookies zonder hostvoorvoegsel.
#[test]
fn oude_mac_chrome_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    let basis = bron_thuis.join(MAC);
    maak_profiel(&basis, info_cache());
    let s = BrowserSleutel::mac(b"oud");
    maak_oude_cookies(&basis.join("Default/Cookies"), 16, &[(".a.nl", "c", s.versleutel(b"zonder-hash", b"v10").unwrap())]);
    let omg = omgeving(Os::Mac, &bron_thuis, Arc::new(Nep::default().met_sleutel("Chrome Safe Storage", "Chrome", b"oud")));
    let (_, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"-") }, &omg, "browser:chrome", t.path());
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Nep::default()));
    zet_neer(&ChromiumHersteller { d: diensten(b"DOEL") }, &inhoud, &map, &mut h);
    let doel = h.thuis.join(WIN);
    let ls: serde_json::Value = serde_json::from_slice(&fs::read(doel.join("Local State")).unwrap()).unwrap();
    let k = sleutel_uit_local_state(&ls, &NepDpapi { machine: b"DOEL".to_vec() }).unwrap().unwrap();
    // De database houdt zijn versie; de nieuwe Chrome zet hem zelf om naar versie 24.
    let c = Connection::open(doel.join("Default/Cookies")).unwrap();
    let w: Vec<u8> = c.query_row("SELECT encrypted_value FROM cookies", [], |r| r.get(0)).unwrap();
    assert_eq!(BrowserSleutel::Gcm(k).ontsleutel(&w), Ontsleuteld::Plat(b"zonder-hash".to_vec()));
}

#[test]
fn arc_naar_windows_met_arc_geinstalleerd() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    maak_profiel(&bron_thuis.join("Library/Application Support/Arc/User Data"), info_cache());
    let omg = omgeving(Os::Mac, &bron_thuis, Arc::new(Nep::default().met_sleutel("Arc Safe Storage", "Arc", b"arc")));
    let (_, inhoud, map) = pak_in(&ChromiumVerzamelaar { d: diensten(b"-") }, &omg, "browser:arc", t.path());
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Nep::default()));
    let pakket = h.thuis.join("AppData/Local/Packages/TheBrowserCompany.Arc_proef");
    fs::create_dir_all(&pakket).unwrap();
    let u = zet_neer(&ChromiumHersteller { d: diensten(b"DOEL") }, &inhoud, &map, &mut h);
    assert!(u.regels.iter().any(|r| r.nl.contains("2 profielen")), "{u:?}");
    assert!(pakket.join("LocalCache/Local/Arc/User Data/Default/Bookmarks").is_file());

    // En Arc op een Windows-bron wordt gevonden.
    let omg2 = omgeving(Os::Windows, &h.thuis, Arc::new(Nep::default()));
    assert!(verhuis_kern::platform::Verzamelaar::scan(&ChromiumVerzamelaar { d: diensten(b"DOEL") }, &omg2).unwrap().iter().any(|o| o.id == "browser:arc"));
}
