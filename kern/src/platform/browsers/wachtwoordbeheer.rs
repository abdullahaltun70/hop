//! Passkeys en wachtwoordbeheer (`sleutels:passkeys`), stroom M.
//!
//! Op het oude apparaat stellen we vast, zonder één geheim te lezen, waar de
//! wachtwoorden en passkeys van de gebruiker wonen:
//! - Mac: iCloud-sleutelhanger aan of uit (`defaults export MobileMeAccounts -`,
//!   dienst `KEYCHAIN_SYNC`).
//! - Chrome en Edge met een ingelogd account (`Preferences` van elk profiel).
//! - Wachtwoordbeheerders: 1Password, Bitwarden, LastPass, Dashlane, Proton Pass,
//!   KeePassXC en KeePass, als programma of als browserextensie.
//! - KeePassXC en KeePass: hun databasebestand (`.kdbx`, versleuteld met het
//!   hoofdwachtwoord) gaat als bestand mee, tenzij het al met een persoonlijke map
//!   of een cloudmap meekomt.
//! - Windows Hello: sleutels in de Passport-sleutelopslag (`certutil -csp ... -key -user`);
//!   passkeys daar heten `FIDO_AUTHENTICATOR`.
//!
//! Op het nieuwe apparaat geeft de hersteller concrete stappen met een knop. Passkeys
//! in een beveiligingschip (Windows Hello, Touch ID zonder iCloud) kunnen nergens heen,
//! ook niet met Hop; dat zeggen we, met wat de gebruiker dan wel doet.

use super::chromium::{profielen, BROWSERS};
use super::{onder, os_str, t};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Tekst, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use crate::uitvoer::Uitvoerder;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Component, Path, PathBuf};

pub const ID: &str = "sleutels:passkeys";
pub const CODE: &str = "sleutels.passkeys";

/// Een bekende wachtwoordbeheerder.
pub struct Beheerder {
    pub id: &'static str,
    pub naam: &'static str,
    /// App-bundels op de Mac (in de programmamap of ~/Applications).
    pub mac_apps: &'static [&'static str],
    /// Windows: mappen onder de thuismap.
    pub win_thuis: &'static [&'static str],
    /// Windows: mappen onder Program Files.
    pub win_programmas: &'static [&'static str],
    /// Id van de extensie in de Chrome Web Store (ook voor Edge, Brave en anderen).
    pub extensie: Option<&'static str>,
    /// Staat de kluis online (inloggen haalt alles terug) of is het een bestand?
    pub online: bool,
    /// Wat je nodig hebt om in te loggen.
    pub inlog: (&'static str, &'static str),
    pub knop: (&'static str, &'static str, &'static str),
}

pub const BEHEERDERS: &[Beheerder] = &[
    Beheerder {
        id: "1password",
        naam: "1Password",
        mac_apps: &["1Password.app", "1Password 7.app"],
        win_thuis: &["AppData/Local/1Password/app"],
        win_programmas: &["1Password"],
        extensie: Some("aeblfdkhhhdcdjpifhhbdiojplfjncoa"),
        online: true,
        inlog: (
            "Houd je Secret Key bij de hand; die staat in je Emergency Kit.",
            "Keep your Secret Key at hand; it is in your Emergency Kit.",
        ),
        knop: ("https://support.1password.com/emergency-kit/", "Waar vind ik mijn Emergency Kit?", "Where is my Emergency Kit?"),
    },
    Beheerder {
        id: "bitwarden",
        naam: "Bitwarden",
        mac_apps: &["Bitwarden.app"],
        win_thuis: &["AppData/Local/Programs/Bitwarden"],
        win_programmas: &["Bitwarden"],
        extensie: Some("nngceckbapebfimnlniiiahkandclblb"),
        online: true,
        inlog: ("Je hebt je e-mailadres en hoofdwachtwoord nodig.", "You need your email address and master password."),
        knop: ("https://bitwarden.com/download/", "Download Bitwarden", "Download Bitwarden"),
    },
    Beheerder {
        id: "lastpass",
        naam: "LastPass",
        mac_apps: &["LastPass.app"],
        win_thuis: &[],
        win_programmas: &[],
        extensie: Some("hdokiejnpimakedhajhdlcegeplioahd"),
        online: true,
        inlog: ("Je hebt je e-mailadres en hoofdwachtwoord nodig.", "You need your email address and master password."),
        knop: ("https://www.lastpass.com/download", "Download LastPass", "Download LastPass"),
    },
    Beheerder {
        id: "dashlane",
        naam: "Dashlane",
        mac_apps: &["Dashlane.app"],
        win_thuis: &[],
        win_programmas: &[],
        extensie: Some("fdjamakpfbbddfjaooikfcpapjohcfmg"),
        online: true,
        inlog: ("Je hebt je e-mailadres nodig en je oude apparaat of je hoofdwachtwoord.", "You need your email address and your old device or your master password."),
        knop: ("https://www.dashlane.com/download", "Download Dashlane", "Download Dashlane"),
    },
    Beheerder {
        id: "protonpass",
        naam: "Proton Pass",
        mac_apps: &["Proton Pass.app"],
        win_thuis: &[],
        win_programmas: &[],
        extensie: Some("ghmbeldphafepmbegfdlkpapadhbakde"),
        online: true,
        inlog: ("Log in met je Proton-account.", "Sign in with your Proton account."),
        knop: ("https://proton.me/pass/download", "Download Proton Pass", "Download Proton Pass"),
    },
    Beheerder {
        id: "keepassxc",
        naam: "KeePassXC",
        mac_apps: &["KeePassXC.app"],
        win_thuis: &[],
        win_programmas: &["KeePassXC"],
        extensie: Some("oboonakemofpalcgghocfoadofidjkkk"),
        online: false,
        inlog: ("Open je database met je hoofdwachtwoord.", "Open your database with your master password."),
        knop: ("https://keepassxc.org/download/", "Download KeePassXC", "Download KeePassXC"),
    },
    Beheerder {
        id: "keepass",
        naam: "KeePass",
        mac_apps: &[],
        win_thuis: &["AppData/Roaming/KeePass"],
        win_programmas: &["KeePass Password Safe 2"],
        extensie: None,
        online: false,
        inlog: ("Open je database met je hoofdwachtwoord.", "Open your database with your master password."),
        knop: ("https://keepass.info/download.html", "Download KeePass", "Download KeePass"),
    },
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserAccount {
    /// "chrome" of "edge".
    pub id: String,
    pub naam: String,
    /// Synchroniseert de browser met het account?
    pub sync: bool,
}

/// Waar een databasebestand van KeePassXC of KeePass staat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "waar", rename_all = "snake_case")]
pub enum Database {
    /// Gaat mee in deze bundel; `rel` is het pad onder de thuismap.
    Mee { naam: String, rel: String, bestand: String },
    /// Komt mee met een persoonlijke map ("Documents").
    InMap { naam: String, map: String },
    /// Staat in een cloudmap (Dropbox, OneDrive, iCloud Drive, ...).
    Cloud { naam: String },
    /// Staat buiten de thuismap (USB-stick, andere schijf).
    Buiten { naam: String, pad: String },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hello {
    /// Heeft de gebruiker sleutels in Windows Hello (pincode, vingerafdruk, gezicht)?
    pub in_gebruik: bool,
    /// Aantal passkeys in Windows Hello.
    pub passkeys: u32,
}

/// Wat we op het oude apparaat vonden. Geen geheimen, geen accountnamen.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bevindingen {
    pub os: String,
    /// Mac: None als er niet bij iCloud is ingelogd.
    pub icloud_sleutelhanger: Option<bool>,
    pub browsers: Vec<BrowserAccount>,
    /// Ids uit `BEHEERDERS`.
    pub beheerders: Vec<String>,
    pub databases: Vec<Database>,
    /// Windows: None als het niet vast te stellen was.
    pub windows_hello: Option<Hello>,
}

/// iCloud-sleutelhanger uit de plist van `defaults export MobileMeAccounts -`.
pub fn lees_icloud(plist_tekst: &[u8]) -> Option<bool> {
    let v: plist::Value = plist::from_bytes(plist_tekst).ok()?;
    let accounts = v.as_dictionary()?.get("Accounts")?.as_array()?;
    let mut ingelogd = false;
    let mut aan = false;
    for a in accounts {
        let Some(a) = a.as_dictionary() else { continue };
        let ja = |w: Option<&plist::Value>| match w {
            Some(plist::Value::Boolean(b)) => *b,
            Some(plist::Value::Integer(i)) => i.as_signed().unwrap_or(0) != 0,
            Some(plist::Value::String(s)) => s == "1" || s.eq_ignore_ascii_case("true"),
            _ => false,
        };
        if a.get("LoggedIn").is_some() && !ja(a.get("LoggedIn")) {
            continue;
        }
        ingelogd = true;
        for s in a.get("Services").and_then(|s| s.as_array()).into_iter().flatten() {
            let Some(s) = s.as_dictionary() else { continue };
            if s.get("Name").and_then(|n| n.as_string()) == Some("KEYCHAIN_SYNC") && ja(s.get("Enabled")) {
                aan = true;
            }
        }
    }
    ingelogd.then_some(aan)
}

/// Windows Hello uit de uitvoer van `certutil -csp "Microsoft Passport Key Storage Provider" -key -user`.
pub fn lees_hello(tekst: &str) -> Hello {
    let sleutels = tekst.lines().filter(|r| r.trim_start().starts_with("S-1-5-")).count();
    let passkeys = tekst.lines().filter(|r| r.contains("FIDO_AUTHENTICATOR")).count();
    Hello { in_gebruik: sleutels > 0 || passkeys > 0, passkeys: passkeys as u32 }
}

/// Paden naar `.kdbx`-bestanden uit `keepassxc.ini` (Qt-lijst, komma's).
pub fn lees_keepassxc_ini(tekst: &str) -> Vec<String> {
    let mut uit = vec![];
    for regel in tekst.lines() {
        let Some((k, v)) = regel.split_once('=') else { continue };
        if !matches!(k.trim(), "LastActiveDatabase" | "LastOpenedDatabases" | "LastDatabases") {
            continue;
        }
        for deel in v.split(", ") {
            let p = deel.trim().trim_matches('"').replace("\\\\", "\\");
            if p.to_ascii_lowercase().ends_with(".kdbx") && !uit.contains(&p) {
                uit.push(p);
            }
        }
    }
    uit
}

/// Paden naar `.kdbx`-bestanden uit `KeePass.config.xml` (alleen absolute paden).
pub fn lees_keepass_xml(tekst: &str) -> Vec<String> {
    let mut uit = vec![];
    for stuk in tekst.split("<Path>").skip(1) {
        let Some((p, _)) = stuk.split_once("</Path>") else { continue };
        let p = p.trim().replace("&amp;", "&");
        let absoluut = p.starts_with('/') || p.as_bytes().get(1) == Some(&b':') || p.starts_with("\\\\");
        if absoluut && p.to_ascii_lowercase().ends_with(".kdbx") && !uit.contains(&p) {
            uit.push(p);
        }
    }
    uit
}

const PERSOONLIJK: &[&str] = &["Desktop", "Documents", "Downloads", "Pictures", "Music", "Movies", "Videos"];
const CLOUD: &[&str] = &["Dropbox", "OneDrive", "Google Drive", "iCloudDrive", "Box", "pCloud Drive", "Library/CloudStorage", "Library/Mobile Documents"];

/// Bepaal waar een database staat ten opzichte van de thuismap.
pub fn plaats_database(pad: &str, thuis: &Path, nr: usize) -> Database {
    let naam = pad.rsplit(['/', '\\']).next().unwrap_or(pad).to_string();
    let p = PathBuf::from(pad.replace('\\', "/"));
    let thuis_s = thuis.to_string_lossy().replace('\\', "/");
    let p_s = p.to_string_lossy().to_string();
    let rel = if p_s.to_ascii_lowercase().starts_with(&(thuis_s.trim_end_matches('/').to_ascii_lowercase() + "/")) {
        Some(p_s[thuis_s.trim_end_matches('/').len() + 1..].to_string())
    } else {
        None
    };
    let Some(rel) = rel else { return Database::Buiten { naam, pad: pad.to_string() } };
    let eerste = rel.split('/').next().unwrap_or_default();
    if CLOUD.iter().any(|c| rel == *c || rel.starts_with(&format!("{c}/")) || (*c == "OneDrive" && eerste.starts_with("OneDrive"))) {
        return Database::Cloud { naam };
    }
    if PERSOONLIJK.contains(&eerste) {
        return Database::InMap { naam, map: eerste.to_string() };
    }
    Database::Mee { naam: naam.clone(), rel, bestand: format!("db/{nr}-{naam}") }
}

fn ja_of_nee(v: &serde_json::Value, p: &str) -> bool {
    v.pointer(p).and_then(|x| x.as_bool()).unwrap_or(false)
}

/// Chrome en Edge: is er in een profiel ingelogd met een account, en synchroniseert het?
pub fn browser_accounts(os: Os, thuis: &Path) -> Vec<BrowserAccount> {
    let mut uit = vec![];
    for b in BROWSERS.iter().filter(|b| matches!(b.id, "chrome" | "edge")) {
        let Some(map) = b.map(os, thuis) else { continue };
        let (mut ingelogd, mut sync) = (false, false);
        for (dir, _) in profielen(&map) {
            let Ok(data) = fs::read(map.join(&dir).join("Preferences")) else { continue };
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&data) else { continue };
            let account = v.get("account_info").and_then(|a| a.as_array()).is_some_and(|a| a.iter().any(|x| x.get("email").and_then(|e| e.as_str()).is_some_and(|e| !e.is_empty())));
            if account {
                ingelogd = true;
                sync |= ja_of_nee(&v, "/google/services/consented_to_sync") || ja_of_nee(&v, "/sync/has_setup_completed");
            }
        }
        if ingelogd {
            uit.push(BrowserAccount { id: b.id.into(), naam: b.naam.into(), sync });
        }
    }
    uit
}

/// Staat er in een Chromium-profiel een extensie met dit id?
fn heeft_extensie(os: Os, thuis: &Path, ext: &str) -> bool {
    BROWSERS.iter().filter_map(|b| b.map(os, thuis)).any(|map| profielen(&map).iter().any(|(dir, _)| map.join(dir).join("Extensions").join(ext).is_dir()))
}

pub fn gevonden_beheerders(omg: &Omgeving) -> Vec<&'static Beheerder> {
    let os = omg.apparaat.os;
    BEHEERDERS
        .iter()
        .filter(|b| {
            let app = match os {
                Os::Mac => b.mac_apps.iter().any(|a| omg.programmas.join(a).exists() || onder(&omg.thuis, "Applications").join(a).exists()),
                Os::Windows => b.win_thuis.iter().any(|p| onder(&omg.thuis, p).exists()) || b.win_programmas.iter().any(|p| omg.programmas.join(p).exists()),
            };
            app || b.extensie.is_some_and(|e| heeft_extensie(os, &omg.thuis, e))
        })
        .collect()
}

/// Paden van databasebestanden die KeePassXC en KeePass kennen.
pub fn database_paden(os: Os, thuis: &Path) -> Vec<String> {
    let mut uit: Vec<String> = vec![];
    let xc: &[&str] = match os {
        Os::Mac => &["Library/Application Support/KeePassXC/keepassxc.ini", "Library/Caches/KeePassXC/keepassxc.ini"],
        Os::Windows => &["AppData/Roaming/KeePassXC/keepassxc.ini", "AppData/Local/KeePassXC/keepassxc.ini"],
    };
    for rel in xc {
        if let Ok(s) = fs::read_to_string(onder(thuis, rel)) {
            uit.extend(lees_keepassxc_ini(&s));
        }
    }
    if os == Os::Windows {
        if let Ok(s) = fs::read_to_string(onder(thuis, "AppData/Roaming/KeePass/KeePass.config.xml")) {
            uit.extend(lees_keepass_xml(&s));
        }
    }
    let mut gezien = vec![];
    uit.retain(|p| {
        let k = p.replace('\\', "/").to_ascii_lowercase();
        let nieuw = !gezien.contains(&k);
        gezien.push(k);
        nieuw
    });
    uit
}

pub fn mac_icloud(uit: &dyn Uitvoerder) -> Option<bool> {
    let u = uit.draai("defaults", &["export", "MobileMeAccounts", "-"], None).ok()?;
    if !u.ok() {
        return None;
    }
    lees_icloud(&u.stdout)
}

pub fn windows_hello(uit: &dyn Uitvoerder) -> Option<Hello> {
    let u = uit.draai("certutil", &["-csp", "Microsoft Passport Key Storage Provider", "-key", "-user"], None).ok()?;
    let tekst = u.tekst();
    if !u.ok() && !tekst.contains("S-1-5-") {
        return None;
    }
    Some(lees_hello(&tekst))
}

pub fn vaststellen(omg: &Omgeving) -> Bevindingen {
    let os = omg.apparaat.os;
    let databases = database_paden(os, &omg.thuis).iter().enumerate().map(|(i, p)| plaats_database(p, &omg.thuis, i + 1)).collect();
    Bevindingen {
        os: os_str(os).into(),
        icloud_sleutelhanger: if os == Os::Mac { mac_icloud(omg.uitvoerder.as_ref()) } else { None },
        browsers: browser_accounts(os, &omg.thuis),
        beheerders: gevonden_beheerders(omg).iter().map(|b| b.id.to_string()).collect(),
        databases,
        windows_hello: if os == Os::Windows { windows_hello(omg.uitvoerder.as_ref()) } else { None },
    }
}

fn beheerder(id: &str) -> Option<&'static Beheerder> {
    BEHEERDERS.iter().find(|b| b.id == id)
}

fn samenvatting(b: &Bevindingen) -> Tekst {
    let (mut nl, mut en): (Vec<String>, Vec<String>) = (vec![], vec![]);
    match b.icloud_sleutelhanger {
        Some(true) => {
            nl.push("iCloud-sleutelhanger staat aan".into());
            en.push("iCloud Keychain is on".into());
        }
        Some(false) => {
            nl.push("iCloud-sleutelhanger staat uit".into());
            en.push("iCloud Keychain is off".into());
        }
        None => {}
    }
    for a in &b.browsers {
        nl.push(format!("{} met account", a.naam));
        en.push(format!("{} with account", a.naam));
    }
    for id in &b.beheerders {
        if let Some(m) = beheerder(id) {
            nl.push(m.naam.into());
            en.push(m.naam.into());
        }
    }
    if let Some(h) = &b.windows_hello {
        if h.passkeys > 0 {
            nl.push(format!("{} passkeys in Windows Hello", h.passkeys));
            en.push(format!("{} passkeys in Windows Hello", h.passkeys));
        } else if h.in_gebruik {
            nl.push("Windows Hello".into());
            en.push("Windows Hello".into());
        }
    }
    if nl.is_empty() {
        return t("Wat er met passkeys gebeurt, en wat jij op je nieuwe computer doet.", "What happens to passkeys, and what you do on your new computer.");
    }
    t(&format!("{}. Je krijgt stappen voor je nieuwe computer.", nl.join(", ")), &format!("{}. You get steps for your new computer.", en.join(", ")))
}

fn chip_uitleg() -> Tekst {
    t(
        "Passkeys in een beveiligingschip (Windows Hello, of Touch ID zonder iCloud) kunnen nergens heen, ook niet met Hop. Je krijgt stappen om ze op je nieuwe computer opnieuw te maken.",
        "Passkeys in a security chip (Windows Hello, or Touch ID without iCloud) cannot move anywhere, not even with Hop. You get steps to create them again on your new computer.",
    )
}

pub struct PasskeysVerzamelaar;

impl Verzamelaar for PasskeysVerzamelaar {
    fn naam(&self) -> &'static str {
        "passkeys"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let b = vaststellen(omg);
        let mut grootte = 0;
        for d in &b.databases {
            if let Database::Mee { rel, .. } = d {
                grootte += onder(&omg.thuis, rel).metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
        let n_db = b.databases.iter().filter(|d| matches!(d, Database::Mee { .. })).count();
        Ok(vec![Onderdeel {
            id: ID.into(),
            soort: Soort::Sleutels,
            naam: t("Passkeys en wachtwoordbeheer", "Passkeys and password managers"),
            uitleg: Some(samenvatting(&b)),
            grootte,
            aantal: (n_db > 0).then_some(n_db as u64),
            standaard_aan: true,
            hoort_bij: None,
            naar_mac: Dekking::Deels(chip_uitleg()),
            naar_windows: Dekking::Deels(chip_uitleg()),
            icoon: None,
            vraagt: vec![],
            sluit_eerst: vec![],
            meta: serde_json::to_value(&b)?,
        }])
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let b: Bevindingen = serde_json::from_value(o.meta.clone()).unwrap_or_else(|_| vaststellen(omg));
        let mut b = b;
        let mut grootte = 0;
        for d in b.databases.iter_mut() {
            if pak.geannuleerd() {
                bail!("geannuleerd");
            }
            if let Database::Mee { naam, rel, bestand } = d {
                let bron = onder(&omg.thuis, rel);
                match pak.bestand(bestand, &bron) {
                    Ok(()) => grootte += bron.metadata().map(|m| m.len()).unwrap_or(0),
                    Err(_) => *d = Database::Buiten { naam: naam.clone(), pad: bron.to_string_lossy().into_owned() },
                }
            }
        }
        pak.gegevens("bevindingen.json", &serde_json::to_vec_pretty(&b)?)?;
        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: o.soort,
            naam: o.naam.clone(),
            code: CODE.into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte,
            meta: serde_json::json!({ "os": b.os }),
        })
    }
}

fn stap(nl: String, en: String, open: Option<&str>, knop: Option<(&str, &str)>) -> Stap {
    Stap { tekst: t(&nl, &en), open: open.map(String::from), knop: knop.map(|(n, e)| t(n, e)) }
}

/// Een pad onder de thuismap van het doel; op een ander OS komen bestanden uit
/// Library of AppData in Documenten terecht.
fn doel_rel(rel: &str, bron: Os, doel: Os) -> Option<String> {
    let delen: Vec<&str> = rel.split('/').filter(|d| !d.is_empty()).collect();
    if delen.is_empty() || Path::new(rel).components().any(|c| matches!(c, Component::ParentDir)) || delen.contains(&"..") {
        return None;
    }
    if bron != doel && matches!(delen[0], "Library" | "AppData") {
        return Some(format!("Documents/{}", delen[delen.len() - 1]));
    }
    Some(delen.join("/"))
}

fn map_naam(m: &str) -> (&'static str, &'static str) {
    match m {
        "Desktop" => ("Bureaublad", "Desktop"),
        "Documents" => ("Documenten", "Documents"),
        "Downloads" => ("Downloads", "Downloads"),
        "Pictures" => ("Afbeeldingen", "Pictures"),
        "Music" => ("Muziek", "Music"),
        "Movies" => ("Films", "Movies"),
        _ => ("Video's", "Videos"),
    }
}

pub struct PasskeysHersteller;

impl Hersteller for PasskeysHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &[CODE]
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let b: Bevindingen = serde_json::from_slice(&fs::read(map.join("bevindingen.json"))?)?;
        let bron = if b.os == "windows" { Os::Windows } else { Os::Mac };
        let doel = h.doel.os;
        let mut u = Uitkomst::gelukt(&inhoud.id);

        // 1. iCloud-sleutelhanger.
        match (b.icloud_sleutelhanger, doel) {
            (Some(true), Os::Mac) => u.handmatig.push(stap(
                "Log in bij iCloud met dezelfde Apple Account en zet Wachtwoorden en sleutelhanger aan. Je wachtwoorden en passkeys komen dan vanzelf terug.".into(),
                "Sign in to iCloud with the same Apple Account and turn on Passwords and Keychain. Your passwords and passkeys then come back by themselves.".into(),
                Some("x-apple.systempreferences:com.apple.systempreferences.AppleIDSettings"),
                Some(("Open iCloud-instellingen", "Open iCloud settings")),
            )),
            (Some(true), Os::Windows) => u.handmatig.push(stap(
                "Je wachtwoorden staan in iCloud-sleutelhanger. Op Windows gebruik je ze met de app iCloud voor Windows: log in en zet Wachtwoorden aan.".into(),
                "Your passwords are in iCloud Keychain. On Windows you use them with the iCloud for Windows app: sign in and turn on Passwords.".into(),
                Some("https://apps.microsoft.com/detail/9pktq5699m62"),
                Some(("Download iCloud voor Windows", "Download iCloud for Windows")),
            )),
            (Some(false), Os::Mac) => u.handmatig.push(stap(
                "iCloud-sleutelhanger stond uit op je oude Mac. Zet hem daar aan (Systeeminstellingen, je naam, iCloud, Wachtwoorden) en log op je nieuwe Mac in bij iCloud: dan komen ook je passkeys mee.".into(),
                "iCloud Keychain was off on your old Mac. Turn it on there (System Settings, your name, iCloud, Passwords) and sign in to iCloud on your new Mac: then your passkeys come along too.".into(),
                Some("x-apple.systempreferences:com.apple.systempreferences.AppleIDSettings"),
                Some(("Open iCloud-instellingen", "Open iCloud settings")),
            )),
            _ => {}
        }

        // 2. Browsers met een account.
        for a in &b.browsers {
            let sync_nl = if a.sync { "" } else { " en zet synchroniseren aan" };
            let sync_en = if a.sync { "" } else { " and turn on sync" };
            match a.id.as_str() {
                "chrome" => u.handmatig.push(stap(
                    format!("Log in bij Google Chrome met je Google-account{sync_nl}. Wachtwoorden en passkeys uit Google Wachtwoordmanager komen dan vanzelf terug."),
                    format!("Sign in to Google Chrome with your Google account{sync_en}. Passwords and passkeys from Google Password Manager then come back by themselves."),
                    Some("https://passwords.google.com/"),
                    Some(("Open Google Wachtwoordmanager", "Open Google Password Manager")),
                )),
                _ => u.handmatig.push(stap(
                    format!("Log in bij {} met je Microsoft-account{sync_nl}. Je opgeslagen wachtwoorden komen dan terug.", a.naam),
                    format!("Sign in to {} with your Microsoft account{sync_en}. Your saved passwords then come back.", a.naam),
                    None,
                    None,
                )),
            }
        }

        // 3. Wachtwoordbeheerders met een online kluis.
        for id in &b.beheerders {
            let Some(m) = beheerder(id) else { continue };
            if !m.online {
                continue;
            }
            u.handmatig.push(stap(
                format!("Log in bij {}. Je kluis staat online en komt dan vanzelf terug. {}", m.naam, m.inlog.0),
                format!("Sign in to {}. Your vault is online and comes back by itself. {}", m.naam, m.inlog.1),
                Some(m.knop.0),
                Some((m.knop.1, m.knop.2)),
            ));
        }

        // 4. Databasebestanden van KeePassXC en KeePass.
        let programma = if b.beheerders.iter().any(|x| x == "keepassxc") || doel == Os::Mac { "KeePassXC" } else { "KeePass" };
        let mut niet_gezet = false;
        for d in &b.databases {
            match d {
                Database::Mee { naam, rel, bestand } => {
                    let Some(r) = doel_rel(rel, bron, doel) else {
                        niet_gezet = true;
                        continue;
                    };
                    let doelpad = onder(&h.thuis, &r);
                    let bronpad = map.join(crate::pak::veilig_relatief(bestand)?);
                    if doelpad.exists() {
                        u.regels.push(t(&format!("{naam} stond er al en is niet veranderd"), &format!("{naam} was already there and was left alone")));
                    } else if h.plaats(&bronpad, &doelpad).is_ok() {
                        u.regels.push(t(&format!("Database {naam} gezet"), &format!("Database {naam} restored")));
                        u.handmatig.push(stap(
                            format!("Open {} in {programma} met je hoofdwachtwoord. Gebruik je ook een sleutelbestand, neem dat dan zelf mee.", doelpad.display()),
                            format!("Open {} in {programma} with your master password. If you also use a key file, bring it along yourself.", doelpad.display()),
                            None,
                            None,
                        ));
                    } else {
                        niet_gezet = true;
                    }
                }
                Database::InMap { naam, map: m } => {
                    let (nl, en) = map_naam(m);
                    u.regels.push(t(&format!("Database {naam} komt mee met je map {nl} (als die aan staat)"), &format!("Database {naam} comes along with your {en} folder (if it is selected)")));
                }
                Database::Cloud { naam } => {
                    u.regels.push(t(&format!("Database {naam} staat in een cloudmap en komt daarmee terug"), &format!("Database {naam} is in a cloud folder and comes back with it")));
                }
                Database::Buiten { naam, pad } => {
                    niet_gezet = true;
                    u.handmatig.push(stap(
                        format!("Je database {naam} stond buiten je thuismap ({pad}). Neem dat bestand zelf mee, bijvoorbeeld op een USB-stick."),
                        format!("Your database {naam} was outside your home folder ({pad}). Bring that file along yourself, for example on a USB stick."),
                        None,
                        None,
                    ));
                }
            }
        }
        if niet_gezet {
            u.status = Status::Deels;
        }

        // 5. Passkeys in een beveiligingschip, en de chip op het nieuwe apparaat.
        let hello = b.windows_hello.clone().unwrap_or_default();
        let (open, knop) = match doel {
            Os::Mac => ("x-apple.systempreferences:com.apple.Touch-ID-Settings.extension", ("Open Touch ID-instellingen", "Open Touch ID settings")),
            Os::Windows => ("ms-settings:signinoptions", ("Open aanmeldingsopties", "Open sign-in options")),
        };
        let nieuw_nl = match doel {
            Os::Mac => "Stel op je nieuwe Mac Touch ID in",
            Os::Windows => "Stel op je nieuwe computer Windows Hello in",
        };
        let nieuw_en = match doel {
            Os::Mac => "Set up Touch ID on your new Mac",
            Os::Windows => "Set up Windows Hello on your new computer",
        };
        let maak = (
            "log bij elke site in met je wachtwoord of een code en kies daar Passkey maken. Haal daarna de oude passkey weg in de instellingen van die site.",
            "sign in to each site with your password or a code and choose Create passkey there. Then remove the old passkey in that site's settings.",
        );
        if bron == Os::Windows {
            let wat_nl = if hello.passkeys > 0 { format!("Je {} passkeys in Windows Hello", hello.passkeys) } else { "Passkeys in Windows Hello".into() };
            let wat_en = if hello.passkeys > 0 { format!("Your {} passkeys in Windows Hello", hello.passkeys) } else { "Passkeys in Windows Hello".into() };
            if hello.passkeys > 0 {
                u.status = Status::Deels;
            }
            u.handmatig.push(stap(
                format!("{wat_nl} kunnen nergens heen, ook niet met Hop: ze zitten vast in de beveiligingschip van je oude computer, zodat niemand ze kan kopiëren. {nieuw_nl}, {}", maak.0),
                format!("{wat_en} cannot move anywhere, not even with Hop: they are locked in the security chip of your old computer, so nobody can copy them. {nieuw_en}, {}", maak.1),
                Some(open),
                Some(knop),
            ));
        } else {
            u.handmatig.push(stap(
                format!(
                    "Vingerafdrukken en passkeys die alleen in de chip van je oude Mac staan (niet in iCloud-sleutelhanger) kunnen nergens heen, ook niet met Hop. {nieuw_nl}. Mist er een passkey, {}",
                    maak.0
                ),
                format!("Fingerprints and passkeys that only live in your old Mac's chip (not in iCloud Keychain) cannot move anywhere, not even with Hop. {nieuw_en}. If a passkey is missing, {}", maak.1),
                Some(open),
                Some(knop),
            ));
        }
        Ok(u)
    }
}
