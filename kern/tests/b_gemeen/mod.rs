//! Gedeelde hulp voor de tests van stroom B: een nagemaakte sleutelhanger achter
//! de `Uitvoerder`, apparaten, en het rondje inpakken en neerzetten.
#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use verhuis_kern::herstel::Herstel;
use verhuis_kern::model::{Apparaat, Onderdeel, OnderdeelInhoud, Os, Uitkomst};
use verhuis_kern::pak::MapInpakker;
use verhuis_kern::platform::{Hersteller, Omgeving, Verzamelaar};
use verhuis_kern::uitvoer::{Uitvoer, Uitvoerder};

pub fn apparaat(os: Os, thuis: &Path) -> Apparaat {
    Apparaat {
        os,
        os_versie: "proef".into(),
        arch: "aarch64".into(),
        naam: "proef".into(),
        gebruiker: "proef".into(),
        thuis: thuis.to_path_buf(),
        verhuis_versie: "1.0.0".into(),
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

fn van_hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// Splitst een regel van `security -i` met aanhalingstekens.
fn woorden(regel: &str) -> Vec<String> {
    let mut uit = vec![];
    let mut huidig = String::new();
    let mut binnen = false;
    let mut iets = false;
    for c in regel.chars() {
        match c {
            '"' => {
                binnen = !binnen;
                iets = true;
            }
            ' ' if !binnen => {
                if iets {
                    uit.push(std::mem::take(&mut huidig));
                    iets = false;
                }
            }
            _ => {
                huidig.push(c);
                iets = true;
            }
        }
    }
    if iets {
        uit.push(huidig);
    }
    uit
}

#[derive(Debug, Clone)]
pub struct NepItem {
    pub account: String,
    pub geheim: Vec<u8>,
    pub apps: Vec<String>,
}

/// Nagemaakt systeem: een sleutelhanger (dienst naar item), antwoorden op andere
/// programma's, en een logboek van alle aanroepen.
#[derive(Default)]
pub struct Nep {
    pub sleutels: Mutex<BTreeMap<String, NepItem>>,
    pub aanroepen: Mutex<Vec<String>>,
    /// (voorvoegsel, stdout) voor andere programma's.
    pub antwoorden: Mutex<Vec<(String, String)>>,
    /// Diensten die bij lezen geweigerd worden (gebruiker klikt Weigeren).
    pub weiger: Mutex<Vec<String>>,
    /// Wifi-profielen die `netsh wlan export profile` neerzet (bestandsnaam, xml).
    pub netsh: Mutex<Vec<(String, String)>>,
}

impl Nep {
    pub fn met_sleutel(self, dienst: &str, account: &str, geheim: &[u8]) -> Nep {
        self.sleutels.lock().unwrap().insert(dienst.into(), NepItem { account: account.into(), geheim: geheim.to_vec(), apps: vec![] });
        self
    }
    pub fn antwoord(&self, voor: &str, uit: &str) {
        self.antwoorden.lock().unwrap().push((voor.into(), uit.into()));
    }
    pub fn regels(&self) -> Vec<String> {
        self.aanroepen.lock().unwrap().clone()
    }
    pub fn sleutel(&self, dienst: &str) -> Option<NepItem> {
        self.sleutels.lock().unwrap().get(dienst).cloned()
    }
}

fn arg_na(args: &[&str], vlag: &str) -> Option<String> {
    args.iter().position(|a| *a == vlag).and_then(|i| args.get(i + 1)).map(|s| s.to_string())
}

impl Uitvoerder for Nep {
    fn draai(&self, prog: &str, args: &[&str], invoer: Option<&[u8]>) -> anyhow::Result<Uitvoer> {
        let mut regel = vec![prog.to_string()];
        regel.extend(args.iter().map(|a| a.to_string()));
        let tekst = regel.join(" ");
        // Geheimen gaan via stdin; die komen niet in het logboek.
        self.aanroepen.lock().unwrap().push(tekst.clone());
        let ok = |s: String| Ok(Uitvoer { code: 0, stdout: s.into_bytes(), stderr: vec![] });
        if prog == "security" {
            match args.first().copied() {
                Some("find-generic-password") | Some("find-internet-password") => {
                    let mut dienst = arg_na(args, "-s").unwrap_or_default();
                    if args[0] == "find-internet-password" {
                        dienst = format!("inet:{dienst}|{}", arg_na(args, "-a").unwrap_or_default());
                    }
                    let sl = self.sleutels.lock().unwrap();
                    let acc = arg_na(args, "-a");
                    let gevonden = sl.iter().find(|(k, i)| {
                        k.split('#').next() == Some(dienst.as_str()) && (k.starts_with("inet:") || acc.as_ref().map(|a| *a == i.account).unwrap_or(true))
                    });
                    let Some((_, item)) = gevonden else {
                        return Ok(Uitvoer { code: 44, stdout: vec![], stderr: b"The specified item could not be found in the keychain.".to_vec() });
                    };
                    if args.contains(&"-g") {
                        if self.weiger.lock().unwrap().contains(&dienst) {
                            return Ok(Uitvoer { code: 128, stdout: vec![], stderr: b"User interaction is not allowed.".to_vec() });
                        }
                        return Ok(Uitvoer { code: 0, stdout: vec![], stderr: format!("keychain: \"x\"\npassword: 0x{}  \"...\"\n", hex(&item.geheim)).into_bytes() });
                    }
                    return ok(String::new());
                }
                Some("-i") => {
                    let invoer = String::from_utf8_lossy(invoer.unwrap_or_default()).into_owned();
                    for r in invoer.lines() {
                        let w = woorden(r);
                        let a: Vec<&str> = w.iter().map(|s| s.as_str()).collect();
                        if a.first() == Some(&"add-internet-password") {
                            let server = arg_na(&a, "-s").unwrap();
                            let account = arg_na(&a, "-a").unwrap_or_default();
                            let geheim = van_hex(&arg_na(&a, "-X").unwrap());
                            let label = arg_na(&a, "-l").unwrap_or_default();
                            self.aanroepen.lock().unwrap().push(format!("(sleutelhanger) inet {server} {account} label={label} r={:?}", arg_na(&a, "-r")));
                            self.sleutels.lock().unwrap().insert(format!("inet:{server}|{account}"), NepItem { account, geheim, apps: vec![] });
                        }
                        if a.first() == Some(&"add-generic-password") {
                            let dienst = arg_na(&a, "-s").unwrap();
                            let account = arg_na(&a, "-a").unwrap_or_default();
                            let geheim = van_hex(&arg_na(&a, "-X").unwrap());
                            let apps: Vec<String> = a.iter().enumerate().filter(|(_, x)| **x == "-T").map(|(i, _)| a[i + 1].to_string()).collect();
                            self.aanroepen.lock().unwrap().push(format!("(sleutelhanger) {dienst} apps={apps:?}"));
                            let label = arg_na(&a, "-l").unwrap_or_default();
                            self.aanroepen.lock().unwrap().push(format!("(sleutelhanger) genp {dienst} {account} label={label}"));
                            self.sleutels.lock().unwrap().insert(dienst, NepItem { account, geheim, apps });
                        }
                    }
                    return ok(String::new());
                }
                Some("delete-generic-password") | Some("delete-internet-password") => {
                    let mut dienst = arg_na(args, "-s").unwrap_or_default();
                    if args[0] == "delete-internet-password" {
                        dienst = format!("inet:{dienst}|{}", arg_na(args, "-a").unwrap_or_default());
                    }
                    self.sleutels.lock().unwrap().remove(&dienst);
                    return ok(String::new());
                }
                Some("dump-keychain") => {
                    let mut s = String::new();
                    for (d, i) in self.sleutels.lock().unwrap().iter() {
                        if let Some(rest) = d.strip_prefix("inet:") {
                            let server = rest.split('|').next().unwrap();
                            s.push_str(&format!(
                                "keychain: \"/proef/login.keychain-db\"\nversion: 256\nclass: \"inet\"\nattributes:\n    0x00000007 <blob>=\"{server}\"\n    \"acct\"<blob>=\"{}\"\n    \"ptcl\"<uint32>=\"htps\"\n    \"srvr\"<blob>=\"{server}\"\n",
                                i.account
                            ));
                            continue;
                        }
                        // Label "SSH: ..." of een ander label: als dienst=label-paar "dienst#label".
                        let (d, label) = d.split_once('#').unwrap_or((d.as_str(), d.as_str()));
                        s.push_str(&format!(
                            "keychain: \"/proef/login.keychain-db\"\nversion: 256\nclass: \"genp\"\nattributes:\n    0x00000007 <blob>=\"{label}\"\n    \"acct\"<blob>=\"{}\"\n    \"svce\"<blob>=\"{d}\"\n",
                            i.account
                        ));
                    }
                    return ok(s);
                }
                _ => {}
            }
        }
        if prog == "netsh" && args.get(1) == Some(&"export") {
            let map = args.iter().find_map(|a| a.strip_prefix("folder=")).unwrap();
            let sleutel = args.contains(&"key=clear");
            for (n, x) in self.netsh.lock().unwrap().iter() {
                // Zonder key=clear laat Windows het wachtwoord weg.
                let x = if sleutel { x.clone() } else { x.replace("<protected>false</protected>", "<protected>true</protected>") };
                std::fs::write(Path::new(map).join(n), x).unwrap();
            }
            return ok(String::new());
        }
        for (voor, uit) in self.antwoorden.lock().unwrap().iter() {
            if tekst.starts_with(voor.as_str()) {
                return ok(uit.clone());
            }
        }
        ok(String::new())
    }
}

pub fn omgeving(os: Os, thuis: &Path, uit: Arc<dyn Uitvoerder>) -> Omgeving {
    Omgeving { apparaat: apparaat(os, thuis), thuis: thuis.to_path_buf(), programmas: thuis.join("Applications"), volledige_schijftoegang: true, uitvoerder: uit, proef: false }
}

pub fn herstel(bron: Os, doel: Os, wortel: &Path, uit: Arc<dyn Uitvoerder>) -> Herstel {
    let thuis = wortel.join("doel");
    std::fs::create_dir_all(&thuis).unwrap();
    Herstel::new(apparaat(doel, &thuis), apparaat(bron, &wortel.join("bron")), thuis.clone(), thuis.join("Applications"), wortel.join("terug"), uit)
}

/// Scan, kies het onderdeel met `id`, pak het in naar `wortel/bundel`.
pub fn pak_in(v: &dyn Verzamelaar, omg: &Omgeving, id: &str, wortel: &Path) -> (Onderdeel, OnderdeelInhoud, PathBuf) {
    let onderdelen = v.scan(omg).unwrap();
    let o = onderdelen.into_iter().find(|o| o.id == id).unwrap_or_else(|| panic!("{id} niet gevonden bij scannen"));
    let inhoud_map = wortel.join("bundel").join(verhuis_kern::bundel::onderdeel_map(&o.id));
    let mut pak = MapInpakker::new(&inhoud_map);
    let inhoud = v.inpakken(&o, &mut pak, omg).unwrap();
    (o, inhoud, inhoud_map)
}

pub fn zet_neer(hs: &dyn Hersteller, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Uitkomst {
    assert!(hs.codes().contains(&inhoud.code.as_str()));
    hs.neerzetten(inhoud, map, h).unwrap()
}
