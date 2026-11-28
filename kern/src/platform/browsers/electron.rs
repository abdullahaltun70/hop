//! `sleutels:<app>`: de sleutel waarmee een Electron- of Chromium-app (Slack,
//! Discord, VS Code, Notion, ...) haar inlog versleutelt. Stroom A zet de gegevens
//! van de app over; zonder deze sleutel is de app daarna uitgelogd.
//!
//! Mac: het item "<App> Safe Storage" uit de sleutelhanger (naam en account komen
//! uit de lijst zelf, niet uit een aanname). Windows: `os_crypt.encrypted_key` in
//! `%APPDATA%\<App>\Local State`, na DPAPI. Op het doel draait deze hersteller na
//! stroom A (volgorde AppGegevens, Browsers, Sleutels), dus `Local State` van de
//! app staat er dan al; wij zetten alleen de sleutel erin.

use super::chromium::BROWSERS;
use super::dpapi_win::{sleutel_in_local_state, sleutel_uit_local_state};
use super::generiek::sleutelhanger_pad;
use super::sleutelhanger_mac::Sleutelhanger;
use super::{bron_os, meta_str, onder, os_str, slak, t, Diensten};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Status, Toestemming, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::{anyhow, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Bekende apps: naam in "<naam> Safe Storage", cask-token, app-bundel, map in
/// %APPDATA%, procesnamen.
pub struct App {
    pub naam: &'static str,
    pub cask: &'static str,
    pub titel: &'static str,
    pub mac_app: &'static str,
    pub win_map: &'static str,
    pub mac_proces: &'static str,
    pub win_proces: &'static str,
}

pub const APPS: &[App] = &[
    App { naam: "Slack", cask: "slack", titel: "Slack", mac_app: "Slack.app", win_map: "Slack", mac_proces: "Slack", win_proces: "slack" },
    App { naam: "discord", cask: "discord", titel: "Discord", mac_app: "Discord.app", win_map: "discord", mac_proces: "Discord", win_proces: "Discord" },
    App { naam: "Notion", cask: "notion", titel: "Notion", mac_app: "Notion.app", win_map: "Notion", mac_proces: "Notion", win_proces: "Notion" },
    App { naam: "Code", cask: "visual-studio-code", titel: "Visual Studio Code", mac_app: "Visual Studio Code.app", win_map: "Code", mac_proces: "Code", win_proces: "Code" },
    App { naam: "Cursor", cask: "cursor", titel: "Cursor", mac_app: "Cursor.app", win_map: "Cursor", mac_proces: "Cursor", win_proces: "Cursor" },
    App { naam: "Windsurf", cask: "windsurf", titel: "Windsurf", mac_app: "Windsurf.app", win_map: "Windsurf", mac_proces: "Windsurf", win_proces: "Windsurf" },
    App { naam: "Microsoft Teams", cask: "microsoft-teams", titel: "Microsoft Teams", mac_app: "Microsoft Teams.app", win_map: "Microsoft Teams", mac_proces: "Microsoft Teams", win_proces: "ms-teams" },
    App { naam: "Spotify", cask: "spotify", titel: "Spotify", mac_app: "Spotify.app", win_map: "Spotify", mac_proces: "Spotify", win_proces: "Spotify" },
    App { naam: "Figma", cask: "figma", titel: "Figma", mac_app: "Figma.app", win_map: "Figma", mac_proces: "Figma", win_proces: "Figma" },
    App { naam: "WhatsApp", cask: "whatsapp", titel: "WhatsApp", mac_app: "WhatsApp.app", win_map: "WhatsApp", mac_proces: "WhatsApp", win_proces: "WhatsApp" },
    App { naam: "Signal", cask: "signal", titel: "Signal", mac_app: "Signal.app", win_map: "Signal", mac_proces: "Signal", win_proces: "Signal" },
    App { naam: "Obsidian", cask: "obsidian", titel: "Obsidian", mac_app: "Obsidian.app", win_map: "obsidian", mac_proces: "Obsidian", win_proces: "Obsidian" },
    App { naam: "Postman", cask: "postman", titel: "Postman", mac_app: "Postman.app", win_map: "Postman", mac_proces: "Postman", win_proces: "Postman" },
    App { naam: "Claude", cask: "claude", titel: "Claude", mac_app: "Claude.app", win_map: "Claude", mac_proces: "Claude", win_proces: "claude" },
    App { naam: "Linear", cask: "linear-linear", titel: "Linear", mac_app: "Linear.app", win_map: "Linear", mac_proces: "Linear", win_proces: "Linear" },
    App { naam: "Loom", cask: "loom", titel: "Loom", mac_app: "Loom.app", win_map: "Loom", mac_proces: "Loom", win_proces: "Loom" },
    App { naam: "Element", cask: "element", titel: "Element", mac_app: "Element.app", win_map: "Element", mac_proces: "Element", win_proces: "Element" },
    App { naam: "GitHub Desktop", cask: "github", titel: "GitHub Desktop", mac_app: "GitHub Desktop.app", win_map: "GitHub Desktop", mac_proces: "GitHub Desktop", win_proces: "GitHubDesktop" },
];

/// Eigen kluis of geen Electron-inlog: niet aanraken.
const NIET: &[&str] = &["1Password", "1Password 7", "Bitwarden", "Endpoint Verification"];

fn app_op_naam(n: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.naam.eq_ignore_ascii_case(n))
}

fn app_op_map(n: &str) -> Option<&'static App> {
    APPS.iter().find(|a| a.win_map.eq_ignore_ascii_case(n))
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "soort", rename_all = "snake_case")]
enum Geheim {
    Mac { dienst: String, account: String, wachtwoord: String },
    Windows { map: String, sleutel: String },
}

fn niet_kruislings() -> Dekking {
    Dekking::Niet(t(
        "De inlog van deze app gaat niet tussen Mac en Windows. Log in de app opnieuw in.",
        "This app's sign-in cannot move between Mac and Windows. Sign in to the app again.",
    ))
}

fn onderdeel(id: String, titel: &str, cask: Option<&str>, os: Os, meta: serde_json::Value, proces: &str) -> Onderdeel {
    Onderdeel {
        id,
        soort: Soort::Sleutels,
        naam: t(&format!("Inlog van {titel}"), &format!("{titel} sign-in")),
        uitleg: Some(t("Zodat je ingelogd blijft", "So you stay signed in")),
        grootte: 0,
        aantal: None,
        standaard_aan: true,
        hoort_bij: cask.map(|c| crate::platform::apps::app_id(Some(c), c)),
        naar_mac: if os == Os::Mac { Dekking::Volledig } else { niet_kruislings() },
        naar_windows: if os == Os::Windows { Dekking::Volledig } else { niet_kruislings() },
        icoon: None,
        vraagt: if os == Os::Mac { vec![Toestemming::Sleutelhanger { aantal: 1 }] } else { vec![] },
        sluit_eerst: vec![proces.to_string()],
        meta,
    }
}

pub struct ElectronVerzamelaar {
    pub d: Diensten,
}

impl Verzamelaar for ElectronVerzamelaar {
    fn naam(&self) -> &'static str {
        "electron"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let mut uit = vec![];
        match omg.apparaat.os {
            Os::Mac => {
                let kc = Sleutelhanger::new(omg.uitvoerder.as_ref(), sleutelhanger_pad(&self.d, &omg.thuis));
                let Ok(items) = kc.lijst() else { return Ok(vec![]) };
                let mut gezien = std::collections::HashSet::new();
                for i in items {
                    let Some(naam) = i.dienst.strip_suffix(" Safe Storage") else { continue };
                    if BROWSERS.iter().any(|b| b.mac_dienst == i.dienst) || NIET.contains(&naam) {
                        continue;
                    }
                    let app = app_op_naam(naam);
                    // Niet in onze lijst: de catalogus kent de app vaak wel ("logioptionsplus"
                    // is Logi Options+), zodat de inlog onder de juiste app hangt.
                    let cat = if app.is_none() { crate::catalogus::zoek_mac(None, &format!("{naam}.app")) } else { None };
                    let sleutel = app.map(|a| a.cask.to_string()).or_else(|| cat.map(|c| c.sleutel.clone()));
                    let id = format!("sleutels:{}", crate::platform::apps::app_id(sleutel.as_deref(), naam).trim_start_matches("app:"));
                    if !gezien.insert(id.clone()) {
                        continue;
                    }
                    let titel = app.map(|a| a.titel).or_else(|| cat.map(|c| c.naam.as_str())).unwrap_or(naam);
                    let proces = app.map(|a| a.mac_proces).unwrap_or(naam);
                    let meta = serde_json::json!({
                        "dienst": i.dienst, "account": i.account, "naam": naam,
                        "mac_app": app.map(|a| a.mac_app.to_string()).unwrap_or_else(|| format!("{naam}.app")),
                        "proces_mac": proces, "proces_win": app.map(|a| a.win_proces).unwrap_or(naam),
                    });
                    uit.push(onderdeel(id, titel, sleutel.as_deref(), Os::Mac, meta, proces));
                }
            }
            Os::Windows => {
                let roaming = onder(&omg.thuis, "AppData/Roaming");
                let Ok(rd) = fs::read_dir(&roaming) else { return Ok(vec![]) };
                let mut mappen: Vec<String> = rd.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
                mappen.sort();
                for m in mappen {
                    let ls = roaming.join(&m).join("Local State");
                    let Some(v) = fs::read(&ls).ok().and_then(|d| serde_json::from_slice::<serde_json::Value>(&d).ok()) else { continue };
                    if v.pointer("/os_crypt/encrypted_key").is_none() || NIET.contains(&m.as_str()) {
                        continue;
                    }
                    // Opera staat ook in Roaming, maar is een browser.
                    if m.starts_with("Opera Software") {
                        continue;
                    }
                    let app = app_op_map(&m);
                    let cat = if app.is_none() { crate::catalogus::zoek_windows(None, &m) } else { None };
                    let sleutel = app.map(|a| a.cask.to_string()).or_else(|| cat.map(|c| c.sleutel.clone()));
                    let id = format!("sleutels:{}", crate::platform::apps::app_id(sleutel.as_deref(), &m).trim_start_matches("app:"));
                    let titel = app.map(|a| a.titel).or_else(|| cat.map(|c| c.naam.as_str())).unwrap_or(&m);
                    let proces = app.map(|a| a.win_proces).unwrap_or(&m);
                    let meta = serde_json::json!({
                        "map": m, "naam": app.map(|a| a.naam).unwrap_or(&m),
                        "proces_mac": app.map(|a| a.mac_proces).unwrap_or(&m), "proces_win": proces,
                    });
                    uit.push(onderdeel(id, titel, sleutel.as_deref(), Os::Windows, meta, proces));
                }
            }
        }
        Ok(uit)
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let geheim = match omg.apparaat.os {
            Os::Mac => {
                let dienst = meta_str(&o.meta, "dienst").ok_or_else(|| anyhow!("geen dienst"))?;
                let account = meta_str(&o.meta, "account").unwrap_or_default();
                if omg.proef {
                    None
                } else {
                    let kc = Sleutelhanger::new(omg.uitvoerder.as_ref(), sleutelhanger_pad(&self.d, &omg.thuis));
                    let w = kc.lees(dienst, Some(account))?;
                    Some(Geheim::Mac { dienst: dienst.into(), account: account.into(), wachtwoord: B64.encode(w) })
                }
            }
            Os::Windows => {
                let m = meta_str(&o.meta, "map").ok_or_else(|| anyhow!("geen map"))?;
                let ls: serde_json::Value = serde_json::from_slice(&fs::read(onder(&omg.thuis, "AppData/Roaming").join(m).join("Local State"))?)?;
                let k = sleutel_uit_local_state(&ls, self.d.dpapi.as_ref())?.ok_or_else(|| anyhow!("geen sleutel"))?;
                Some(Geheim::Windows { map: m.into(), sleutel: B64.encode(k) })
            }
        };
        if let Some(g) = &geheim {
            pak.gegevens("geheim.json", &serde_json::to_vec(g)?)?;
        }
        let mut meta = o.meta.clone();
        if let Some(obj) = meta.as_object_mut() {
            obj.insert("os".into(), os_str(omg.apparaat.os).into());
        }
        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: Soort::Sleutels,
            naam: o.naam.clone(),
            code: "sleutels.app".into(),
            map: onderdeel_map(&o.id),
            hoort_bij: o.hoort_bij.clone(),
            grootte: 0,
            meta,
        })
    }
}

pub struct ElectronHersteller {
    pub d: Diensten,
}

impl Hersteller for ElectronHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["sleutels.app"]
    }

    fn sluit_eerst(&self, inhoud: &OnderdeelInhoud) -> Vec<String> {
        let k = if Os::huidig() == Os::Mac { "proces_mac" } else { "proces_win" };
        meta_str(&inhoud.meta, k).map(|p| vec![p.to_string()]).unwrap_or_default()
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let mut u = Uitkomst::gelukt(&inhoud.id);
        let naam = meta_str(&inhoud.meta, "naam").unwrap_or("de app").to_string();
        if bron_os(&inhoud.meta) != h.doel.os {
            u.status = Status::Overgeslagen;
            u.regels.push(t(
                &format!("De inlog van {naam} gaat niet tussen Mac en Windows; log opnieuw in"),
                &format!("{naam} sign-in cannot move between Mac and Windows; sign in again"),
            ));
            return Ok(u);
        }
        let Some(geheim) = fs::read(map.join("geheim.json")).ok().and_then(|d| serde_json::from_slice::<Geheim>(&d).ok()) else {
            u.status = Status::Mislukt;
            u.regels.push(t("De sleutel van het oude apparaat ontbreekt", "The key from the old device is missing"));
            return Ok(u);
        };
        match geheim {
            Geheim::Mac { dienst, account, wachtwoord } => {
                let kc = Sleutelhanger::new(h.uitvoerder.as_ref(), self.d.sleutelhanger.clone());
                if kc.bestaat(&dienst, Some(&account))? {
                    u.status = Status::Deels;
                    u.regels.push(t(
                        &format!("{naam} was op dit apparaat al gestart en heeft een eigen sleutel; log in {naam} opnieuw in"),
                        &format!("{naam} already ran on this device and has its own key; sign in to {naam} again"),
                    ));
                    return Ok(u);
                }
                let app = h.programmas.join(meta_str(&inhoud.meta, "mac_app").unwrap_or_default());
                let apps: Vec<&Path> = if app.extension().is_some() && app.exists() { vec![app.as_path()] } else { vec![] };
                kc.schrijf(&dienst, &account, Some(&dienst), &B64.decode(wachtwoord)?, &apps)?;
                let tegen = kc.verwijder_opdracht(&dienst, &account);
                let r: Vec<&str> = tegen.iter().map(|s| s.as_str()).collect();
                h.bij_terugdraaien("security", &r);
                u.regels.push(t(&format!("Sleutel van {naam} teruggezet"), &format!("{naam} key restored")));
            }
            Geheim::Windows { map: m, sleutel } => {
                let k: [u8; 32] = B64.decode(sleutel)?.as_slice().try_into().map_err(|_| anyhow!("sleutel heeft niet 32 bytes"))?;
                let dir = onder(&h.thuis, "AppData/Roaming").join(&m);
                if !dir.is_dir() {
                    u.status = Status::Overgeslagen;
                    u.regels.push(t(
                        &format!("De gegevens van {naam} staan hier niet; zet die ook over"),
                        &format!("{naam} data is not on this device; move it too"),
                    ));
                    return Ok(u);
                }
                let ls_pad = dir.join("Local State");
                let mut ls: serde_json::Value = fs::read(&ls_pad).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_else(|| serde_json::json!({}));
                sleutel_in_local_state(&mut ls, &k, self.d.dpapi.as_ref())?;
                h.schrijf(&ls_pad, &serde_json::to_vec(&ls)?)?;
                u.regels.push(t(&format!("Sleutel van {naam} teruggezet"), &format!("{naam} key restored")));
            }
        }
        Ok(u)
    }
}
