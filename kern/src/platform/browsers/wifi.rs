//! `wifi`: bekende wifi-netwerken met wachtwoord, ook kruislings (naam,
//! wachtwoord en soort beveiliging).
//!
//! Mac, inpakken: de lijst komt uit `networksetup -listpreferredwirelessnetworks`
//! (vraagt niets). De wachtwoorden staan in de systeemsleutelhanger; die lezen we
//! in één beheerdersstap (`osascript ... with administrator privileges`) met
//! `security find-generic-password -D "AirPort network password" -w` per netwerk.
//! Of macOS daarbij per netwerk nog een venster toont, is op deze Mac niet
//! gemeten (zie verslag/b.md).
//! Mac, neerzetten: `networksetup -addpreferredwirelessnetworkatindex` als
//! beheerdersstap (één wachtwoordvraag aan het eind, samen met de rest).
//! Windows: `netsh wlan export profile key=clear` en `netsh wlan add profile`.

use super::{bron_os, os_str, t};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Status, Toestemming, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use crate::uitvoer::Uitvoerder;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Netwerk {
    pub ssid: String,
    /// "open", "wep", "wpa", "wpa2", "wpa3", "zakelijk", "onbekend".
    pub beveiliging: String,
    pub wachtwoord: Option<String>,
    /// Windows-bron: naam van het oorspronkelijke profielbestand in de bundel.
    #[serde(default)]
    pub xml: Option<String>,
}

// ── Mac ──

/// Het apparaat van de wifi-kaart ("en0") uit `networksetup -listallhardwareports`.
pub fn mac_wifi_apparaat(uit: &dyn Uitvoerder) -> Option<String> {
    let r = uit.draai("networksetup", &["-listallhardwareports"], None).ok()?;
    let tekst = r.tekst();
    let mut wifi = false;
    for regel in tekst.lines() {
        if let Some(p) = regel.strip_prefix("Hardware Port: ") {
            wifi = p.trim() == "Wi-Fi" || p.trim() == "AirPort";
        } else if let Some(d) = regel.strip_prefix("Device: ") {
            if wifi {
                return Some(d.trim().to_string());
            }
        }
    }
    None
}

/// Bekende netwerken op de Mac, in volgorde van voorkeur.
pub fn mac_bekende(uit: &dyn Uitvoerder, apparaat: &str) -> Vec<String> {
    let Ok(r) = uit.draai("networksetup", &["-listpreferredwirelessnetworks", apparaat], None) else { return vec![] };
    if !r.ok() {
        return vec![];
    }
    r.tekst().lines().filter(|l| l.starts_with('\t') || l.starts_with("    ")).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

fn hex(s: &[u8]) -> String {
    s.iter().map(|b| format!("{b:02x}")).collect()
}

fn van_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn sh_citeer(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Het script dat als beheerder de wachtwoorden leest. Uitvoer per regel:
/// `<ssid hex>\t<wachtwoord hex>` (leeg als het niet lukte).
pub fn mac_leesscript(ssids: &[String]) -> String {
    let mut s = String::from("#!/bin/sh\n");
    for ssid in ssids {
        s.push_str(&format!(
            "printf '%s\\t' {}; /usr/bin/security find-generic-password -D 'AirPort network password' -a {} -w /Library/Keychains/System.keychain 2>/dev/null | /usr/bin/tr -d '\\n' | /usr/bin/xxd -p | /usr/bin/tr -d '\\n'; echo\n",
            sh_citeer(&hex(ssid.as_bytes())),
            sh_citeer(ssid)
        ));
    }
    // Soort beveiliging per netwerk (alleen root mag dit bestand lezen).
    s.push_str("echo '---PLIST---'; /usr/bin/plutil -convert xml1 -o - /Library/Preferences/com.apple.wifi.known-networks.plist 2>/dev/null\n");
    s
}

/// Soort beveiliging per SSID uit `com.apple.wifi.known-networks.plist`. De
/// indeling van dat bestand is niet gedocumenteerd: we zoeken per netwerk naar
/// bekende woorden in de waarden ("WPA3", "WPA2", "WEP", "Open").
pub fn lees_bekende_plist(xml: &str) -> Vec<(String, String)> {
    let Ok(v) = plist::Value::from_reader_xml(xml.as_bytes()) else { return vec![] };
    let Some(d) = v.as_dictionary() else { return vec![] };
    fn tekst(v: &plist::Value, uit: &mut String) {
        match v {
            plist::Value::String(s) => {
                uit.push_str(s);
                uit.push(' ');
            }
            plist::Value::Dictionary(d) => {
                for (k, w) in d {
                    uit.push_str(k);
                    uit.push(' ');
                    tekst(w, uit);
                }
            }
            plist::Value::Array(a) => a.iter().for_each(|w| tekst(w, uit)),
            _ => {}
        }
    }
    let mut uit = vec![];
    for (k, w) in d {
        let Some(ssid) = k.strip_prefix("wifi.network.ssid.") else { continue };
        let mut t = String::new();
        tekst(w, &mut t);
        let t = t.to_uppercase();
        let soort = if t.contains("WPA3") && !t.contains("WPA2") {
            "wpa3"
        } else if t.contains("WPA2") || t.contains("WPA3") {
            "wpa2"
        } else if t.contains("WPA") {
            "wpa"
        } else if t.contains("WEP") {
            "wep"
        } else if t.contains("802.1X") || t.contains("ENTERPRISE") || t.contains("EAP") {
            "zakelijk"
        } else if t.contains("OPEN") || t.contains("NONE") {
            "open"
        } else {
            continue;
        };
        uit.push((ssid.to_string(), soort.to_string()));
    }
    uit
}

pub fn lees_mac_uitvoer(tekst: &str) -> Vec<(String, Option<String>)> {
    let tekst = tekst.split("---PLIST---").next().unwrap_or_default();
    tekst
        .lines()
        .filter_map(|l| {
            let (s, w) = l.split_once('\t')?;
            let ssid = String::from_utf8(van_hex(s)?).ok()?;
            let w = van_hex(w).and_then(|b| String::from_utf8(b).ok()).filter(|w| !w.is_empty());
            Some((ssid, w))
        })
        .collect()
}

fn mac_soort(beveiliging: &str) -> &'static str {
    match beveiliging {
        "open" => "OPEN",
        "wep" => "WEP",
        "wpa" => "WPA",
        "wpa3" => "WPA3",
        _ => "WPA2",
    }
}

// ── Windows ──

fn xml_waarde<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let dicht = format!("</{tag}>");
    let b = xml.find(&open)? + open.len();
    let e = xml[b..].find(&dicht)? + b;
    Some(&xml[b..e])
}

fn xml_ontsnap(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

fn xml_terug(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Een profiel uit `netsh wlan export profile` lezen.
pub fn lees_windows_profiel(xml: &str) -> Option<Netwerk> {
    let ssid_blok = xml_waarde(xml, "SSID").unwrap_or(xml);
    let ssid = xml_terug(xml_waarde(ssid_blok, "name").or_else(|| xml_waarde(xml, "name"))?);
    let auth = xml_waarde(xml, "authentication").unwrap_or("open").to_lowercase();
    let beveiliging = match auth.as_str() {
        "open" if xml_waarde(xml, "encryption").map(|e| e.eq_ignore_ascii_case("WEP")).unwrap_or(false) => "wep",
        "open" => "open",
        "wpapsk" => "wpa",
        "wpa2psk" => "wpa2",
        "wpa3sae" | "wpa3" => "wpa3",
        _ => "zakelijk",
    }
    .to_string();
    let beschermd = xml_waarde(xml, "protected").map(|p| p == "true").unwrap_or(false);
    let wachtwoord = if beschermd { None } else { xml_waarde(xml, "keyMaterial").map(xml_terug) };
    Some(Netwerk { ssid, beveiliging, wachtwoord, xml: None })
}

/// Een Windows-profiel maken uit naam, wachtwoord en beveiliging.
pub fn windows_profiel(n: &Netwerk) -> String {
    let naam = xml_ontsnap(&n.ssid);
    let (auth, enc) = match n.beveiliging.as_str() {
        "open" => ("open", "none"),
        "wep" => ("open", "WEP"),
        "wpa" => ("WPAPSK", "TKIP"),
        "wpa3" => ("WPA3SAE", "AES"),
        _ => ("WPA2PSK", "AES"),
    };
    let sleutel = match (&n.wachtwoord, n.beveiliging.as_str()) {
        (Some(w), b) if b != "open" => format!(
            "<sharedKey><keyType>{}</keyType><protected>false</protected><keyMaterial>{}</keyMaterial></sharedKey>",
            if b == "wep" { "networkKey" } else { "passPhrase" },
            xml_ontsnap(w)
        ),
        _ => String::new(),
    };
    format!(
        "<?xml version=\"1.0\"?>\n<WLANProfile xmlns=\"http://www.microsoft.com/networking/WLAN/profile/v1\">\n<name>{naam}</name>\n<SSIDConfig><SSID><name>{naam}</name></SSID></SSIDConfig>\n<connectionType>ESS</connectionType>\n<connectionMode>auto</connectionMode>\n<MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{enc}</encryption><useOneX>false</useOneX></authEncryption>{sleutel}</security></MSM>\n</WLANProfile>\n"
    )
}

/// Een eigen lege tijdelijke map. Met een teller erin: twee taken tegelijk (of
/// twee tests in één proces) mogen elkaars map niet weggooien.
fn tijdelijke_map(naam: &str) -> Result<PathBuf> {
    static TELLER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = TELLER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let p = std::env::temp_dir().join(format!("hop-b-wifi-{}-{n}-{naam}", std::process::id()));
    let _ = fs::remove_dir_all(&p);
    fs::create_dir_all(&p)?;
    Ok(p)
}

/// Windows: exporteer alle profielen naar `map` en lees ze.
pub fn windows_export(uit: &dyn Uitvoerder, map: &Path, met_sleutel: bool) -> Result<Vec<(String, String)>> {
    let folder = format!("folder={}", map.display());
    let mut args = vec!["wlan", "export", "profile", folder.as_str()];
    if met_sleutel {
        args.push("key=clear");
    }
    let r = uit.draai("netsh", &args, None)?;
    if !r.ok() {
        bail!("netsh wlan export mislukt");
    }
    let mut uitv = vec![];
    for e in fs::read_dir(map)?.flatten() {
        if e.path().extension().and_then(|x| x.to_str()) == Some("xml") {
            if let Ok(x) = fs::read_to_string(e.path()) {
                uitv.push((e.file_name().to_string_lossy().into_owned(), x));
            }
        }
    }
    uitv.sort();
    Ok(uitv)
}

pub struct WifiVerzamelaar;

impl Verzamelaar for WifiVerzamelaar {
    fn naam(&self) -> &'static str {
        "wifi"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let uit = omg.uitvoerder.as_ref();
        let (namen, vraagt): (Vec<String>, Vec<Toestemming>) = match omg.apparaat.os {
            Os::Mac => {
                let Some(dev) = mac_wifi_apparaat(uit) else { return Ok(vec![]) };
                (mac_bekende(uit, &dev), vec![Toestemming::Beheerder])
            }
            Os::Windows => {
                let map = tijdelijke_map("scan")?;
                let r = windows_export(uit, &map, false);
                let _ = fs::remove_dir_all(&map);
                (r.unwrap_or_default().iter().filter_map(|(_, x)| lees_windows_profiel(x)).map(|n| n.ssid).collect(), vec![])
            }
        };
        if namen.is_empty() {
            return Ok(vec![]);
        }
        let n = namen.len();
        Ok(vec![Onderdeel {
            id: "wifi".into(),
            soort: Soort::Sleutels,
            naam: t("Wifi-netwerken", "Wi-Fi networks"),
            uitleg: Some(t(&format!("{n} bekende netwerken met wachtwoord"), &format!("{n} known networks with password"))),
            grootte: 0,
            aantal: Some(n as u64),
            standaard_aan: true,
            hoort_bij: None,
            naar_mac: Dekking::Volledig,
            naar_windows: Dekking::Volledig,
            icoon: None,
            vraagt,
            sluit_eerst: vec![],
            meta: serde_json::json!({ "netwerken": namen }),
        }])
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let uit = omg.uitvoerder.as_ref();
        let mut netwerken: Vec<Netwerk> = vec![];
        match omg.apparaat.os {
            Os::Mac => {
                let ssids: Vec<String> = serde_json::from_value(o.meta.get("netwerken").cloned().unwrap_or_default()).unwrap_or_default();
                let mut wachtwoorden: Vec<(String, Option<String>)> = vec![];
                let mut soorten: Vec<(String, String)> = vec![];
                if !omg.proef && !ssids.is_empty() {
                    let map = tijdelijke_map("lees")?;
                    let script = map.join("lees.sh");
                    fs::write(&script, mac_leesscript(&ssids))?;
                    let opdracht = format!("do shell script \"/bin/sh {}\" with administrator privileges", script.display());
                    let r = uit.draai("osascript", &["-e", &opdracht], None);
                    let _ = fs::remove_dir_all(&map);
                    if let Ok(r) = r {
                        if r.ok() {
                            let t = r.tekst();
                            wachtwoorden = lees_mac_uitvoer(&t);
                            if let Some((_, xml)) = t.split_once("---PLIST---") {
                                soorten = lees_bekende_plist(xml.trim_start());
                            }
                        }
                    }
                }
                for s in ssids {
                    let w = wachtwoorden.iter().find(|(n, _)| *n == s).and_then(|(_, w)| w.clone());
                    let bekend = soorten.iter().find(|(n, _)| *n == s).map(|(_, b)| b.clone());
                    // Geen wachtwoord en geen bekende soort: niet raden, op het doel overslaan.
                    let beveiliging = match (&w, bekend) {
                        (_, Some(b)) => b,
                        (Some(_), None) => "wpa2".into(),
                        (None, None) => "onbekend".into(),
                    };
                    netwerken.push(Netwerk { ssid: s, beveiliging, wachtwoord: w, xml: None });
                }
            }
            Os::Windows => {
                let map = tijdelijke_map("export")?;
                let r = windows_export(uit, &map, true);
                for (bestand, xml) in r.unwrap_or_default() {
                    if let Some(mut n) = lees_windows_profiel(&xml) {
                        pak.gegevens(&format!("win/{bestand}"), xml.as_bytes())?;
                        n.xml = Some(bestand);
                        netwerken.push(n);
                    }
                }
                let _ = fs::remove_dir_all(&map);
            }
        }
        pak.gegevens("netwerken.json", &serde_json::to_vec(&netwerken)?)?;
        let zonder = netwerken.iter().filter(|n| n.wachtwoord.is_none() && n.beveiliging != "open").count();
        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: Soort::Sleutels,
            naam: o.naam.clone(),
            code: "wifi".into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte: 0,
            meta: serde_json::json!({ "os": os_str(omg.apparaat.os), "aantal": netwerken.len(), "zonder_wachtwoord": zonder }),
        })
    }
}

pub struct WifiHersteller;

impl Hersteller for WifiHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["wifi"]
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let netwerken: Vec<Netwerk> = serde_json::from_slice(&fs::read(map.join("netwerken.json"))?)?;
        let mut u = Uitkomst::gelukt(&inhoud.id);
        let (mut gezet, mut stond, mut zonder) = (0, 0, 0);
        let uit = h.uitvoerder.clone();
        match h.doel.os {
            Os::Mac => {
                let Some(dev) = mac_wifi_apparaat(uit.as_ref()) else {
                    u.status = Status::Overgeslagen;
                    u.regels.push(t("Dit apparaat heeft geen wifi", "This device has no Wi-Fi"));
                    return Ok(u);
                };
                let bekend = mac_bekende(uit.as_ref(), &dev);
                let mut index = bekend.len();
                for n in &netwerken {
                    if bekend.contains(&n.ssid) {
                        stond += 1;
                        continue;
                    }
                    if n.beveiliging == "zakelijk" || (n.wachtwoord.is_none() && n.beveiliging != "open") {
                        zonder += 1;
                        continue;
                    }
                    let mut opdracht = vec![
                        "/usr/sbin/networksetup".to_string(),
                        "-addpreferredwirelessnetworkatindex".into(),
                        dev.clone(),
                        n.ssid.clone(),
                        index.to_string(),
                        mac_soort(&n.beveiliging).into(),
                    ];
                    if let Some(w) = &n.wachtwoord {
                        opdracht.push(w.clone());
                    }
                    h.beheerder(&inhoud.id, t(&format!("Wifi-netwerk \"{}\" toevoegen", n.ssid), &format!("Add Wi-Fi network \"{}\"", n.ssid)), opdracht);
                    let tegen = format!(
                        "do shell script \"/usr/sbin/networksetup -removepreferredwirelessnetwork {} \" & quoted form of \"{}\" with administrator privileges",
                        dev,
                        n.ssid.replace('\\', "\\\\").replace('"', "\\\"")
                    );
                    h.bij_terugdraaien("osascript", &["-e", &tegen]);
                    index += 1;
                    gezet += 1;
                }
            }
            Os::Windows => {
                let tmp = tijdelijke_map("bestaand")?;
                let bekend: Vec<String> = windows_export(uit.as_ref(), &tmp, false).unwrap_or_default().iter().filter_map(|(_, x)| lees_windows_profiel(x)).map(|n| n.ssid).collect();
                let _ = fs::remove_dir_all(&tmp);
                let profielmap = map.join("profielen");
                fs::create_dir_all(&profielmap)?;
                for (i, n) in netwerken.iter().enumerate() {
                    if bekend.contains(&n.ssid) {
                        stond += 1;
                        continue;
                    }
                    let xml = match (&n.xml, bron_os(&inhoud.meta)) {
                        (Some(b), Os::Windows) => fs::read_to_string(map.join("win").join(b)).unwrap_or_else(|_| windows_profiel(n)),
                        _ => {
                            if n.beveiliging == "zakelijk" || (n.wachtwoord.is_none() && n.beveiliging != "open") {
                                zonder += 1;
                                continue;
                            }
                            windows_profiel(n)
                        }
                    };
                    let pad = profielmap.join(format!("{i}.xml"));
                    fs::write(&pad, xml)?;
                    let bestand = format!("filename={}", pad.display());
                    let r = uit.draai("netsh", &["wlan", "add", "profile", &bestand, "user=current"], None)?;
                    if !r.ok() {
                        u.status = Status::Deels;
                        continue;
                    }
                    let naam = format!("name={}", n.ssid);
                    h.bij_terugdraaien("netsh", &["wlan", "delete", "profile", &naam]);
                    gezet += 1;
                }
                let _ = fs::remove_dir_all(&profielmap);
            }
        }
        u.regels.push(t(&format!("{gezet} wifi-netwerken toegevoegd"), &format!("{gezet} Wi-Fi networks added")));
        if stond > 0 {
            u.regels.push(t(&format!("{stond} kende dit apparaat al"), &format!("{stond} were already known here")));
        }
        if zonder > 0 {
            u.status = Status::Deels;
            u.regels.push(t(
                &format!("{zonder} netwerken zonder bekend wachtwoord; kies ze zelf in de wifi-lijst"),
                &format!("{zonder} networks without a known password; pick them yourself in the Wi-Fi list"),
            ));
        }
        Ok(u)
    }
}
