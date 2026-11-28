//! Bladwijzers kruislings: uit Safari of een browser die op het doel niet bestaat,
//! naar de standaardbrowser van het doel.
//!
//! - Standaardbrowser uit de Chromium-familie: een map "Uit <bron>" in de
//!   bladwijzerbalk van het eerste profiel (bestand `Bookmarks`, zonder checksum;
//!   Chromium rekent die zelf opnieuw uit).
//! - Anders (Firefox, Safari als doel): een HTML-bestand in Documenten plus een
//!   stap "Importeer in je browser".

use super::chromium::Browser;
use super::{onder, t};
use crate::herstel::Herstel;
use crate::model::{OnderdeelInhoud, Os, Stap, Status, Uitkomst};
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Knoop {
    Map { titel: String, kinderen: Vec<Knoop> },
    Link { titel: String, url: String },
}

impl Knoop {
    pub fn aantal_links(knopen: &[Knoop]) -> u64 {
        knopen
            .iter()
            .map(|k| match k {
                Knoop::Link { .. } => 1,
                Knoop::Map { kinderen, .. } => Knoop::aantal_links(kinderen),
            })
            .sum()
    }
}

// ── Chromium ──

fn chromium_knoop(v: &Value) -> Option<Knoop> {
    let titel = v.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
    match v.get("type").and_then(|t| t.as_str()) {
        Some("url") => Some(Knoop::Link { titel, url: v.get("url")?.as_str()?.to_string() }),
        Some("folder") => Some(Knoop::Map {
            titel,
            kinderen: v.get("children").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(chromium_knoop).collect()).unwrap_or_default(),
        }),
        _ => None,
    }
}

/// Bladwijzers uit een Chromium-`Bookmarks`-bestand: balk, overige, mobiel.
pub fn uit_chromium(json: &Value) -> Vec<Knoop> {
    let mut uit = vec![];
    for (wortel, nl) in [("bookmark_bar", "Bladwijzerbalk"), ("other", "Andere bladwijzers"), ("synced", "Mobiel")] {
        if let Some(Knoop::Map { kinderen, .. }) = json.pointer(&format!("/roots/{wortel}")).and_then(chromium_knoop) {
            if kinderen.is_empty() {
                continue;
            }
            if wortel == "bookmark_bar" {
                uit.extend(kinderen);
            } else {
                uit.push(Knoop::Map { titel: nl.into(), kinderen });
            }
        }
    }
    uit
}

fn guid() -> String {
    let mut b = [0u8; 16];
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, &mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

/// Tijd zoals Chromium hem opslaat: microseconden sinds 1601.
fn chromium_tijd() -> String {
    let us = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros()).unwrap_or(0);
    (us + 11_644_473_600_000_000).to_string()
}

fn hoogste_id(v: &Value) -> u64 {
    let eigen = v.get("id").and_then(|i| i.as_str()).and_then(|s| s.parse().ok()).unwrap_or(0);
    let kind = match v {
        Value::Object(o) => o.values().map(hoogste_id).max().unwrap_or(0),
        Value::Array(a) => a.iter().map(hoogste_id).max().unwrap_or(0),
        _ => 0,
    };
    eigen.max(kind)
}

fn naar_chromium_knoop(k: &Knoop, volgende: &mut u64, tijd: &str) -> Value {
    *volgende += 1;
    let id = volgende.to_string();
    match k {
        Knoop::Link { titel, url } => json!({"date_added": tijd, "guid": guid(), "id": id, "name": titel, "type": "url", "url": url}),
        Knoop::Map { titel, kinderen } => {
            let k: Vec<Value> = kinderen.iter().map(|c| naar_chromium_knoop(c, volgende, tijd)).collect();
            json!({"children": k, "date_added": tijd, "date_modified": tijd, "guid": guid(), "id": id, "name": titel, "type": "folder"})
        }
    }
}

fn lege_chromium() -> Value {
    let wortel = |id: &str, naam: &str| json!({"children": [], "date_added": chromium_tijd(), "date_modified": "0", "id": id, "name": naam, "type": "folder"});
    json!({"roots": {"bookmark_bar": wortel("1", "Bookmarks bar"), "other": wortel("2", "Other bookmarks"), "synced": wortel("3", "Mobile bookmarks")}, "version": 1})
}

/// Voeg `knopen` als map `titel` toe aan de bladwijzerbalk in `json`.
pub fn voeg_toe_aan_chromium(json: &mut Value, titel: &str, knopen: &[Knoop]) -> Result<()> {
    if json.pointer("/roots/bookmark_bar/children").and_then(|c| c.as_array()).is_none() {
        *json = lege_chromium();
    }
    let mut volgende = hoogste_id(json);
    let tijd = chromium_tijd();
    let map = naar_chromium_knoop(&Knoop::Map { titel: titel.into(), kinderen: knopen.to_vec() }, &mut volgende, &tijd);
    json.pointer_mut("/roots/bookmark_bar/children")
        .and_then(|c| c.as_array_mut())
        .ok_or_else(|| anyhow!("bladwijzerbalk ontbreekt"))?
        .push(map);
    if let Some(o) = json.as_object_mut() {
        o.remove("checksum");
    }
    Ok(())
}

// ── Safari ──

fn safari_knoop(v: &plist::Value) -> Option<Knoop> {
    let d = v.as_dictionary()?;
    match d.get("WebBookmarkType").and_then(|t| t.as_string()) {
        Some("WebBookmarkTypeLeaf") => {
            let url = d.get("URLString")?.as_string()?.to_string();
            let titel = d
                .get("URIDictionary")
                .and_then(|u| u.as_dictionary())
                .and_then(|u| u.get("title"))
                .and_then(|t| t.as_string())
                .unwrap_or(&url)
                .to_string();
            Some(Knoop::Link { titel, url })
        }
        Some("WebBookmarkTypeList") => {
            let titel = d.get("Title").and_then(|t| t.as_string()).unwrap_or_default();
            let titel = match titel {
                "BookmarksBar" => "Favorieten".to_string(),
                "BookmarksMenu" => "Bladwijzermenu".to_string(),
                "com.apple.ReadingList" => "Leeslijst".to_string(),
                x => x.to_string(),
            };
            if titel == "History" {
                return None;
            }
            let kinderen: Vec<Knoop> = d.get("Children").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(safari_knoop).collect()).unwrap_or_default();
            Some(Knoop::Map { titel, kinderen })
        }
        _ => None,
    }
}

/// Bladwijzers en leeslijst uit Safari's `Bookmarks.plist`.
pub fn uit_safari(pad: &Path) -> Result<Vec<Knoop>> {
    let v = plist::Value::from_file(pad)?;
    match safari_knoop(&v) {
        Some(Knoop::Map { kinderen, .. }) => Ok(kinderen.into_iter().filter(|k| !matches!(k, Knoop::Map { kinderen, .. } if kinderen.is_empty())).collect()),
        _ => Ok(vec![]),
    }
}

// ── HTML (Netscape-formaat, leest elke browser in) ──

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn html_knopen(k: &[Knoop], diepte: usize, uit: &mut String) {
    let ins = "    ".repeat(diepte);
    for n in k {
        match n {
            Knoop::Link { titel, url } => uit.push_str(&format!("{ins}<DT><A HREF=\"{}\">{}</A>\n", esc(url), esc(titel))),
            Knoop::Map { titel, kinderen } => {
                uit.push_str(&format!("{ins}<DT><H3>{}</H3>\n{ins}<DL><p>\n", esc(titel)));
                html_knopen(kinderen, diepte + 1, uit);
                uit.push_str(&format!("{ins}</DL><p>\n"));
            }
        }
    }
}

pub fn naar_html(knopen: &[Knoop]) -> String {
    let mut s = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n",
    );
    html_knopen(knopen, 1, &mut s);
    s.push_str("</DL><p>\n");
    s
}

// ── Standaardbrowser ──

/// Windows: welke browser opent https-links? Leest de ProgId uit het register.
pub fn standaard_windows(h: &Herstel) -> Option<&'static str> {
    let r = h
        .uitvoerder
        .draai("reg", &["query", r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice", "/v", "ProgId"], None)
        .ok()?;
    let tekst = r.tekst();
    let progid = tekst.lines().find(|l| l.contains("ProgId"))?.split_whitespace().last()?.to_string();
    let p = progid.to_lowercase();
    Some(if p.starts_with("chromehtml") {
        "chrome"
    } else if p.starts_with("msedgehtm") {
        "edge"
    } else if p.starts_with("bravehtml") {
        "brave"
    } else if p.starts_with("vivaldihtm") {
        "vivaldi"
    } else if p.starts_with("opera") {
        "opera"
    } else if p.starts_with("firefox") {
        "firefox"
    } else {
        return None;
    })
}

/// Zet bladwijzers van `bron_naam` in de standaardbrowser van het doel.
pub fn naar_standaard(id: &str, knopen: &[Knoop], bron_naam: &str, h: &mut Herstel) -> Result<Uitkomst> {
    let mut u = Uitkomst::gelukt(id);
    let n = Knoop::aantal_links(knopen);
    if n == 0 {
        u.status = Status::Overgeslagen;
        u.regels.push(t("Geen bladwijzers gevonden", "No bookmarks found"));
        return Ok(u);
    }
    let titel = format!("Uit {bron_naam}");
    let doel_id = match h.doel.os {
        Os::Windows => standaard_windows(h).or(Some("edge")),
        Os::Mac => None,
    };
    if let Some(b) = doel_id.and_then(Browser::op_id) {
        if let Some(map) = b.map(h.doel.os, &h.thuis) {
            let profiel = super::chromium::profielen(&map).into_iter().next().map(|p| p.0).unwrap_or_else(|| "Default".into());
            let pad = if profiel.is_empty() { map.join("Bookmarks") } else { map.join(&profiel).join("Bookmarks") };
            let mut json: Value = fs::read(&pad).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or(Value::Null);
            voeg_toe_aan_chromium(&mut json, &titel, knopen)?;
            h.schrijf(&pad, &serde_json::to_vec_pretty(&json)?)?;
            u.regels.push(t(
                &format!("{n} bladwijzers in {} gezet, in de map \"{titel}\"", b.naam),
                &format!("{n} bookmarks added to {}, in the folder \"{titel}\"", b.naam),
            ));
            u.handmatig.push(Stap {
                tekst: t(
                    &format!("Was {} open? Sluit en open hem opnieuw om de bladwijzers te zien.", b.naam),
                    &format!("Was {} open? Close and reopen it to see the bookmarks.", b.naam),
                ),
                open: None,
                knop: None,
            });
            return Ok(u);
        }
    }
    // Geen Chromium-browser als standaard: een bestand om te importeren.
    let docs = match h.doel.os {
        Os::Windows => onder(&h.thuis, "Documents"),
        Os::Mac => onder(&h.thuis, "Documents"),
    };
    let pad = docs.join(format!("Bladwijzers uit {bron_naam}.html"));
    h.schrijf(&pad, naar_html(knopen).as_bytes())?;
    u.status = Status::Deels;
    u.regels.push(t(&format!("{n} bladwijzers bewaard in Documenten"), &format!("{n} bookmarks saved in Documents")));
    u.handmatig.push(Stap {
        tekst: t(
            &format!("Importeer \"Bladwijzers uit {bron_naam}.html\" (in Documenten) in je browser: Bladwijzers, Importeren, HTML-bestand."),
            &format!("Import \"Bladwijzers uit {bron_naam}.html\" (in Documents) in your browser: Bookmarks, Import, HTML file."),
        ),
        open: Some(format!("file://{}", pad.to_string_lossy().replace('\\', "/"))),
        knop: Some(t("Toon bestand", "Show file")),
    });
    Ok(u)
}

/// Een Chromium-browser die op het doel niet bestaat (Arc naar Windows).
pub fn chromium_naar_standaard(inhoud: &OnderdeelInhoud, data: &Path, naam: &str, h: &mut Herstel) -> Result<Uitkomst> {
    let mut knopen = vec![];
    for p in super::chromium::profielen(data) {
        let pad = if p.0.is_empty() { data.join("Bookmarks") } else { data.join(&p.0).join("Bookmarks") };
        if let Some(v) = fs::read(&pad).ok().and_then(|d| serde_json::from_slice::<Value>(&d).ok()) {
            knopen.extend(uit_chromium(&v));
        }
    }
    let mut u = naar_standaard(&inhoud.id, &knopen, naam, h)?;
    if u.status == Status::Gelukt {
        u.status = Status::Deels;
    }
    u.regels.push(t(
        &format!("Ingelogde sites en wachtwoorden van {naam} gaan niet mee naar dit apparaat"),
        &format!("Signed-in sites and passwords from {naam} cannot move to this device"),
    ));
    Ok(u)
}
