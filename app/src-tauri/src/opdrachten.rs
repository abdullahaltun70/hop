//! De opdrachten uit SPEC.md sectie 6, als lege stubs.
//!
//! De dirigent koppelt ze aan `verhuis_kern::werk`. Namen, invoer en uitvoer staan vast:
//! het scherm (`app/src/model.ts`, `Opdrachten`) roept ze precies zo aan, en de nagemaakte
//! kern in `app/src/proef/kern.ts` laat zien welk gedrag het scherm verwacht.
//!
//! Seintjes die het scherm verwacht (met `app.emit(naam, gegevens)`):
//! - `voortgang`: `model::Voortgang`
//! - `fout`: `Tekst`, als er iets misgaat tijdens een lopende klus
//! - `ontvanger`: `{ id, naam, os, adres }` en `ontvanger_weg`: `{ id }`
//! - `verzonden`: zonder gegevens, als alles naar de relay is gestuurd
//! - `verbonden`: `{ van: Apparaat }` en `ontvangen`: `{ sessie }`
//! - `nieuwe_code`: `{ code }` (niet in SPEC 6; alleen nodig als de ontvanger na drie
//!   foute pogingen een nieuwe code krijgt en het scherm die moet tonen)
//!
//! Een parameter moet precies zo heten als in SPEC 6: Tauri koppelt de invoer op naam.

#![allow(unused_variables, dead_code)]

use serde::Serialize;
use tauri::AppHandle;
use verhuis_kern::model::{Apparaat, Onderdeel, Os, Stap, Tekst, Uitkomst};

type Antwoord<T> = Result<T, Tekst>;

fn nog_niet() -> Tekst {
    Tekst::new(
        "Dit deel van Verhuis is nog niet gekoppeld.",
        "This part of Verhuis is not connected yet.",
    )
}

#[derive(Serialize)]
pub struct Toegang {
    /// `None` op Windows.
    pub volledige_schijftoegang: Option<bool>,
}

#[derive(Serialize)]
pub struct Scan {
    pub apparaat: Apparaat,
    pub onderdelen: Vec<Onderdeel>,
}

#[derive(Serialize)]
pub struct Internetcode {
    pub code: String,
    pub qr_svg: String,
}

#[derive(Serialize)]
pub struct Wachtcode {
    pub code: String,
    pub naam: String,
    pub adres: String,
}

#[derive(Serialize)]
pub struct Sessie {
    pub sessie: String,
}

#[derive(Serialize)]
pub struct Ontvangst {
    pub bron: Apparaat,
    pub onderdelen: Vec<Onderdeel>,
    pub sluit_eerst: Vec<String>,
    pub beheerder: bool,
}

#[derive(Serialize)]
pub struct Verslag {
    pub sessie: String,
    pub bron: Apparaat,
    pub doel: Apparaat,
    pub uitkomsten: Vec<Uitkomst>,
    pub handmatig: Vec<Stap>,
    pub seconden: u64,
}

#[derive(Serialize)]
pub struct Terug {
    pub fouten: Vec<String>,
}

/// Het weinige dat de schil zelf weet, zodat het venster de juiste titelbalk kiest.
/// De dirigent vervangt dit door het apparaat uit de kern.
fn dit_apparaat() -> Apparaat {
    let uit = |namen: &[&str]| {
        namen
            .iter()
            .find_map(|n| std::env::var(n).ok())
            .unwrap_or_default()
    };
    Apparaat {
        os: Os::huidig(),
        os_versie: String::new(),
        arch: std::env::consts::ARCH.to_string(),
        naam: uit(&["COMPUTERNAME", "HOSTNAME"]),
        gebruiker: uit(&["USER", "USERNAME"]),
        thuis: uit(&["HOME", "USERPROFILE"]).into(),
        verhuis_versie: env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[tauri::command]
pub async fn apparaat() -> Antwoord<Apparaat> {
    Ok(dit_apparaat())
}

#[tauri::command]
pub async fn toegang() -> Antwoord<Toegang> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn open_toegang() -> Antwoord<()> {
    Err(nog_niet())
}

/// Start de app opnieuw, na het aanzetten van Volledige schijftoegang.
#[tauri::command]
pub fn herstart(app: AppHandle) {
    app.restart();
}

#[tauri::command]
pub async fn scan(app: AppHandle) -> Antwoord<Scan> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn draaiende_apps(namen: Vec<String>) -> Antwoord<Vec<String>> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn sluit_apps(namen: Vec<String>) -> Antwoord<Vec<String>> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn zoek_ontvangers(app: AppHandle) -> Antwoord<()> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn stop_zoeken() -> Antwoord<()> {
    Ok(())
}

/// `ontvanger` is een id uit het seintje `ontvanger`, of "adres:poort".
#[tauri::command]
pub async fn verstuur_direct(
    app: AppHandle,
    ontvanger: String,
    code: String,
    keuze: Vec<String>,
) -> Antwoord<()> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn verstuur_internet(app: AppHandle, keuze: Vec<String>) -> Antwoord<Internetcode> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn verstuur_bestand(
    app: AppHandle,
    keuze: Vec<String>,
    pad: String,
    wachtwoord: String,
) -> Antwoord<()> {
    Err(nog_niet())
}

/// Vraagt waar het verhuisbestand moet komen. `None` als de gebruiker afbreekt.
#[tauri::command]
pub async fn kies_opslaan(app: AppHandle, naam: String) -> Antwoord<Option<String>> {
    Err(nog_niet())
}

/// Vraagt welk verhuisbestand open moet. `None` als de gebruiker afbreekt.
#[tauri::command]
pub async fn kies_openen(app: AppHandle) -> Antwoord<Option<String>> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn ontvang_direct(app: AppHandle) -> Antwoord<Wachtcode> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn ontvang_internet(app: AppHandle, code: String) -> Antwoord<Sessie> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn ontvang_bestand(app: AppHandle, pad: String, wachtwoord: String) -> Antwoord<Sessie> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn ontvangst(sessie: String) -> Antwoord<Ontvangst> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn neerzetten(app: AppHandle, sessie: String, keuze: Vec<String>) -> Antwoord<Verslag> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn terugdraaien(sessie: String) -> Antwoord<Terug> {
    Err(nog_niet())
}

/// Bewaart het verslag als html en geeft het pad terug.
#[tauri::command]
pub async fn bewaar_verslag(sessie: String) -> Antwoord<String> {
    Err(nog_niet())
}

#[tauri::command]
pub async fn annuleer() -> Antwoord<()> {
    Ok(())
}

/// Opent een adres of bestand met het systeem.
#[tauri::command]
pub async fn open(adres: String) -> Antwoord<()> {
    Err(nog_niet())
}
