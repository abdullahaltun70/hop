//! Het gedeelde contract van Verhuis. Alle bouwers schrijven tegen deze typen.
//!
//! BEVROREN: wijzig dit bestand niet zonder de dirigent. Heb je iets extra's
//! nodig, zet het dan in `meta` (vrije JSON) van je eigen onderdeel.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Versie van het bundelformaat. Een ontvanger weigert een hogere hoofdversie.
pub const BUNDEL_VERSIE: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Mac,
    Windows,
}

impl Os {
    pub fn huidig() -> Os {
        if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Mac
        }
    }
}

/// Tekst voor de gebruiker, altijd in beide talen. Geen lange streepjes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Tekst {
    pub nl: String,
    pub en: String,
}

impl Tekst {
    pub fn new(nl: impl Into<String>, en: impl Into<String>) -> Tekst {
        Tekst { nl: nl.into(), en: en.into() }
    }
}

/// Het apparaat waarop Verhuis draait.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Apparaat {
    pub os: Os,
    /// Bijvoorbeeld "27.2" of "10.0.26100".
    pub os_versie: String,
    /// "aarch64" of "x86_64".
    pub arch: String,
    /// Naam van de computer zoals de gebruiker hem kent ("MacBook Air van Abdullah").
    pub naam: String,
    /// Korte gebruikersnaam ("abdullah").
    pub gebruiker: String,
    /// Thuismap van de gebruiker.
    pub thuis: PathBuf,
    /// Versie van Verhuis.
    pub verhuis_versie: String,
}

/// De zeven groepen die de gebruiker ziet, in deze volgorde.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Soort {
    /// Programma's: worden op het nieuwe apparaat vers en officieel geïnstalleerd.
    Apps,
    /// Instellingen en gegevens van programma's (hoort meestal bij een app).
    AppGegevens,
    /// Browsers: bladwijzers, geschiedenis, extensies, ingelogde sites, wachtwoorden.
    Browsers,
    /// Sleutelhanger, opgeslagen inloggegevens, wifi-netwerken.
    Sleutels,
    /// Systeeminstellingen: Dock of taakbalk, trackpad, toetsenbord, achtergrond, lettertypen.
    Systeem,
    /// Persoonlijke bestanden: Bureaublad, Documenten, Afbeeldingen, enzovoort.
    Bestanden,
    /// Voor ontwikkelaars: terminalinstellingen, ssh, git, pakketbeheer, ingelogde CLI's.
    Ontwikkelaar,
}

/// Wat er met een onderdeel gebeurt op een doelapparaat met een bepaald OS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "soort", content = "uitleg", rename_all = "snake_case")]
pub enum Dekking {
    /// Komt volledig over.
    Volledig,
    /// Komt deels over; de uitleg zegt wat niet.
    Deels(Tekst),
    /// Kan niet naar dit OS; de uitleg zegt waarom en wat de gebruiker kan doen.
    Niet(Tekst),
}

/// Iets waar de gebruiker tijdens inpakken of neerzetten mee te maken krijgt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "soort", rename_all = "snake_case")]
pub enum Toestemming {
    /// De Mac vraagt per sleutel om het wachtwoord ("Altijd toestaan").
    Sleutelhanger { aantal: u32 },
    /// Eén keer het beheerderswachtwoord (Mac) of UAC (Windows).
    Beheerder,
    /// Volledige schijftoegang nodig om dit te kunnen lezen (alleen Mac).
    VolledigeSchijftoegang,
}

/// Eén regel in het overzicht die de gebruiker aan of uit kan zetten.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Onderdeel {
    /// Uniek en stabiel, met een voorvoegsel per eigenaar, bijvoorbeeld
    /// "app:google-chrome", "appdata:com.google.Chrome", "browser:chrome",
    /// "sleutels:sleutelhanger", "systeem:dock", "bestanden:Documents", "dev:ssh".
    /// Alleen [a-z0-9:._-] en hoofdletters; nooit een schuine streep.
    pub id: String,
    pub soort: Soort,
    /// Eigennaam of titel, in beide talen ("Google Chrome" in beide).
    pub naam: Tekst,
    /// Korte regel eronder ("142 bladwijzers, ingelogd op 38 sites").
    pub uitleg: Option<Tekst>,
    /// Geschatte grootte in bytes van wat er overgaat.
    pub grootte: u64,
    /// Aantal bestanden, als dat zinnig is.
    pub aantal: Option<u64>,
    /// Staat standaard aan in het overzicht.
    pub standaard_aan: bool,
    /// Hoort bij een ander onderdeel (instellingen van een app hangen onder die app).
    pub hoort_bij: Option<String>,
    /// Wat er op een Mac gebeurt.
    pub naar_mac: Dekking,
    /// Wat er op Windows gebeurt.
    pub naar_windows: Dekking,
    /// Klein pictogram als data-URL (png, hooguit 64 bij 64), of None.
    pub icoon: Option<String>,
    /// Toestemmingen die bij het inpakken nodig zijn.
    pub vraagt: Vec<Toestemming>,
    /// Programma's die tijdens het inpakken dicht moeten (procesnamen, bv. "Google Chrome").
    pub sluit_eerst: Vec<String>,
    /// Vrije gegevens van de eigenaar voor het inpakken (paden, ids). Gaat niet naar de UI.
    #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
    pub meta: serde_json::Value,
}

/// Wat er van een onderdeel in de bundel zit. Staat in het manifest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnderdeelInhoud {
    pub id: String,
    pub soort: Soort,
    pub naam: Tekst,
    /// Welke hersteller dit neerzet, bijvoorbeeld "app", "chromium.profiel",
    /// "firefox.profiel", "safari", "sleutelhanger", "wifi", "plist", "appmap",
    /// "systeem.mac", "systeem.win", "bestanden.map", "dev.dotfiles". Zie SPEC.md.
    pub code: String,
    /// Map in de bundel waar de bestanden van dit onderdeel staan:
    /// altijd "onderdelen/<veilige id>". Gebruik `bundel::onderdeel_map(id)`.
    pub map: String,
    pub hoort_bij: Option<String>,
    pub grootte: u64,
    /// Vrije gegevens van de inpakker voor de hersteller.
    #[serde(default)]
    pub meta: serde_json::Value,
}

/// Staat als `manifest.json` in de wortel van elke bundel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    pub versie: u32,
    pub bron: Apparaat,
    /// RFC 3339.
    pub gemaakt: String,
    pub onderdelen: Vec<OnderdeelInhoud>,
    /// Onderdelen die bij het inpakken mislukten, met reden.
    pub mislukt: Vec<(String, Tekst)>,
}

/// Uitkomst van het neerzetten van één onderdeel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Gelukt,
    Deels,
    Mislukt,
    Overgeslagen,
}

/// Een handeling die de gebruiker zelf moet doen, met eventueel een knop.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stap {
    pub tekst: Tekst,
    /// Adres dat de knop opent (https://, macappstore://, ms-settings:, x-apple.systempreferences:, file://).
    pub open: Option<String>,
    /// Tekst op de knop.
    pub knop: Option<Tekst>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Uitkomst {
    pub id: String,
    pub status: Status,
    /// Wat er gedaan is, kort ("38 sites ingelogd", "12 instellingen gezet").
    pub regels: Vec<Tekst>,
    /// Wat de gebruiker nog zelf moet doen.
    pub handmatig: Vec<Stap>,
}

impl Uitkomst {
    pub fn gelukt(id: &str) -> Uitkomst {
        Uitkomst { id: id.to_string(), status: Status::Gelukt, regels: vec![], handmatig: vec![] }
    }
}

/// Voortgang, als seintje naar de UI.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Voortgang {
    /// "scannen", "inpakken", "versturen", "ontvangen", "neerzetten", "installeren".
    pub fase: String,
    /// Id van het onderdeel waar nu aan gewerkt wordt.
    pub onderdeel: Option<String>,
    /// Vrije korte tekst ("Google Chrome installeren").
    pub tekst: Option<Tekst>,
    pub gedaan: u64,
    pub totaal: u64,
}
