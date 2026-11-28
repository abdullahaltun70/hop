//! Rondgangstests sleutels: Electron-inlog, sleutelhanger, referentiebeheer, wifi.

mod b_gemeen;

use b_gemeen::*;
use std::fs;
use std::sync::Arc;
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status, Toestemming};
use verhuis_kern::platform::browsers::dpapi_win::{sleutel_in_local_state, sleutel_uit_local_state, NepDpapi};
use verhuis_kern::platform::browsers::electron::{ElectronHersteller, ElectronVerzamelaar};
use verhuis_kern::platform::browsers::generiek::{SleutelsHersteller, SleutelsVerzamelaar};
use verhuis_kern::platform::browsers::referenties_win::{NepReferenties, Referentie};
use verhuis_kern::platform::browsers::wifi::{lees_windows_profiel, windows_profiel, Netwerk, WifiHersteller, WifiVerzamelaar};
use verhuis_kern::platform::browsers::Diensten;
use verhuis_kern::platform::Verzamelaar;

fn d() -> Diensten {
    Diensten { dpapi: Arc::new(NepDpapi { machine: b"BRON".to_vec() }), referenties: Arc::new(NepReferenties::default()), ..Diensten::default() }
}

#[test]
fn electron_mac_naar_mac() {
    let t = tempfile::tempdir().unwrap();
    let bron = Nep::default()
        .met_sleutel("Slack Safe Storage", "Slack Key", b"slack-geheim")
        .met_sleutel("Chrome Safe Storage", "Chrome", b"chrome")
        .met_sleutel("1Password Safe Storage", "1Password", b"x")
        .met_sleutel("Nieuwe App Safe Storage", "Nieuwe App Key", b"n");
    let omg = omgeving(Os::Mac, &t.path().join("bron"), Arc::new(bron));
    let v = ElectronVerzamelaar { d: d() };
    let ids: Vec<String> = v.scan(&omg).unwrap().into_iter().map(|o| o.id).collect();
    assert_eq!(ids, vec!["sleutels:nieuwe-app", "sleutels:slack"], "geen browsers, geen 1Password");
    let (o, inhoud, map) = pak_in(&v, &omg, "sleutels:slack", t.path());
    assert_eq!(o.hoort_bij.as_deref(), Some("app:slack"));
    assert_eq!(o.vraagt, vec![Toestemming::Sleutelhanger { aantal: 1 }]);
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));

    let doel = Arc::new(Nep::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    fs::create_dir_all(h.programmas.join("Slack.app")).unwrap();
    let u = zet_neer(&ElectronHersteller { d: d() }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    let item = doel.sleutel("Slack Safe Storage").unwrap();
    assert_eq!((item.account.as_str(), item.geheim.as_slice()), ("Slack Key", b"slack-geheim".as_slice()));
    assert!(item.apps[0].ends_with("Slack.app"));
    assert!(terugdraaien(&h.terugmap, doel.as_ref()).unwrap().is_empty());
    assert!(doel.sleutel("Slack Safe Storage").is_none());

    // App draaide al op het doel: niets overschrijven.
    let t2 = tempfile::tempdir().unwrap();
    let doel2 = Arc::new(Nep::default().met_sleutel("Slack Safe Storage", "Slack Key", b"eigen"));
    let mut h2 = herstel(Os::Mac, Os::Mac, t2.path(), doel2.clone());
    let u2 = zet_neer(&ElectronHersteller { d: d() }, &inhoud, &map, &mut h2);
    assert_eq!(u2.status, Status::Deels);
    assert_eq!(doel2.sleutel("Slack Safe Storage").unwrap().geheim, b"eigen");

    // Naar Windows: eerlijk overslaan.
    let mut h3 = herstel(Os::Mac, Os::Windows, t2.path(), Arc::new(Nep::default()));
    assert_eq!(zet_neer(&ElectronHersteller { d: d() }, &inhoud, &map, &mut h3).status, Status::Overgeslagen);
}

#[test]
fn electron_windows_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    let app = bron.join("AppData/Roaming/discord");
    fs::create_dir_all(&app).unwrap();
    let mut ls = serde_json::json!({"browser": {"x": 1}});
    sleutel_in_local_state(&mut ls, &[5u8; 32], &NepDpapi { machine: b"BRON".to_vec() }).unwrap();
    fs::write(app.join("Local State"), serde_json::to_vec(&ls).unwrap()).unwrap();
    fs::create_dir_all(bron.join("AppData/Roaming/Leeg")).unwrap();
    let omg = omgeving(Os::Windows, &bron, Arc::new(Nep::default()));
    let (o, inhoud, map) = pak_in(&ElectronVerzamelaar { d: d() }, &omg, "sleutels:discord", t.path());
    assert_eq!(o.hoort_bij.as_deref(), Some("app:discord"));
    assert_eq!(o.sluit_eerst, vec!["Discord"]);

    // Doel: stroom A heeft de map van Discord al neergezet, met de oude Local State.
    let mut h = herstel(Os::Windows, Os::Windows, t.path(), Arc::new(Nep::default()));
    let doel_app = h.thuis.join("AppData/Roaming/discord");
    fs::create_dir_all(&doel_app).unwrap();
    fs::write(doel_app.join("Local State"), serde_json::to_vec(&ls).unwrap()).unwrap();
    let doel_d = Diensten { dpapi: Arc::new(NepDpapi { machine: b"DOEL".to_vec() }), ..d() };
    let u = zet_neer(&ElectronHersteller { d: doel_d }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    let nieuw: serde_json::Value = serde_json::from_slice(&fs::read(doel_app.join("Local State")).unwrap()).unwrap();
    assert_eq!(sleutel_uit_local_state(&nieuw, &NepDpapi { machine: b"DOEL".to_vec() }).unwrap(), Some([5u8; 32]));
    assert_eq!(nieuw["browser"]["x"], 1, "rest van Local State blijft");
}

fn cli_bron() -> Nep {
    // Verzonnen gegevens; de bron heet "oud" met thuismap /Users/oud (zie herstel()).
    let n = Nep::default()
        .met_sleutel("gh:github.com", "proefgebruiker", b"gho_nep")
        .met_sleutel("Claude Code-credentials", "proef", b"{\"claudeAiOauth\":{\"accessToken\":\"nep\"}}")
        .met_sleutel("Supabase CLI", "supabase", b"sbp_nep")
        .met_sleutel("com.apple.assistant", "x", b"weg")
        .met_sleutel("Slack Safe Storage", "Slack Key", b"elders")
        .met_sleutel("docker-credential", "ik", b"geweigerd");
    n.sleutels.lock().unwrap().insert("inet:github.com|proefgebruiker".into(), NepItem { account: "proefgebruiker".into(), geheim: b"ghp_nep".to_vec(), apps: vec![] });
    n.sleutels.lock().unwrap().insert(
        "OpenSSH#SSH: /proef/bron/.ssh/id_ed25519".into(),
        NepItem { account: "/proef/bron/.ssh/id_ed25519".into(), geheim: b"wachtzin".to_vec(), apps: vec![] },
    );
    n.weiger.lock().unwrap().push("docker-credential".into());
    n
}

#[test]
fn sleutelhanger_mac_naar_mac_in_groepen() {
    let t = tempfile::tempdir().unwrap();
    let omg = omgeving(Os::Mac, std::path::Path::new("/proef/bron"), Arc::new(cli_bron()));
    let v = SleutelsVerzamelaar { d: d() };
    let lijst = v.scan(&omg).unwrap();
    let ids: Vec<(&str, Option<&str>)> = lijst.iter().map(|o| (o.id.as_str(), o.hoort_bij.as_deref())).collect();
    assert_eq!(
        ids,
        vec![
            ("sleutels:cli-gh", Some("dev:cli:gh")),
            ("sleutels:cli-supabase", Some("dev:cli:supabase")),
            ("sleutels:cli-claude", Some("dev:cli:claude")),
            ("sleutels:git", Some("dev:git")),
            ("sleutels:ssh", Some("dev:ssh")),
            ("sleutels:sleutelhanger", None),
        ]
    );
    let claude = lijst.iter().find(|o| o.id == "sleutels:cli-claude").unwrap();
    assert_eq!(claude.naar_windows, Dekking::Volledig);
    assert!(matches!(lijst[0].naar_windows, Dekking::Niet(_)));

    // Doel: andere gebruiker en thuismap; Supabase stond er al.
    let doel = Arc::new(Nep::default().met_sleutel("Supabase CLI", "supabase", b"eigen"));
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    h.bron.thuis = "/proef/bron".into();
    h.bron.gebruiker = "proef".into();
    h.doel.gebruiker = "nieuw".into();
    for id in ["sleutels:cli-gh", "sleutels:cli-supabase", "sleutels:cli-claude", "sleutels:git", "sleutels:ssh", "sleutels:sleutelhanger"] {
        let (_, inhoud, map) = pak_in(&v, &omg, id, &t.path().join(id.replace(':', "_")));
        let u = zet_neer(&SleutelsHersteller { d: d() }, &inhoud, &map, &mut h);
        if id == "sleutels:sleutelhanger" {
            assert_eq!(u.status, Status::Deels, "één item was geweigerd: {u:?}");
        }
    }
    assert_eq!(doel.sleutel("gh:github.com").unwrap().geheim, b"gho_nep");
    assert!(doel.sleutel("gh:github.com").unwrap().apps.is_empty(), "zonder -T: security zelf (en CLI's die security gebruiken) mag lezen");
    assert_eq!(doel.sleutel("Supabase CLI").unwrap().geheim, b"eigen", "bestaand item blijft");
    assert_eq!(doel.sleutel("Claude Code-credentials").unwrap().account, "nieuw", "gebruikersnaam herschreven");
    assert_eq!(doel.sleutel("inet:github.com|proefgebruiker").unwrap().geheim, b"ghp_nep");
    let ssh_doel = format!("{}/.ssh/id_ed25519", h.thuis.display());
    assert_eq!(doel.sleutel("OpenSSH").unwrap().account, ssh_doel);
    assert!(doel.regels().iter().any(|r| r.contains(&format!("label=SSH: {ssh_doel}"))), "label naar de nieuwe thuismap");
    assert!(doel.regels().iter().all(|r| !r.contains("gho_nep") && !r.contains("wachtzin")), "geen geheim in een opdrachtregel");
    // Terugdraaien haalt alles weg wat wij zetten, ook het internetwachtwoord.
    assert!(terugdraaien(&h.terugmap, doel.as_ref()).unwrap().is_empty());
    assert!(doel.sleutel("inet:github.com|proefgebruiker").is_none());
    assert!(doel.sleutel("gh:github.com").is_none());
    assert!(doel.sleutel("Supabase CLI").is_some());
}

#[test]
fn sleutelhanger_mac_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let omg = omgeving(Os::Mac, std::path::Path::new("/proef/bron"), Arc::new(cli_bron()));
    let v = SleutelsVerzamelaar { d: d() };
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Nep::default()));
    let (_, inhoud, map) = pak_in(&v, &omg, "sleutels:cli-claude", &t.path().join("c"));
    let u = zet_neer(&SleutelsHersteller { d: d() }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(fs::read_to_string(h.thuis.join(".claude/.credentials.json")).unwrap(), "{\"claudeAiOauth\":{\"accessToken\":\"nep\"}}");
    let (_, inhoud, map) = pak_in(&v, &omg, "sleutels:cli-gh", &t.path().join("g"));
    let u = zet_neer(&SleutelsHersteller { d: d() }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels);
    assert!(u.handmatig[0].tekst.nl.contains("gh auth login"));
}

#[test]
fn referenties_windows_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let refs = NepReferenties::default();
    for doel in ["git:https://github.com", "MicrosoftAccount:user=ik@outlook.com", "Bestaat"] {
        refs.inhoud.lock().unwrap().push(Referentie { doel: doel.into(), gebruiker: "ik".into(), geheim: "Z2VoZWlt".into(), bewaren: 2, opmerking: None });
    }
    let bron_d = Diensten { referenties: Arc::new(refs), ..d() };
    let omg = omgeving(Os::Windows, &t.path().join("bron"), Arc::new(Nep::default()));
    let (o, inhoud, map) = pak_in(&SleutelsVerzamelaar { d: bron_d }, &omg, "sleutels:referenties", t.path());
    assert_eq!(o.aantal, Some(2));
    let doel_refs = Arc::new(NepReferenties::default());
    doel_refs.inhoud.lock().unwrap().push(Referentie { doel: "Bestaat".into(), gebruiker: "x".into(), geheim: "".into(), bewaren: 2, opmerking: None });
    let doel_d = Diensten { referenties: doel_refs.clone(), ..d() };
    let mut h = herstel(Os::Windows, Os::Windows, t.path(), Arc::new(Nep::default()));
    let u = zet_neer(&SleutelsHersteller { d: doel_d }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt);
    let l = doel_refs.inhoud.lock().unwrap().clone();
    assert_eq!(l.len(), 2);
    assert_eq!(l[1].doel, "git:https://github.com");
    let terug = fs::read_to_string(h.terugmap.join("terug.json")).unwrap();
    assert!(terug.contains("/delete:git:https://github.com"));
}

const MAC_POORTEN: &str = "\nHardware Port: Ethernet\nDevice: en1\n\nHardware Port: Wi-Fi\nDevice: en0\nEthernet Address: 00\n";

#[test]
fn wifi_mac_naar_windows_en_mac() {
    let t = tempfile::tempdir().unwrap();
    let bron = Nep::default();
    bron.antwoord("networksetup -listallhardwareports", MAC_POORTEN);
    bron.antwoord("networksetup -listpreferredwirelessnetworks en0", "Preferred networks on en0:\n\tThuis\n\tCafé \"Open\"\n");
    // Uitvoer van het beheerdersscript: ssid-hex TAB wachtwoord-hex.
    let hexen = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    let plist = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>wifi.network.ssid.Café \"Open\"</key><dict><key>SupportedSecurityTypes</key><string>Open</string></dict><key>wifi.network.ssid.Thuis</key><dict><key>SupportedSecurityTypes</key><string>WPA2 Personal</string></dict></dict></plist>\n";
    bron.antwoord("osascript -e do shell script", &format!("{}\t{}\n{}\t\n---PLIST---\n{plist}", hexen("Thuis"), hexen("geheim & <1>"), hexen("Café \"Open\"")));
    let bron = Arc::new(bron);
    let omg = omgeving(Os::Mac, &t.path().join("bron"), bron.clone());
    let (o, inhoud, map) = pak_in(&WifiVerzamelaar, &omg, "wifi", t.path());
    assert_eq!(o.vraagt, vec![Toestemming::Beheerder]);
    assert_eq!(o.aantal, Some(2));
    assert!(bron.regels().iter().any(|r| r.contains("with administrator privileges")));
    let netwerken: Vec<Netwerk> = serde_json::from_slice(&fs::read(map.join("netwerken.json")).unwrap()).unwrap();
    assert_eq!(netwerken[0].wachtwoord.as_deref(), Some("geheim & <1>"));
    assert_eq!((netwerken[0].beveiliging.as_str(), netwerken[1].beveiliging.as_str()), ("wpa2", "open"));

    // Naar Windows: een profiel per netwerk via netsh.
    let doel = Arc::new(Nep::default());
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), doel.clone());
    let kopie = t.path().join("kopie");
    verhuis_kern::herstel::kopieer_recursief(&map, &kopie).unwrap();
    let u = zet_neer(&WifiHersteller, &inhoud, &kopie, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(doel.regels().iter().filter(|r| r.starts_with("netsh wlan add profile")).count(), 2);

    // Naar een Mac die "Thuis" al kent: alleen het andere als beheerdersstap.
    let doel2 = Nep::default();
    doel2.antwoord("networksetup -listallhardwareports", MAC_POORTEN);
    doel2.antwoord("networksetup -listpreferredwirelessnetworks en0", "Preferred networks on en0:\n\tThuis\n");
    let mut h2 = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(doel2));
    let u2 = zet_neer(&WifiHersteller, &inhoud, &map, &mut h2);
    let stappen = h2.beheerder_stappen();
    assert_eq!(stappen.len(), 1);
    assert_eq!(stappen[0].opdracht[..6], ["/usr/sbin/networksetup", "-addpreferredwirelessnetworkatindex", "en0", "Café \"Open\"", "1", "OPEN"]);
    assert!(u2.regels.iter().any(|r| r.nl.contains("1 kende dit apparaat al")));
}

#[test]
fn wifi_windows_naar_mac() {
    let t = tempfile::tempdir().unwrap();
    let thuis = Netwerk { ssid: "Thuis".into(), beveiliging: "wpa3".into(), wachtwoord: Some("wachtwoord1".into()), xml: None };
    let werk = Netwerk { ssid: "Werk".into(), beveiliging: "zakelijk".into(), wachtwoord: None, xml: None };
    let x1 = windows_profiel(&thuis);
    let x2 = windows_profiel(&werk).replace("WPA2PSK", "WPA2");
    assert_eq!(lees_windows_profiel(&x1).unwrap(), thuis);
    let bron = Nep::default();
    bron.netsh.lock().unwrap().extend([("Wi-Fi-Thuis.xml".to_string(), x1), ("Wi-Fi-Werk.xml".to_string(), x2)]);
    let omg = omgeving(Os::Windows, &t.path().join("bron"), Arc::new(bron));
    let (o, inhoud, map) = pak_in(&WifiVerzamelaar, &omg, "wifi", t.path());
    assert_eq!(o.aantal, Some(2));
    assert!(map.join("win/Wi-Fi-Thuis.xml").is_file());
    let doel = Nep::default();
    doel.antwoord("networksetup -listallhardwareports", MAC_POORTEN);
    let mut h = herstel(Os::Windows, Os::Mac, t.path(), Arc::new(doel));
    let u = zet_neer(&WifiHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels, "zakelijk netwerk kan niet");
    let s = h.beheerder_stappen();
    assert_eq!(s.len(), 1);
    assert_eq!(s[0].opdracht[3..], ["Thuis", "0", "WPA3", "wachtwoord1"]);
    let _ = WifiVerzamelaar.naam();
}

#[test]
fn wifi_mac_zonder_wachtwoord_en_soort_raadt_niet() {
    let t = tempfile::tempdir().unwrap();
    let bron = Nep::default();
    bron.antwoord("networksetup -listallhardwareports", MAC_POORTEN);
    bron.antwoord("networksetup -listpreferredwirelessnetworks en0", "Preferred networks on en0:\n\tGeweigerd\n");
    // De gebruiker weigerde: geen wachtwoord, geen lijst met soorten.
    let omg = omgeving(Os::Mac, &t.path().join("bron"), Arc::new(bron));
    let (_, inhoud, map) = pak_in(&WifiVerzamelaar, &omg, "wifi", t.path());
    let doel = Nep::default();
    doel.antwoord("networksetup -listallhardwareports", MAC_POORTEN);
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(doel));
    let u = zet_neer(&WifiHersteller, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels);
    assert!(h.beheerder_stappen().is_empty(), "geen open netwerk verzinnen");
}
