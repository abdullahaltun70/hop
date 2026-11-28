//! Gedeelde testhulp van stroom K: nep-verzamelaars, nep-herstellers, proef-uitvoerder.
#![allow(dead_code)]

use anyhow::{bail, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use verhuis_kern::bundel::onderdeel_map;
use verhuis_kern::herstel::Herstel;
use verhuis_kern::model::*;
use verhuis_kern::pak::{standaard_filter, Inpakker};
use verhuis_kern::platform::{Hersteller, Omgeving, Verzamelaar};
use verhuis_kern::uitvoer::{Opname, Uitvoer, Uitvoerder};

pub fn apparaat(naam: &str, thuis: &Path) -> Apparaat {
    Apparaat {
        os: Os::Mac,
        os_versie: "27.2".into(),
        arch: "aarch64".into(),
        naam: naam.into(),
        gebruiker: "proef".into(),
        thuis: thuis.to_path_buf(),
        verhuis_versie: "1.0.0".into(),
    }
}

pub fn omgeving(thuis: &Path) -> Omgeving {
    Omgeving {
        apparaat: apparaat("Oude Mac", thuis),
        thuis: thuis.to_path_buf(),
        programmas: thuis.join("Applications"),
        volledige_schijftoegang: true,
        uitvoerder: Arc::new(Opname::default()),
        proef: true,
    }
}

pub fn onderdeel(id: &str, soort: Soort, grootte: u64) -> Onderdeel {
    Onderdeel {
        id: id.into(),
        soort,
        naam: Tekst::new(format!("Proef {id}"), format!("Test {id}")),
        uitleg: None,
        grootte,
        aantal: None,
        standaard_aan: true,
        hoort_bij: None,
        naar_mac: Dekking::Volledig,
        naar_windows: Dekking::Volledig,
        icoon: None,
        vraagt: vec![],
        sluit_eerst: vec![],
        meta: serde_json::Value::Null,
    }
}

/// Maakt in `map` een paar bestanden, samen ongeveer `mb` MiB.
pub fn maak_bestanden(map: &Path, aantal: usize, grootte: usize) {
    fs::create_dir_all(map.join("sub")).unwrap();
    for i in 0..aantal {
        let data: Vec<u8> = (0..grootte).map(|j| ((i * 7 + j * 13) % 251) as u8).collect();
        let p = if i % 2 == 0 { map.join(format!("bestand-{i}.bin")) } else { map.join("sub").join(format!("bestand-{i}.bin")) };
        fs::write(p, data).unwrap();
    }
    fs::write(map.join("notitie.txt"), "hallo van het oude apparaat").unwrap();
}

/// Verzamelaar met vijf soorten onderdelen:
/// - `bestanden:proef` (code `nep.map`): de map `<thuis>/Proef`;
/// - `systeem:proef` (code `nep.beheer`): vraagt een beheerdersstap;
/// - `app:proef` (code `nep.map`, soort Apps): een klein bestand;
/// - `dev:kapot`: inpakken faalt;
/// - `dev:paniek`: inpakken raakt in paniek.
pub struct NepVerzamelaar;

impl Verzamelaar for NepVerzamelaar {
    fn naam(&self) -> &'static str {
        "nep"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let mut grootte = 0;
        for e in walkdir::WalkDir::new(omg.thuis.join("Proef")).into_iter().flatten() {
            grootte += e.metadata().map(|m| if m.is_file() { m.len() } else { 0 }).unwrap_or(0);
        }
        Ok(vec![
            onderdeel("bestanden:proef", Soort::Bestanden, grootte),
            onderdeel("systeem:proef", Soort::Systeem, 10),
            onderdeel("app:proef", Soort::Apps, 5),
            onderdeel("dev:kapot", Soort::Ontwikkelaar, 1),
            onderdeel("dev:paniek", Soort::Ontwikkelaar, 1),
        ])
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let code = match o.id.as_str() {
            "bestanden:proef" => {
                pak.map("inhoud", &omg.thuis.join("Proef"), &standaard_filter)?;
                "nep.map"
            }
            "systeem:proef" => {
                pak.gegevens("instelling.json", br#"{"donker": true}"#)?;
                "nep.beheer"
            }
            "app:proef" => {
                pak.gegevens("inhoud/app.txt", b"app")?;
                "nep.map"
            }
            "dev:kapot" => bail!("dit onderdeel faalt expres"),
            "dev:paniek" => panic!("expres in paniek"),
            _ => bail!("onbekend"),
        };
        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: o.soort,
            naam: o.naam.clone(),
            code: code.into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte: o.grootte,
            meta: serde_json::Value::Null,
        })
    }
}

/// Faalt al bij het scannen.
pub struct KapotteVerzamelaar;

impl Verzamelaar for KapotteVerzamelaar {
    fn naam(&self) -> &'static str {
        "kapot"
    }
    fn scan(&self, _: &Omgeving) -> Result<Vec<Onderdeel>> {
        bail!("scannen faalt expres")
    }
    fn inpakken(&self, _: &Onderdeel, _: &mut dyn Inpakker, _: &Omgeving) -> Result<OnderdeelInhoud> {
        bail!("nooit")
    }
}

/// Hersteller voor de nep-codes. Schrijft ook de volgorde naar `<thuis>/volgorde.txt`.
pub struct NepHersteller;

impl Hersteller for NepHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["nep.map", "nep.beheer"]
    }

    fn sluit_eerst(&self, inhoud: &OnderdeelInhoud) -> Vec<String> {
        if inhoud.code == "nep.beheer" {
            vec!["Systeeminstellingen".into()]
        } else {
            vec![]
        }
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let volgorde = h.thuis.join("volgorde.txt");
        let mut v = fs::read_to_string(&volgorde).unwrap_or_default();
        v.push_str(&inhoud.id);
        v.push('\n');
        fs::write(&volgorde, v)?;
        let mut u = Uitkomst::gelukt(&inhoud.id);
        match inhoud.code.as_str() {
            "nep.map" => {
                let (gezet, _) = h.voeg_samen(&map.join("inhoud"), &h.thuis.join("Documenten"))?;
                u.regels.push(Tekst::new(format!("{gezet} bestanden"), format!("{gezet} files")));
            }
            "nep.beheer" => {
                let doel = h.thuis.join("beheer-gedaan");
                h.beheerder(&inhoud.id, Tekst::new("Proefstap", "Test step"), vec!["/usr/bin/touch".into(), doel.to_string_lossy().into()]);
                h.beheerder(&inhoud.id, Tekst::new("Stap die faalt", "Failing step"), vec!["/usr/bin/false".into()]);
                h.na(&["echo", "na"]);
                h.na(&["echo", "na"]);
                h.bij_terugdraaien("echo", &["terug"]);
                u.handmatig.push(Stap {
                    tekst: Tekst::new("Kies een achtergrond", "Pick a wallpaper"),
                    open: Some("x-apple.systempreferences:".into()),
                    knop: Some(Tekst::new("Open", "Open")),
                });
            }
            _ => bail!("onbekende code"),
        }
        Ok(u)
    }
}

/// Hersteller die faalt, en een die in paniek raakt.
pub struct SlechteHersteller;

impl Hersteller for SlechteHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["nep.faal", "nep.paniek"]
    }
    fn neerzetten(&self, inhoud: &OnderdeelInhoud, _: &Path, _: &mut Herstel) -> Result<Uitkomst> {
        if inhoud.code == "nep.paniek" {
            panic!("hersteller expres in paniek");
        }
        bail!("hersteller faalt expres")
    }
}

/// Neemt alles op zoals `Opname`, maar draait de beheerdersvraag van de Mac echt,
/// zonder beheerder: het shellscript uit `osascript ... do shell script` gaat via `/bin/sh`.
#[derive(Default)]
pub struct Proef {
    pub opname: Opname,
    /// Doe alsof de gebruiker "Annuleer" kiest.
    pub weiger: bool,
}

impl Uitvoerder for Proef {
    fn draai(&self, prog: &str, args: &[&str], invoer: Option<&[u8]>) -> Result<Uitvoer> {
        let u = self.opname.draai(prog, args, invoer)?;
        if prog == "osascript" {
            if self.weiger {
                return Ok(Uitvoer { code: 1, stdout: vec![], stderr: b"execution error: User canceled. (-128)".to_vec() });
            }
            let regel = args.join(" ");
            if let Some(begin) = regel.find("/bin/sh '") {
                let rest = &regel[begin + 9..];
                if let Some(eind) = rest.find('\'') {
                    let script = PathBuf::from(&rest[..eind]);
                    let s = std::process::Command::new("/bin/sh").arg(&script).status()?;
                    return Ok(Uitvoer { code: s.code().unwrap_or(1), ..Default::default() });
                }
            }
        }
        Ok(u)
    }
}

/// Alle bestanden onder `map` met hun inhoud, relatief en gesorteerd.
pub fn inhoud_van(map: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<(String, Vec<u8>)> = walkdir::WalkDir::new(map)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(map).unwrap().to_string_lossy().into_owned(), fs::read(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}
