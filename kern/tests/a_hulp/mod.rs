//! Gedeelde hulp voor de tests van stroom A: nepcatalogus, nepnetwerk en een
//! uitvoerder die opneemt en een paar systeemprogramma's nadoet (hdiutil, ditto, winget export).
#![allow(dead_code)]

use anyhow::Result;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use verhuis_kern::catalogus::{CatalogusApp, MacBron, WinBron};
use verhuis_kern::herstel::{kopieer_recursief, Herstel};
use verhuis_kern::model::{Apparaat, Onderdeel, OnderdeelInhoud, Os, Uitkomst};
use verhuis_kern::pak::MapInpakker;
use verhuis_kern::platform::apps::{Catalogus, Diensten, Netwerk};
use verhuis_kern::platform::{Hersteller, Omgeving, Verzamelaar};
use verhuis_kern::uitvoer::{Uitvoer, Uitvoerder};

pub fn apparaat(os: Os, thuis: &Path, arch: &str) -> Apparaat {
    Apparaat {
        os,
        os_versie: if os == Os::Mac { "27.2".into() } else { "10.0.26100".into() },
        arch: arch.into(),
        naam: "proef".into(),
        gebruiker: "proef".into(),
        thuis: thuis.to_path_buf(),
        verhuis_versie: "1.0.0".into(),
    }
}

// ── catalogus ──

#[derive(Default)]
pub struct NepCatalogus {
    pub apps: Vec<CatalogusApp>,
}

impl NepCatalogus {
    pub fn met(apps: Vec<CatalogusApp>) -> Arc<NepCatalogus> {
        Arc::new(NepCatalogus { apps })
    }
}

pub fn cat_app(sleutel: &str, naam: &str, cask: Option<&str>, mas: Option<u64>, bundel: &[&str], app: &[&str], winget: Option<&str>) -> CatalogusApp {
    CatalogusApp {
        sleutel: sleutel.into(),
        naam: naam.into(),
        homepage: Some(format!("https://{sleutel}.example")),
        mac: Some(MacBron {
            cask: cask.map(String::from),
            mas,
            apps: app.iter().map(|s| s.to_string()).collect(),
            bundel_ids: bundel.iter().map(|s| s.to_string()).collect(),
        }),
        windows: winget.map(|w| WinBron { winget: Some(w.into()), msstore: None, namen: vec![naam.into()] }),
    }
}

impl Catalogus for NepCatalogus {
    fn zoek_mac(&self, bundel_id: Option<&str>, app_bestand: &str) -> Option<CatalogusApp> {
        self.apps
            .iter()
            .find(|a| {
                a.mac.as_ref().is_some_and(|m| {
                    bundel_id.is_some_and(|b| m.bundel_ids.iter().any(|x| x == b)) || m.apps.iter().any(|x| x == app_bestand)
                })
            })
            .cloned()
    }
    fn zoek_windows(&self, winget_id: Option<&str>, naam: &str) -> Option<CatalogusApp> {
        self.apps
            .iter()
            .find(|a| {
                a.windows.as_ref().is_some_and(|w| {
                    winget_id.is_some_and(|i| w.winget.as_deref() == Some(i)) || w.namen.iter().any(|n| n.eq_ignore_ascii_case(naam))
                })
            })
            .cloned()
    }
    fn op_sleutel(&self, sleutel: &str) -> Option<CatalogusApp> {
        self.apps.iter().find(|a| a.sleutel == sleutel).cloned()
    }
}

// ── netwerk ──

#[derive(Default)]
pub struct NepNet {
    /// (deel van het adres, antwoord)
    pub teksten: Vec<(String, String)>,
    pub downloads: HashMap<String, Vec<u8>>,
    pub opgehaald: Mutex<Vec<String>>,
}

impl Netwerk for NepNet {
    fn tekst(&self, url: &str) -> Result<String> {
        self.opgehaald.lock().unwrap().push(url.into());
        self.teksten
            .iter()
            .find(|(k, _)| url.contains(k.as_str()))
            .map(|(_, v)| v.clone())
            .ok_or_else(|| anyhow::anyhow!("404 {url}"))
    }
    fn download(&self, url: &str, doel: &Path, voortgang: &dyn Fn(u64, u64)) -> Result<()> {
        self.opgehaald.lock().unwrap().push(url.into());
        let data = self.downloads.get(url).ok_or_else(|| anyhow::anyhow!("404 {url}"))?;
        fs::write(doel, data)?;
        voortgang(data.len() as u64, data.len() as u64);
        Ok(())
    }
}

// ── uitvoerder ──

/// Neemt op, geeft vaste antwoorden, en doet hdiutil attach, ditto en winget export na.
#[derive(Default)]
pub struct Nep {
    pub aanroepen: Mutex<Vec<String>>,
    pub antwoorden: Mutex<Vec<(String, Uitvoer)>>,
    /// Wat er in een gekoppelde dmg of uitgepakte zip staat: (relatief pad, inhoud).
    pub inhoud: Mutex<Vec<(String, String)>>,
    pub winget_export: Mutex<Option<String>>,
}

impl Nep {
    pub fn antwoord(&self, voor: &str, stdout: &str) {
        self.antwoorden.lock().unwrap().push((voor.into(), Uitvoer { code: 0, stdout: stdout.as_bytes().to_vec(), stderr: vec![] }));
    }
    pub fn code(&self, voor: &str, code: i32) {
        self.antwoorden.lock().unwrap().push((voor.into(), Uitvoer { code, stdout: vec![], stderr: b"nee".to_vec() }));
    }
    pub fn regels(&self) -> Vec<String> {
        self.aanroepen.lock().unwrap().clone()
    }
    pub fn heeft(&self, voor: &str) -> bool {
        self.regels().iter().any(|r| r.starts_with(voor))
    }
    fn maak_inhoud(&self, wortel: &Path) {
        for (rel, data) in self.inhoud.lock().unwrap().iter() {
            let p = wortel.join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, data).unwrap();
        }
    }
}

impl Uitvoerder for Nep {
    fn draai(&self, prog: &str, args: &[&str], _invoer: Option<&[u8]>) -> Result<Uitvoer> {
        let regel = std::iter::once(prog).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
        self.aanroepen.lock().unwrap().push(regel.clone());
        match (prog, args) {
            ("hdiutil", [a, ..]) if *a == "attach" => {
                let i = args.iter().position(|x| *x == "-mountpoint").unwrap();
                self.maak_inhoud(Path::new(args[i + 1]));
            }
            ("ditto", ["-x", "-k", _, doel]) => self.maak_inhoud(Path::new(doel)),
            ("ditto", [bron, doel]) => kopieer_recursief(Path::new(bron), Path::new(doel))?,
            ("winget", [e, "-o", f, ..]) if *e == "export" => {
                if let Some(s) = self.winget_export.lock().unwrap().as_ref() {
                    fs::write(f, s)?;
                }
            }
            _ => {}
        }
        for (voor, antw) in self.antwoorden.lock().unwrap().iter() {
            if regel.starts_with(voor.as_str()) {
                return Ok(antw.clone());
            }
        }
        Ok(Uitvoer::default())
    }
}

// ── nagemaakte bestanden ──

pub fn schrijf(p: &Path, data: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, data).unwrap();
}

/// Mach-O-kop voor één architectuur (arm64 of x86_64).
pub fn macho(arch: &str) -> Vec<u8> {
    let cpu: u32 = if arch == "arm64" { 0x0100_000C } else { 0x0100_0007 };
    let mut v = vec![0xCF, 0xFA, 0xED, 0xFE];
    v.extend(cpu.to_le_bytes());
    v.extend([0u8; 56]);
    v
}

/// Een app-bundel met Info.plist en uitvoerbaar bestand.
pub fn maak_app(map: &Path, bestand: &str, bundel_id: &str, versie: &str, arch: &str, app_store: bool) -> PathBuf {
    let app = map.join(bestand);
    let exe = bestand.trim_end_matches(".app");
    schrijf(
        &app.join("Contents/Info.plist"),
        &format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{bundel_id}</string>
<key>CFBundleName</key><string>{exe}</string>
<key>CFBundleShortVersionString</key><string>{versie}</string>
<key>CFBundleExecutable</key><string>{exe}</string>
</dict></plist>"#
        ),
    );
    let exe_pad = app.join("Contents/MacOS").join(exe);
    fs::create_dir_all(exe_pad.parent().unwrap()).unwrap();
    fs::write(&exe_pad, macho(arch)).unwrap();
    schrijf(&app.join("Contents/Resources/Caches/hoort-bij-de-app.txt"), "blijft");
    if app_store {
        schrijf(&app.join("Contents/_MASReceipt/receipt"), "bon");
    }
    app
}

/// Een bestand dat eruitziet als een dmg ("koly" in de laatste 512 bytes).
pub fn nep_dmg() -> Vec<u8> {
    let mut v = b"dit is geen echte schijfkopie".repeat(40);
    let mut staart = vec![0u8; 512];
    staart[..4].copy_from_slice(b"koly");
    v.extend(staart);
    v
}

pub fn sha256(data: &[u8]) -> String {
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(data))
}

// ── rondgang ──

pub struct Proef {
    pub _tmp: tempfile::TempDir,
    pub wortel: PathBuf,
}

impl Proef {
    pub fn new() -> Proef {
        let tmp = tempfile::tempdir().unwrap();
        let wortel = tmp.path().to_path_buf();
        Proef { _tmp: tmp, wortel }
    }
    pub fn pad(&self, rel: &str) -> PathBuf {
        self.wortel.join(rel)
    }
}

pub fn omgeving(os: Os, thuis: &Path, programmas: &Path, uit: Arc<dyn Uitvoerder>, fda: bool) -> Omgeving {
    Omgeving {
        apparaat: apparaat(os, thuis, "aarch64"),
        thuis: thuis.to_path_buf(),
        programmas: programmas.to_path_buf(),
        volledige_schijftoegang: fda,
        uitvoerder: uit,
        proef: true,
    }
}

pub fn vind<'a>(lijst: &'a [Onderdeel], id: &str) -> &'a Onderdeel {
    lijst.iter().find(|o| o.id == id).unwrap_or_else(|| panic!("{id} niet gevonden in {:?}", lijst.iter().map(|o| &o.id).collect::<Vec<_>>()))
}

/// Inpakken met MapInpakker naar `<bundel>/onderdelen/<veilige id>`.
pub fn inpakken(v: &dyn Verzamelaar, o: &Onderdeel, omg: &Omgeving, bundel: &Path) -> OnderdeelInhoud {
    let inhoud_map = bundel.join(verhuis_kern::bundel::onderdeel_map(&o.id));
    let mut pak = MapInpakker::new(&inhoud_map);
    let inh = v.inpakken(o, &mut pak, omg).unwrap();
    assert_eq!(inh.map, verhuis_kern::bundel::onderdeel_map(&o.id));
    // Zoals de ontvanger: via het manifest (json) heen en terug.
    let json = serde_json::to_string(&inh).unwrap();
    serde_json::from_str(&json).unwrap()
}

pub fn herstel(doel: Apparaat, bron: Apparaat, p: &Proef, uit: Arc<dyn Uitvoerder>) -> Herstel {
    Herstel::new(doel.clone(), bron, doel.thuis.clone(), p.pad("doel/Applications"), p.pad("terug"), uit)
}

pub fn zet_neer(hs: &dyn Hersteller, inh: &OnderdeelInhoud, bundel: &Path, h: &mut Herstel) -> Uitkomst {
    assert!(hs.codes().contains(&inh.code.as_str()), "code {} hoort niet bij deze hersteller", inh.code);
    hs.neerzetten(inh, &bundel.join(&inh.map), h).unwrap()
}

pub fn diensten(cat: Arc<dyn Catalogus>, net: Arc<dyn Netwerk>) -> Diensten {
    Diensten { catalogus: cat, net, mas_paden: vec![] }
}
