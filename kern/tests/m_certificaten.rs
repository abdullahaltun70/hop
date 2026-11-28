//! Rondgangstests certificaten met sleutel (`sleutels:certificaten`): Mac en Windows,
//! ook kruislings, met nagemaakte sleutelhanger en certificaatopslag.
//! Echte proeven met zelfgemaakte certificaten: `m_runner.rs` en `.github/workflows/m-proef.yml`.

mod m_gemeen;

use base64::Engine;
use m_gemeen::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status, Toestemming};
use verhuis_kern::platform::browsers::certificaten::*;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::uitvoer::Uitvoer;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn sha(n: u8) -> String {
    format!("{:040X}", n)
}

/// Nagemaakte inhoud van een .p12: sha1, naam en wachtwoord.
fn nep_p12(sha1: &str, naam: &str, pw: &str) -> Vec<u8> {
    format!("NEP|{sha1}|{naam}|{pw}").into_bytes()
}

fn lees_nep_p12(data: &[u8]) -> (String, String, String) {
    let s = String::from_utf8_lossy(data).into_owned();
    let d: Vec<&str> = s.split('|').collect();
    (d[1].into(), d[2].into(), d[3].into())
}

/// Woorden van een `security -i`-regel, met aanhalingstekens.
fn woorden(regel: &str) -> Vec<String> {
    let (mut uit, mut huidig, mut binnen) = (vec![], String::new(), false);
    for c in regel.chars() {
        match c {
            '"' => binnen = !binnen,
            ' ' if !binnen => {
                if !huidig.is_empty() {
                    uit.push(std::mem::take(&mut huidig));
                }
            }
            _ => huidig.push(c),
        }
    }
    if !huidig.is_empty() {
        uit.push(huidig);
    }
    uit
}

/// Sleutelhangers (pad naar lijst van (sha1, naam)) achter `security`.
#[derive(Default)]
struct MacStaat {
    kc: Mutex<BTreeMap<String, Vec<(String, String)>>>,
}

impl MacStaat {
    fn met(self, kc: &str, lijst: &[(&str, &str)]) -> Self {
        self.kc.lock().unwrap().insert(kc.into(), lijst.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect());
        self
    }
    fn in_kc(&self, kc: &str) -> Vec<String> {
        self.kc.lock().unwrap().get(kc).cloned().unwrap_or_default().into_iter().map(|(s, _)| s).collect()
    }
    fn antwoord(&self, a: &Aanroep) -> Uitvoer {
        let mut kcs = self.kc.lock().unwrap();
        match (a.prog.as_str(), a.args.first().map(|s| s.as_str())) {
            ("security", Some("find-identity")) => {
                let kc = a.args.get(1).cloned().unwrap_or_default();
                let lijst = kcs.get(&kc).cloned().unwrap_or_default();
                let mut s = String::from("Policy: X.509 Basic\n  Matching identities\n");
                for (i, (h, n)) in lijst.iter().enumerate() {
                    s.push_str(&format!("  {}) {h} \"{n}\"\n", i + 1));
                }
                s.push_str(&format!("     {} identities found\n\n  Valid identities only\n", lijst.len()));
                for (i, (h, n)) in lijst.iter().enumerate() {
                    s.push_str(&format!("  {}) {h} \"{n}\"\n", i + 1));
                }
                ok(&s)
            }
            ("security", Some("-i")) => {
                for regel in a.invoer.clone().unwrap_or_default().lines() {
                    let w = woorden(regel);
                    assert_eq!(w[0], "import");
                    let opt = |k: &str| w.iter().position(|x| x == k).map(|i| w[i + 1].clone());
                    let (h, n, pw) = lees_nep_p12(&fs::read(&w[1]).unwrap());
                    assert!(w.iter().any(|x| x == "/usr/bin/codesign"), "codesign mag de sleutel gebruiken");
                    if opt("-P").as_deref() == Some(pw.as_str()) {
                        kcs.entry(opt("-k").unwrap_or_default()).or_default().push((h, n));
                    }
                }
                ok("")
            }
            ("security", Some("delete-identity")) => {
                let kc = a.args.get(3).cloned().unwrap_or_default();
                kcs.entry(kc).or_default().retain(|(h, _)| *h != a.args[2]);
                ok("")
            }
            _ => ok(""),
        }
    }
}

struct NepExport {
    namen: BTreeMap<String, String>,
    weiger: Vec<String>,
    gevraagd: Mutex<Vec<String>>,
}

impl MacExport for NepExport {
    fn exporteer(&self, _kc: Option<&Path>, sha1: &str, wachtwoord: &str) -> anyhow::Result<Vec<u8>> {
        self.gevraagd.lock().unwrap().push(sha1.into());
        if self.weiger.iter().any(|w| w == sha1) {
            anyhow::bail!("geweigerd");
        }
        Ok(nep_p12(sha1, &self.namen[sha1], wachtwoord))
    }
}

fn mac_bron(kc: &str) -> (Arc<MacStaat>, Arc<NepExport>) {
    let lijst = [
        (sha(1).as_str().to_owned(), "Developer ID Application: Proef (TEAM123456)"),
        (sha(2), "com.apple.idms.appleid.prd.0011aabb"),
        (sha(3), "12345678-aaaa-bbbb-cccc-1234567890ab"),
        (sha(4), "Proef VPN"),
        (sha(5), "MS-Organization-Access"),
    ];
    let staat = MacStaat::default().met(kc, &lijst.iter().map(|(a, b)| (a.as_str(), *b)).collect::<Vec<_>>());
    let namen = lijst.iter().map(|(a, b)| (a.clone(), b.to_string())).collect();
    (Arc::new(staat), Arc::new(NepExport { namen, weiger: vec![], gevraagd: Mutex::new(vec![]) }))
}

fn nep(staat: &Arc<MacStaat>) -> Arc<Nep> {
    let s = staat.clone();
    Arc::new(Nep::new(move |a| s.antwoord(a)))
}

#[test]
fn lees_find_identity_en_filter() {
    let tekst = format!(
        "Policy: X.509 Basic\n  Matching identities\n  1) {} \"Apple Development: Proef (ABCDE12345)\"\n  2) {} \"Zelf \\\"getekend\\\"\" (CSSMERR_TP_NOT_TRUSTED)\n  3) {} \"Oud\" (CSSMERR_TP_CERT_EXPIRED)\n     3 identities found\n\n  Valid identities only\n  1) {} \"Apple Development: Proef (ABCDE12345)\"\n     1 valid identities found\n",
        sha(1),
        sha(2),
        sha(3),
        sha(1)
    );
    let l = lees_find_identity(&tekst);
    assert_eq!(l.len(), 3);
    assert_eq!(l[0].naam, "Apple Development: Proef (ABCDE12345)");
    assert!(!l[0].verlopen && l[2].verlopen);
    assert!(is_eigen("Apple Distribution: Proef (ABCDE12345)"));
    assert!(!is_eigen("com.apple.idms.appleid.prd.12"));
    assert!(!is_eigen("12345678-aaaa-bbbb-cccc-1234567890ab"));
    assert!(!is_eigen("MS-Organization-Access"));
}

#[test]
fn mac_naar_mac() {
    let t = tempfile::tempdir().unwrap();
    let bron_kc = t.path().join("bron.keychain-db");
    let doel_kc = t.path().join("doel.keychain-db");
    let (bron, export) = mac_bron(&bron_kc.to_string_lossy());
    let bron_uit = nep(&bron);
    let v = CertificatenVerzamelaar { sleutelhanger: Some(bron_kc.clone()), export: export.clone() };
    let omg = omgeving(Os::Mac, &t.path().join("bron"), bron_uit.clone());
    let (o, inhoud, map) = pak_in(&v, &omg, ID, t.path());
    assert_eq!(o.aantal, Some(2), "zonder Apple, apparaat en Microsoft-werkplek");
    assert_eq!(o.vraagt, vec![Toestemming::Sleutelhanger { aantal: 2 }]);
    assert!(o.standaard_aan);
    assert_eq!(o.naar_windows, Dekking::Volledig);
    assert!(o.uitleg.as_ref().unwrap().nl.contains("Je Mac kan per certificaat om je wachtwoord vragen"));
    assert_eq!(*export.gevraagd.lock().unwrap(), vec![sha(1), sha(4)]);
    let json = fs::read_to_string(map.join("certificaten.json")).unwrap();
    assert!(map.join(format!("{}.p12", sha(1))).is_file());
    let bewaard: Vec<Bewaard> = serde_json::from_str(&json).unwrap();
    assert_eq!(bewaard.len(), 2);
    assert!(bewaard[0].wachtwoord.len() >= 32 && bewaard[0].wachtwoord != bewaard[1].wachtwoord, "willekeurig wachtwoord per certificaat");

    // Doel: Proef VPN stond er al.
    let doel = Arc::new(MacStaat::default().met(&doel_kc.to_string_lossy(), &[(&sha(4), "Proef VPN")]));
    let doel_uit = nep(&doel);
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel_uit.clone());
    let u = zet_neer(&CertificatenHersteller { sleutelhanger: Some(doel_kc.clone()) }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(doel.in_kc(&doel_kc.to_string_lossy()), vec![sha(4), sha(1)]);
    assert!(u.regels[0].nl.contains("1 certificaten gezet"));
    assert!(u.regels.iter().any(|r| r.nl.contains("Altijd toestaan")));
    assert!(u.regels.iter().any(|r| r.nl.contains("1 stonden er al")));
    geen_streepjes(&alle_teksten(&u));
    // Het wachtwoord staat nooit in een opdrachtregel, alleen op stdin.
    for a in doel_uit.lijst().iter().chain(bron_uit.lijst().iter()) {
        for b in &bewaard {
            assert!(!a.regel().contains(&b.wachtwoord), "wachtwoord in opdrachtregel: {}", a.regel());
        }
    }
    assert!(doel_uit.lijst().iter().any(|a| a.prog == "security" && a.args == ["-i"] && a.invoer.as_deref().is_some_and(|i| i.contains(&bewaard[0].wachtwoord))));
    // Terugdraaien haalt alleen weg wat Hop zette.
    assert!(terugdraaien(&h.terugmap, doel_uit.as_ref()).unwrap().is_empty());
    assert_eq!(doel.in_kc(&doel_kc.to_string_lossy()), vec![sha(4)]);
}

#[test]
fn mac_geweigerd_en_veel_vragen() {
    let t = tempfile::tempdir().unwrap();
    let kc = t.path().join("bron.keychain-db");
    let ks = kc.to_string_lossy().into_owned();
    let lijst: Vec<(String, String)> = (1..=7).map(|i| (sha(i), format!("Klant {i}"))).collect();
    let staat = Arc::new(MacStaat::default().met(&ks, &lijst.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect::<Vec<_>>()));
    let export = Arc::new(NepExport { namen: lijst.iter().cloned().collect(), weiger: vec![sha(2)], gevraagd: Mutex::new(vec![]) });
    let v = CertificatenVerzamelaar { sleutelhanger: Some(kc.clone()), export };
    let omg = omgeving(Os::Mac, &t.path().join("bron"), nep(&staat));
    let (o, inhoud, map) = pak_in(&v, &omg, ID, t.path());
    assert!(!o.standaard_aan, "zeven vragen is te veel om standaard aan te staan");
    assert!(o.uitleg.unwrap().nl.contains("Staat uit"));
    let doel_kc = t.path().join("doel.keychain-db");
    let doel = Arc::new(MacStaat::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), nep(&doel));
    let u = zet_neer(&CertificatenHersteller { sleutelhanger: Some(doel_kc.clone()) }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels);
    assert_eq!(doel.in_kc(&doel_kc.to_string_lossy()).len(), 6);
    assert!(u.regels.iter().any(|r| r.nl.contains("niet gelezen") && r.nl.contains("Klant 2")));
}

/// Certificaatopslag van Windows achter PowerShell.
#[derive(Default)]
struct WinStaat {
    /// (sha1, naam, exporteerbaar, aanbieder)
    winkel: Mutex<Vec<(String, String, bool, String)>>,
}

fn ps_waarde(script: &str, na: &str) -> String {
    let i = script.find(na).unwrap() + na.len();
    let rest = &script[i..];
    let rest = rest.strip_prefix('\'').unwrap();
    let mut uit = String::new();
    let mut it = rest.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\'' {
            if it.peek() == Some(&'\'') {
                it.next();
                uit.push('\'');
                continue;
            }
            break;
        }
        uit.push(c);
    }
    uit
}

impl WinStaat {
    fn antwoord(&self, a: &Aanroep) -> Uitvoer {
        assert_eq!(a.prog, "powershell");
        let s = a.script().expect("script via -EncodedCommand");
        let mut w = self.winkel.lock().unwrap();
        if s.contains("HasPrivateKey) { continue }") {
            let l: Vec<serde_json::Value> = w.iter().map(|(h, n, e, p)| serde_json::json!({"sha1": h, "naam": n, "verlopen": false, "exporteerbaar": e, "aanbieder": p})).collect();
            return ok(&format!("\u{feff}{}", serde_json::to_string(&l).unwrap()));
        }
        if s.contains("X509ContentType]::Pkcs12") {
            let h = ps_waarde(&s, "'Cert:\\CurrentUser\\My\\' + ");
            let (_, n, e, _) = w.iter().find(|x| x.0 == h).unwrap().clone();
            assert!(e, "niet-exporteerbaar wordt niet geprobeerd");
            return ok(&serde_json::json!({"wachtwoord": "pw-van-windows", "p12": B64.encode(nep_p12(&h, &n, "pw-van-windows"))}).to_string());
        }
        if s.contains("Import-PfxCertificate") {
            let map = PathBuf::from(ps_waarde(&s, "$map = "));
            let l: Vec<Bewaard> = serde_json::from_slice(&fs::read(map.join("certificaten.json")).unwrap()).unwrap();
            let mut uit = vec![];
            for b in l {
                if w.iter().any(|x| x.0 == b.sha1) {
                    uit.push(serde_json::json!({"sha1": b.sha1, "uitkomst": "stond"}));
                    continue;
                }
                let (h, n, pw) = lees_nep_p12(&fs::read(map.join(&b.bestand)).unwrap());
                let u = if pw == b.wachtwoord {
                    w.push((h, n, true, "Microsoft Software Key Storage Provider".into()));
                    "gezet"
                } else {
                    "mislukt"
                };
                uit.push(serde_json::json!({"sha1": b.sha1, "uitkomst": u}));
            }
            // Eén regel: PowerShell 5.1 geeft dan een object, geen lijst.
            let tekst = if uit.len() == 1 { uit[0].to_string() } else { serde_json::to_string(&uit).unwrap() };
            return ok(&tekst);
        }
        if s.contains("Remove-Item") {
            let h = ps_waarde(&s, "'Cert:\\CurrentUser\\My\\' + ");
            w.retain(|x| x.0 != h);
            return ok("");
        }
        panic!("onbekend script: {s}");
    }
}

fn nep_win(staat: &Arc<WinStaat>) -> Arc<Nep> {
    let s = staat.clone();
    Arc::new(Nep::new(move |a| s.antwoord(a)))
}

#[test]
fn mac_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let kc = t.path().join("bron.keychain-db");
    let (bron, export) = mac_bron(&kc.to_string_lossy());
    let v = CertificatenVerzamelaar { sleutelhanger: Some(kc.clone()), export };
    let omg = omgeving(Os::Mac, &t.path().join("bron"), nep(&bron));
    let (_, inhoud, map) = pak_in(&v, &omg, ID, t.path());
    let doel = Arc::new(WinStaat::default());
    let uit = nep_win(&doel);
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), uit.clone());
    let u = zet_neer(&CertificatenHersteller { sleutelhanger: None }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert_eq!(doel.winkel.lock().unwrap().len(), 2);
    assert!(!u.regels.iter().any(|r| r.nl.contains("Altijd toestaan")), "dat is iets van de Mac");
    for a in uit.lijst() {
        let s = a.script().unwrap();
        assert!(!s.contains("NEP|") && !s.contains("pw-"), "geen geheim in het script");
    }
    assert!(terugdraaien(&h.terugmap, uit.as_ref()).unwrap().is_empty());
    assert!(doel.winkel.lock().unwrap().is_empty());
}

#[test]
fn windows_naar_mac_en_windows_met_chip() {
    let t = tempfile::tempdir().unwrap();
    let bron = Arc::new(WinStaat::default());
    bron.winkel.lock().unwrap().extend([
        (sha(1), "Proef S/MIME".to_string(), true, "Microsoft Software Key Storage Provider".to_string()),
        (sha(2), "Werkplek".to_string(), false, "Microsoft Platform Crypto Provider".to_string()),
        (sha(3), "MS-Organization-Access".to_string(), false, String::new()),
    ]);
    let v = CertificatenVerzamelaar { sleutelhanger: None, export: Arc::new(EchtMacExport) };
    let omg = omgeving(Os::Windows, &t.path().join("bron"), nep_win(&bron));
    let (o, inhoud, map) = pak_in(&v, &omg, ID, t.path());
    assert_eq!(o.aantal, Some(1));
    assert!(o.vraagt.is_empty(), "Windows vraagt niets bij exporteren");
    assert!(matches!(&o.naar_mac, Dekking::Deels(d) if d.nl.contains("beveiligingschip")));
    assert!(o.uitleg.as_ref().unwrap().nl.contains("1 certificaten kunnen niet mee"));

    // Naar de Mac.
    let doel_kc = t.path().join("doel.keychain-db");
    let doel = Arc::new(MacStaat::default());
    let mut h = herstel(Os::Windows, Os::Mac, t.path(), nep(&doel));
    let u = zet_neer(&CertificatenHersteller { sleutelhanger: Some(doel_kc.clone()) }, &inhoud, &map, &mut h);
    assert_eq!(u.status, Status::Deels, "één zat vast in de chip");
    assert_eq!(doel.in_kc(&doel_kc.to_string_lossy()), vec![sha(1)]);
    assert!(u.handmatig[0].tekst.nl.contains("\"Werkplek\"") && u.handmatig[0].tekst.nl.contains("ook niet met Hop"));
    geen_streepjes(&alle_teksten(&u));

    // Naar een andere Windows.
    let t2 = tempfile::tempdir().unwrap();
    let doel_w = Arc::new(WinStaat::default());
    let mut h2 = herstel(Os::Windows, Os::Windows, t2.path(), nep_win(&doel_w));
    let u2 = zet_neer(&CertificatenHersteller { sleutelhanger: None }, &inhoud, &map, &mut h2);
    assert_eq!(doel_w.winkel.lock().unwrap().len(), 1, "{u2:?}");
    let terug = fs::read_to_string(h2.terugmap.join("terug.json")).unwrap();
    assert!(terug.contains("powershell") && terug.contains("-EncodedCommand"));
}

#[test]
fn niets_eigens_geen_onderdeel() {
    let t = tempfile::tempdir().unwrap();
    let kc = t.path().join("k");
    let staat = Arc::new(MacStaat::default().met(&kc.to_string_lossy(), &[(&sha(9), "com.apple.idms.appleid.prd.1")]));
    let v = CertificatenVerzamelaar { sleutelhanger: Some(kc), export: Arc::new(EchtMacExport) };
    assert!(v.scan(&omgeving(Os::Mac, t.path(), nep(&staat))).unwrap().is_empty());
    // Geen inlogsleutelhanger in de thuismap: niets doen, ook geen security aanroepen.
    let leeg = Arc::new(Nep::new(|_| ok("")));
    let v2 = CertificatenVerzamelaar { sleutelhanger: None, export: Arc::new(EchtMacExport) };
    assert!(v2.scan(&omgeving(Os::Mac, t.path(), leeg.clone())).unwrap().is_empty());
    assert!(leeg.lijst().is_empty());
}
