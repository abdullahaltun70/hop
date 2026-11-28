//! Rondgangstests passkeys en wachtwoordbeheer (`sleutels:passkeys`): vaststellen op
//! de bron zonder geheimen, stappen op het doel, KeePassXC-database als bestand.

mod m_gemeen;

use m_gemeen::*;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status};
use verhuis_kern::platform::browsers::wachtwoordbeheer::*;

const MOBILEME_AAN: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>Accounts</key><array><dict>
<key>AccountID</key><string>proef@example.com</string><key>LoggedIn</key><true/>
<key>Services</key><array>
<dict><key>Name</key><string>CLOUDDESK</string><key>Enabled</key><true/></dict>
<dict><key>Name</key><string>KEYCHAIN_SYNC</string><key>Enabled</key><integer>1</integer></dict>
</array></dict></array></dict></plist>"#;

fn schrijf(p: &Path, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
}

#[test]
fn icloud_lezen() {
    assert_eq!(lees_icloud(MOBILEME_AAN.as_bytes()), Some(true));
    assert_eq!(lees_icloud(MOBILEME_AAN.replace("<integer>1</integer>", "<false/>").as_bytes()), Some(false));
    assert_eq!(lees_icloud(MOBILEME_AAN.replace("<key>LoggedIn</key><true/>", "<key>LoggedIn</key><false/>").as_bytes()), None);
    assert_eq!(lees_icloud(b"<?xml version=\"1.0\"?><plist version=\"1.0\"><dict/></plist>"), None, "niet ingelogd");
    assert_eq!(lees_icloud(b""), None);
}

#[test]
fn keepass_en_hello_lezen() {
    let ini = "[General]\nLastActiveDatabase=/Users/oud/Kluis/thuis.kdbx\nLastOpenedDatabases=/Users/oud/Kluis/thuis.kdbx, /Users/oud/Documents/werk.kdbx\nLastDir=/x\n";
    assert_eq!(lees_keepassxc_ini(ini), vec!["/Users/oud/Kluis/thuis.kdbx", "/Users/oud/Documents/werk.kdbx"]);
    let xml = "<Application><LastUsedFile><Path>C:\\Users\\oud\\Kluis &amp; zo\\a.kdbx</Path></LastUsedFile><MostRecentlyUsed><Items><ConnectionInfo><Path>..\\..\\b.kdbx</Path></ConnectionInfo></Items></MostRecentlyUsed></Application>";
    assert_eq!(lees_keepass_xml(xml), vec!["C:\\Users\\oud\\Kluis & zo\\a.kdbx"], "relatieve paden niet raden");
    let certutil = "Microsoft Passport Key Storage Provider:\n  S-1-5-21-1-2-3-1001/aaaa/login.windows.net/xyz/proef\n  RSA\n\n  S-1-5-21-1-2-3-1001/bbbb/FIDO_AUTHENTICATOR//abcd_1234\n  ECDSA_P256\n  S-1-5-21-1-2-3-1001/cccc/FIDO_AUTHENTICATOR//ef01_5678\nCertUtil: -key command completed successfully.\n";
    assert_eq!(lees_hello(certutil), Hello { in_gebruik: true, passkeys: 2 });
    assert_eq!(lees_hello("CertUtil: -key command completed successfully.\n"), Hello { in_gebruik: false, passkeys: 0 });
}

#[test]
fn database_plaatsen() {
    let thuis = Path::new("/Users/oud");
    assert!(matches!(plaats_database("/Users/oud/Kluis/a.kdbx", thuis, 1), Database::Mee { rel, bestand, .. } if rel == "Kluis/a.kdbx" && bestand == "db/1-a.kdbx"));
    assert!(matches!(plaats_database("/Users/oud/Documents/a.kdbx", thuis, 1), Database::InMap { map, .. } if map == "Documents"));
    assert!(matches!(plaats_database("/Users/oud/Library/CloudStorage/Dropbox/a.kdbx", thuis, 1), Database::Cloud { .. }));
    assert!(matches!(plaats_database("/Users/oud/Dropbox/a.kdbx", thuis, 1), Database::Cloud { .. }));
    assert!(matches!(plaats_database("/Volumes/USB/a.kdbx", thuis, 1), Database::Buiten { .. }));
    let win = Path::new("C:\\Users\\oud");
    assert!(matches!(plaats_database("C:/Users/oud/OneDrive - Werk/a.kdbx", win, 1), Database::Cloud { .. }));
    assert!(matches!(plaats_database("c:\\users\\oud\\Kluis\\a.kdbx", win, 2), Database::Mee { rel, .. } if rel == "Kluis/a.kdbx"));
}

/// Een Mac met iCloud-sleutelhanger, Chrome met account, 1Password, Bitwarden als
/// extensie in Brave, en KeePassXC met drie databases.
fn mac_bron(thuis: &Path) {
    let chrome = thuis.join("Library/Application Support/Google/Chrome");
    schrijf(&chrome.join("Local State"), r#"{"profile":{"info_cache":{"Default":{"name":"Ik"}}}}"#);
    schrijf(&chrome.join("Default/Preferences"), r#"{"account_info":[{"email":"proef@example.com"}],"google":{"services":{"consented_to_sync":true}}}"#);
    let edge = thuis.join("Library/Application Support/Microsoft Edge");
    schrijf(&edge.join("Default/Preferences"), r#"{"account_info":[]}"#);
    let brave = thuis.join("Library/Application Support/BraveSoftware/Brave-Browser");
    schrijf(&brave.join("Default/Preferences"), "{}");
    fs::create_dir_all(brave.join("Default/Extensions/nngceckbapebfimnlniiiahkandclblb/2024.1.0_0")).unwrap();
    fs::create_dir_all(thuis.join("Applications/1Password.app/Contents")).unwrap();
    let t = thuis.to_string_lossy();
    schrijf(
        &thuis.join("Library/Application Support/KeePassXC/keepassxc.ini"),
        &format!("[General]\nLastOpenedDatabases={t}/Kluis/thuis.kdbx, {t}/Documents/werk.kdbx, /Volumes/USB/reis.kdbx\n"),
    );
    schrijf(&thuis.join("Kluis/thuis.kdbx"), "versleutelde-database");
    fs::create_dir_all(thuis.join("Applications/KeePassXC.app")).unwrap();
}

fn nep_mac(icloud: &'static str) -> Arc<Nep> {
    Arc::new(Nep::new(move |a| if a.prog == "defaults" { ok(icloud) } else { ok("") }))
}

#[test]
fn mac_naar_mac_en_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    mac_bron(&bron);
    let omg = omgeving(Os::Mac, &bron, nep_mac(MOBILEME_AAN));
    let (o, inhoud, map) = pak_in(&PasskeysVerzamelaar, &omg, ID, t.path());
    assert!(o.standaard_aan && o.vraagt.is_empty());
    assert!(matches!(&o.naar_mac, Dekking::Deels(d) if d.nl.contains("ook niet met Hop")));
    let uitleg = o.uitleg.as_ref().unwrap();
    assert!(uitleg.nl.contains("iCloud-sleutelhanger staat aan") && uitleg.nl.contains("Google Chrome met account") && !uitleg.nl.contains("Edge"), "{uitleg:?}");
    assert!(uitleg.nl.contains("1Password") && uitleg.nl.contains("Bitwarden") && uitleg.nl.contains("KeePassXC"));
    assert!(!serde_json::to_string(&o.meta).unwrap().contains("proef@example.com"), "geen accountnamen");
    assert_eq!(o.aantal, Some(1));
    assert!(map.join("db/1-thuis.kdbx").is_file());

    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Nep::new(|_| ok(""))));
    let u = zet_neer(&PasskeysHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels, "reis.kdbx stond op een USB-stick: {u:?}");
    let stappen: Vec<&str> = u.handmatig.iter().map(|s| s.tekst.nl.as_str()).collect();
    assert!(stappen[0].starts_with("Log in bij iCloud"));
    assert_eq!(u.handmatig[0].open.as_deref(), Some("x-apple.systempreferences:com.apple.systempreferences.AppleIDSettings"));
    assert!(stappen.iter().any(|s| s.contains("Google Chrome met je Google-account. Wachtwoorden en passkeys")), "sync stond aan: niets over aanzetten");
    assert!(stappen.iter().any(|s| s.contains("1Password") && s.contains("Secret Key")));
    assert!(stappen.iter().any(|s| s.contains("Bitwarden")));
    assert!(stappen.iter().any(|s| s.contains("reis.kdbx") && s.contains("USB-stick")));
    assert!(u.regels.iter().any(|r| r.nl.contains("werk.kdbx komt mee met je map Documenten")));
    assert_eq!(fs::read_to_string(h.thuis.join("Kluis/thuis.kdbx")).unwrap(), "versleutelde-database");
    let laatste = u.handmatig.last().unwrap();
    assert!(laatste.tekst.nl.contains("ook niet met Hop") && laatste.tekst.nl.contains("Touch ID"));
    assert_eq!(laatste.open.as_deref(), Some("x-apple.systempreferences:com.apple.Touch-ID-Settings.extension"));
    geen_streepjes(&alle_teksten(&u));
    assert!(terugdraaien(&h.terugmap, &Nep::new(|_| ok(""))).unwrap().is_empty());
    assert!(!h.thuis.join("Kluis/thuis.kdbx").exists());

    // Naar Windows: iCloud voor Windows, Windows Hello instellen.
    let t2 = tempfile::tempdir().unwrap();
    // Het eerste neerzetten verplaatste de database uit de bundel; pak opnieuw in.
    let (_, inhoud, map) = pak_in(&PasskeysVerzamelaar, &omg, ID, t2.path());
    let mut h2 = herstel(Os::Mac, Os::Windows, t2.path(), Arc::new(Nep::new(|_| ok(""))));
    let u2 = zet_neer(&PasskeysHersteller, &inhoud, &map, &mut h2);
    assert!(u2.handmatig[0].tekst.nl.contains("iCloud voor Windows"));
    assert_eq!(u2.handmatig.last().unwrap().open.as_deref(), Some("ms-settings:signinoptions"));
    assert!(h2.thuis.join("Kluis/thuis.kdbx").is_file());
    geen_streepjes(&alle_teksten(&u2));
}

#[test]
fn mac_icloud_uit_of_niet_ingelogd() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit_tekst: &'static str = Box::leak(MOBILEME_AAN.replace("<integer>1</integer>", "<false/>").into_boxed_str());
    let omg = omgeving(Os::Mac, &bron, nep_mac(uit_tekst));
    let (o, inhoud, map) = pak_in(&PasskeysVerzamelaar, &omg, ID, t.path());
    assert!(o.uitleg.unwrap().nl.contains("staat uit"));
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Nep::new(|_| ok(""))));
    let u = zet_neer(&PasskeysHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt);
    assert!(u.handmatig[0].tekst.nl.starts_with("iCloud-sleutelhanger stond uit"));

    // Niet bij iCloud: dan alleen de stap over de chip.
    let t2 = tempfile::tempdir().unwrap();
    let omg2 = omgeving(Os::Mac, &bron, nep_mac(""));
    let (o2, inhoud2, map2) = pak_in(&PasskeysVerzamelaar, &omg2, ID, t2.path());
    assert!(o2.uitleg.unwrap().nl.starts_with("Wat er met passkeys gebeurt"));
    let mut h2 = herstel(Os::Mac, Os::Mac, t2.path(), Arc::new(Nep::new(|_| ok(""))));
    let u2 = zet_neer(&PasskeysHersteller, &inhoud2, &map2, &mut h2);
    assert_eq!(u2.handmatig.len(), 1);
}

#[test]
fn windows_hello_naar_mac() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    let edge = bron.join("AppData/Local/Microsoft/Edge/User Data");
    schrijf(&edge.join("Default/Preferences"), r#"{"account_info":[{"email":"proef@example.com"}]}"#);
    fs::create_dir_all(edge.join("Default/Extensions/aeblfdkhhhdcdjpifhhbdiojplfjncoa")).unwrap();
    let t_s = bron.to_string_lossy();
    schrijf(&bron.join("AppData/Roaming/KeePass/KeePass.config.xml"), &format!("<Application><LastUsedFile><Path>{t_s}/Kluis/k.kdbx</Path></LastUsedFile></Application>"));
    schrijf(&bron.join("Kluis/k.kdbx"), "kdbx");
    let certutil = "  S-1-5-21-9/aa/FIDO_AUTHENTICATOR//x_1\n  S-1-5-21-9/bb/FIDO_AUTHENTICATOR//y_2\n  S-1-5-21-9/cc/FIDO_AUTHENTICATOR//z_3\n";
    let uit = Arc::new(Nep::new(move |a| if a.prog == "certutil" { ok(certutil) } else { ok("") }));
    let omg = omgeving(Os::Windows, &bron, uit.clone());
    let (o, inhoud, map) = pak_in(&PasskeysVerzamelaar, &omg, ID, t.path());
    assert!(uit.lijst().iter().any(|a| a.regel() == "certutil -csp Microsoft Passport Key Storage Provider -key -user"));
    let uitleg = o.uitleg.unwrap().nl;
    assert!(uitleg.contains("3 passkeys in Windows Hello") && uitleg.contains("Microsoft Edge met account") && uitleg.contains("1Password"), "{uitleg}");
    assert!(uitleg.contains("KeePass"), "KeePass gevonden via zijn instellingen");

    let mut h = herstel(Os::Windows, Os::Mac, t.path(), Arc::new(Nep::new(|_| ok(""))));
    let u = zet_neer(&PasskeysHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels, "drie passkeys blijven achter");
    let laatste = u.handmatig.last().unwrap();
    assert!(laatste.tekst.nl.starts_with("Je 3 passkeys in Windows Hello kunnen nergens heen, ook niet met Hop"));
    assert!(laatste.tekst.nl.contains("Passkey maken") && laatste.tekst.nl.contains("Touch ID"));
    assert!(u.handmatig.iter().any(|s| s.tekst.nl.contains("Microsoft Edge met je Microsoft-account en zet synchroniseren aan")));
    assert!(h.thuis.join("Kluis/k.kdbx").is_file());
    assert!(u.handmatig.iter().any(|s| s.tekst.nl.contains("in KeePassXC")), "op de Mac is KeePassXC de app voor .kdbx");
    geen_streepjes(&alle_teksten(&u));
}
