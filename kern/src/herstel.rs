//! Neerzetten: de kant van het nieuwe apparaat.
//!
//! Een hersteller verandert het doelapparaat ALLEEN via `Herstel`, zodat alles
//! wat Verhuis doet terug te draaien is (knop "Ongedaan maken"):
//! - bestanden en mappen via `plaats`, `voeg_samen`, `schrijf` (bestaande
//!   versies gaan eerst naar de terugzetmap);
//! - iets dat je in-place wijzigt eerst via `bewaar` veiligstellen;
//! - systeemwijzigingen (defaults, register, sleutelhanger) met een
//!   tegen-opdracht via `bij_terugdraaien`;
//! - beheerdersstappen via `beheerder` (één wachtwoordvraag aan het eind);
//! - afsluitende opdrachten (Dock herstarten) via `na`.
//! In tests wijzen `thuis` en `programmas` naar een tijdelijke map.

use crate::model::{Apparaat, Tekst, Voortgang};
use crate::uitvoer::Uitvoerder;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub type Melder = Arc<dyn Fn(Voortgang) + Send + Sync>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "soort", rename_all = "snake_case")]
pub enum Terug {
    /// Dit pad bestond niet; terugdraaien haalt het weg.
    Nieuw { pad: PathBuf },
    /// Dit pad bestond; het origineel staat in `kopie`.
    Vervangen { pad: PathBuf, kopie: PathBuf },
    /// Draai deze opdracht om terug te draaien.
    Opdracht { prog: String, args: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeheerderStap {
    pub wat: Tekst,
    /// Programma plus argumenten, draait als beheerder (root of verhoogd).
    pub opdracht: Vec<String>,
    /// Id van het onderdeel, voor het verslag.
    pub onderdeel: String,
}

pub struct Herstel {
    pub doel: Apparaat,
    pub bron: Apparaat,
    /// Thuismap op het doel. In tests een tijdelijke map.
    pub thuis: PathBuf,
    /// Map voor programma's ("/Applications" of "C:\\Program Files" of testmap).
    /// Op Windows installeert winget zelf; dit is daar alleen voor kopieën.
    pub programmas: PathBuf,
    pub uitvoerder: Arc<dyn Uitvoerder>,
    /// Wordt niets echt gewijzigd buiten `thuis` en `programmas`? (tests)
    pub proef: bool,
    /// Map voor originelen en het logboek `terug.json`.
    pub terugmap: PathBuf,
    pub melder: Melder,
    pub stop: Arc<AtomicBool>,
    logboek: Vec<Terug>,
    beheer: Vec<BeheerderStap>,
    na: Vec<Vec<String>>,
    teller: u64,
}

impl Herstel {
    pub fn new(
        doel: Apparaat,
        bron: Apparaat,
        thuis: PathBuf,
        programmas: PathBuf,
        terugmap: PathBuf,
        uitvoerder: Arc<dyn Uitvoerder>,
    ) -> Herstel {
        Herstel {
            doel,
            bron,
            thuis,
            programmas,
            uitvoerder,
            proef: false,
            terugmap,
            melder: Arc::new(|_| {}),
            stop: Arc::new(AtomicBool::new(false)),
            logboek: vec![],
            beheer: vec![],
            na: vec![],
            teller: 0,
        }
    }

    pub fn geannuleerd(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn meld(&self, v: Voortgang) {
        (self.melder)(v)
    }

    fn kopie_pad(&mut self, doel: &Path) -> PathBuf {
        self.teller += 1;
        let naam = doel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.terugmap.join("originelen").join(format!("{:06}-{}", self.teller, naam))
    }

    /// Maak de oudermappen van `pad` aan en leg de bovenste nieuwe map vast,
    /// zodat terugdraaien ook lege mappen opruimt die Verhuis maakte.
    fn maak_ouders(&mut self, pad: &Path) -> Result<()> {
        if let Some(o) = pad.parent() {
            self.maak_map(o)?;
        }
        Ok(())
    }

    /// Maak map `map` (met ouders) aan en leg de bovenste nieuwe map vast.
    pub fn maak_map(&mut self, map: &Path) -> Result<()> {
        if map.exists() {
            return Ok(());
        }
        let mut bovenste = map.to_path_buf();
        while let Some(o) = bovenste.parent() {
            if o.as_os_str().is_empty() || o.exists() {
                break;
            }
            bovenste = o.to_path_buf();
        }
        fs::create_dir_all(map)?;
        self.logboek.push(Terug::Nieuw { pad: bovenste });
        Ok(())
    }

    /// Zet `bron` (uit de ontvangen map) op `doel`. Bestaat `doel` al, dan gaat dat
    /// eerst naar de terugzetmap. Verplaatst als dat kan (zelfde schijf), anders kopie.
    pub fn plaats(&mut self, bron: &Path, doel: &Path) -> Result<()> {
        if doel.symlink_metadata().is_ok() {
            self.bewaar_verplaatsend(doel)?;
        } else {
            self.maak_ouders(doel)?;
            self.logboek.push(Terug::Nieuw { pad: doel.to_path_buf() });
        }
        verplaats(bron, doel).with_context(|| format!("{} neerzetten", doel.display()))?;
        self.schrijf_logboek()
    }

    /// Voeg de inhoud van map `bron` samen met map `doel`, bestand voor bestand.
    /// Een bestand dat al bestaat met dezelfde grootte en wijzigingstijd blijft staan;
    /// een ander bestand met dezelfde naam gaat eerst naar de terugzetmap.
    /// Geeft (neergezet, overgeslagen) terug.
    pub fn voeg_samen(&mut self, bron: &Path, doel: &Path) -> Result<(u64, u64)> {
        let (mut gezet, mut zelfde) = (0u64, 0u64);
        self.maak_map(doel)?;
        for e in walkdir::WalkDir::new(bron).min_depth(1).follow_links(false).into_iter().flatten() {
            if self.geannuleerd() {
                break;
            }
            let rel = e.path().strip_prefix(bron)?;
            let d = doel.join(rel);
            let m = e.path().symlink_metadata()?;
            if m.is_dir() {
                self.maak_map(&d)?;
                continue;
            }
            if let Ok(bestaand) = d.symlink_metadata() {
                if bestaand.len() == m.len() && bestaand.modified().ok() == m.modified().ok() {
                    zelfde += 1;
                    continue;
                }
            }
            self.plaats(e.path(), &d)?;
            gezet += 1;
        }
        self.schrijf_logboek()?;
        Ok((gezet, zelfde))
    }

    /// Schrijf bytes naar `doel` (met origineel veiliggesteld).
    pub fn schrijf(&mut self, doel: &Path, data: &[u8]) -> Result<()> {
        if doel.exists() {
            self.bewaar(doel)?;
        } else {
            self.maak_ouders(doel)?;
            self.logboek.push(Terug::Nieuw { pad: doel.to_path_buf() });
        }
        fs::write(doel, data)?;
        self.schrijf_logboek()
    }

    /// Stel een bestaand pad veilig (kopie) voordat je het zelf in-place wijzigt.
    pub fn bewaar(&mut self, doel: &Path) -> Result<()> {
        if !doel.exists() {
            self.logboek.push(Terug::Nieuw { pad: doel.to_path_buf() });
            return self.schrijf_logboek();
        }
        let kopie = self.kopie_pad(doel);
        fs::create_dir_all(kopie.parent().unwrap())?;
        kopieer_recursief(doel, &kopie)?;
        self.logboek.push(Terug::Vervangen { pad: doel.to_path_buf(), kopie });
        self.schrijf_logboek()
    }

    fn bewaar_verplaatsend(&mut self, doel: &Path) -> Result<()> {
        let kopie = self.kopie_pad(doel);
        fs::create_dir_all(kopie.parent().unwrap())?;
        verplaats(doel, &kopie)?;
        self.logboek.push(Terug::Vervangen { pad: doel.to_path_buf(), kopie });
        Ok(())
    }

    /// Registreer een tegen-opdracht voor een systeemwijziging die je net deed.
    pub fn bij_terugdraaien(&mut self, prog: &str, args: &[&str]) {
        self.logboek.push(Terug::Opdracht {
            prog: prog.to_string(),
            args: args.iter().map(|a| a.to_string()).collect(),
        });
        let _ = self.schrijf_logboek();
    }

    /// Zet een stap klaar die als beheerder moet draaien. Alle stappen gaan samen,
    /// met één wachtwoordvraag, na de gewone herstellers (zie `werk.rs`).
    pub fn beheerder(&mut self, onderdeel: &str, wat: Tekst, opdracht: Vec<String>) {
        self.beheer.push(BeheerderStap { wat, opdracht, onderdeel: onderdeel.to_string() });
    }

    pub fn beheerder_stappen(&mut self) -> Vec<BeheerderStap> {
        std::mem::take(&mut self.beheer)
    }

    /// Opdracht die aan het eind één keer draait (dubbele worden samengevoegd),
    /// bijvoorbeeld `["killall", "Dock"]`.
    pub fn na(&mut self, opdracht: &[&str]) {
        let v: Vec<String> = opdracht.iter().map(|s| s.to_string()).collect();
        if !self.na.contains(&v) {
            self.na.push(v);
        }
    }

    pub fn na_opdrachten(&mut self) -> Vec<Vec<String>> {
        std::mem::take(&mut self.na)
    }

    pub fn logboek(&self) -> &[Terug] {
        &self.logboek
    }

    fn schrijf_logboek(&self) -> Result<()> {
        fs::create_dir_all(&self.terugmap)?;
        let json = serde_json::to_vec_pretty(&self.logboek)?;
        fs::write(self.terugmap.join("terug.json"), json)?;
        Ok(())
    }
}

/// Draai alles in `terugmap/terug.json` terug, in omgekeerde volgorde.
/// Geeft de regels terug die niet lukten (leeg is alles gelukt).
pub fn terugdraaien(terugmap: &Path, uitvoerder: &dyn Uitvoerder) -> Result<Vec<String>> {
    let json = fs::read(terugmap.join("terug.json")).context("geen logboek om terug te draaien")?;
    let logboek: Vec<Terug> = serde_json::from_slice(&json)?;
    let mut fouten = vec![];
    for t in logboek.iter().rev() {
        let r: Result<()> = (|| {
            match t {
                Terug::Nieuw { pad } => weg(pad)?,
                Terug::Vervangen { pad, kopie } => {
                    weg(pad)?;
                    if let Some(o) = pad.parent() {
                        fs::create_dir_all(o)?;
                    }
                    verplaats(kopie, pad)?;
                }
                Terug::Opdracht { prog, args } => {
                    let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                    uitvoerder.draai(prog, &a, None)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            fouten.push(format!("{t:?}: {e:#}"));
        }
    }
    fs::rename(terugmap.join("terug.json"), terugmap.join("teruggedraaid.json"))?;
    Ok(fouten)
}

fn weg(pad: &Path) -> Result<()> {
    match pad.symlink_metadata() {
        Ok(m) if m.is_dir() => fs::remove_dir_all(pad)?,
        Ok(_) => fs::remove_file(pad)?,
        Err(_) => {}
    }
    Ok(())
}

/// Verplaatsen, met kopiëren als terugval (andere schijf).
pub fn verplaats(bron: &Path, doel: &Path) -> Result<()> {
    if fs::rename(bron, doel).is_ok() {
        return Ok(());
    }
    kopieer_recursief(bron, doel)?;
    weg(bron)
}

/// Kopieer een bestand, koppeling of map met alles erin.
pub fn kopieer_recursief(bron: &Path, doel: &Path) -> Result<()> {
    let m = bron.symlink_metadata()?;
    if m.file_type().is_symlink() {
        #[cfg(unix)]
        std::os::unix::fs::symlink(fs::read_link(bron)?, doel)?;
        return Ok(());
    }
    if m.is_file() {
        if let Some(o) = doel.parent() {
            fs::create_dir_all(o)?;
        }
        fs::copy(bron, doel)?;
        return Ok(());
    }
    fs::create_dir_all(doel)?;
    for e in fs::read_dir(bron)? {
        let e = e?;
        kopieer_recursief(&e.path(), &doel.join(e.file_name()))?;
    }
    Ok(())
}
