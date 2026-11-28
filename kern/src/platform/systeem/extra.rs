//! De bijzondere systeemonderdelen: achtergrond, lettertypen, tekstvervanging,
//! inlogonderdelen en standaardbrowser. Elk met eigen inpakken en neerzetten.

use super::gemeen::{mac_paneel, mac_versie, uit_hex, aantal, deels, inhoud, niet, onder, onderdeel, pad_tekst, pad_uit_url, powershell, ps_tekst, win_local, win_roaming, zet_dekking};
use super::instellingen::{niet_over, programma_op_doel};
use super::{defaults, register};
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Tekst, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::Omgeving;
use anyhow::{Context, Result};
use plist::{Dictionary, Value};
use serde_json::json;
use std::fs;
use std::path::{Path, PathBuf};

pub const DESKTOP: &str = r"HKCU\Control Panel\Desktop";
pub const FONTS: &str = r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts";
pub const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
pub const USERCHOICE: &str = r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice";
const LS_DOMEIN: &str = "com.apple.LaunchServices/com.apple.launchservices.secure";

/// (naam, Mac-bundel-id in kleine letters, begin van de Windows-ProgId)
pub const BROWSERS: &[(&str, &str, &str)] = &[
    ("Google Chrome", "com.google.chrome", "ChromeHTML"),
    ("Firefox", "org.mozilla.firefox", "FirefoxURL"),
    ("Microsoft Edge", "com.microsoft.edgemac", "MSEdgeHTM"),
    ("Brave", "com.brave.browser", "BraveHTML"),
    ("Opera", "com.operasoftware.opera", "OperaStable"),
    ("Vivaldi", "com.vivaldi.vivaldi", "VivaldiHTM"),
    ("Safari", "com.apple.safari", ""),
];

fn mac_index(thuis: &Path) -> PathBuf {
    thuis.join("Library/Application Support/com.apple.wallpaper/Store/Index.plist")
}

/// macOS 13 en ouder: de Dock bewaart de achtergrond in een kleine database.
fn mac_desktopdb(thuis: &Path) -> PathBuf {
    thuis.join("Library/Application Support/Dock/desktoppicture.db")
}

fn is_afbeelding(p: &Path) -> bool {
    matches!(
        p.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref(),
        Some("jpg" | "jpeg" | "png" | "heic" | "heif" | "tif" | "tiff" | "gif" | "bmp" | "webp")
    )
}

/// Achtergrond op macOS 11 tot en met 13: eerste bestaande afbeelding uit desktoppicture.db.
fn mac_achtergrond_oud(omg: &Omgeving) -> Option<PathBuf> {
    let db = mac_desktopdb(&omg.thuis);
    if !db.is_file() {
        return None;
    }
    let db_s = db.to_string_lossy().into_owned();
    let uit = omg.uitvoerder.draai("sqlite3", &["-readonly", &db_s, "select hex(value) from data"], None).ok()?;
    if !uit.ok() {
        return None;
    }
    let thuis = omg.apparaat.thuis.to_string_lossy().into_owned();
    uit.tekst().lines().filter_map(uit_hex).find_map(|v| {
        let v = v.strip_prefix("~/").map(|r| format!("{thuis}/{r}")).unwrap_or(v);
        let p = PathBuf::from(&v);
        // In tests is de thuismap nagemaakt: zelfde pad onder `omg.thuis`.
        let p = match p.strip_prefix(&omg.apparaat.thuis) {
            Ok(r) if omg.thuis != omg.apparaat.thuis => omg.thuis.join(r),
            _ => p,
        };
        (p.is_absolute() && is_afbeelding(&p) && p.is_file()).then_some(p)
    })
}

fn mac_fonts(thuis: &Path) -> PathBuf {
    thuis.join("Library").join("Fonts")
}

fn win_fonts(thuis: &Path) -> PathBuf {
    win_local(thuis).join("Microsoft").join("Windows").join("Fonts")
}

fn win_opstart(thuis: &Path) -> PathBuf {
    onder(&win_roaming(thuis), "Microsoft/Windows/Start Menu/Programs/Startup")
}

fn tekstvervanging_db(thuis: &Path) -> PathBuf {
    thuis.join("Library/KeyboardServices/TextReplacements.db")
}

/// Pad uit Windows-gegevens op deze thuismap afbeelden (in tests is de thuismap nagemaakt).
fn win_pad(pad: &str, omg: &Omgeving) -> PathBuf {
    let thuis = pad_tekst(&omg.apparaat.thuis, Os::Windows);
    let p = pad.replace('/', "\\");
    if !thuis.is_empty() && p.to_lowercase().starts_with(&thuis.to_lowercase()) {
        let rest = &p[thuis.len()..];
        return onder(&omg.thuis, &rest.replace('\\', "/"));
    }
    PathBuf::from(pad)
}

/// Achtergrond op de Mac: (afbeelding als die er is, provider).
pub fn mac_achtergrond(thuis: &Path) -> Option<(Option<PathBuf>, String)> {
    let data = fs::read(mac_index(thuis)).ok()?;
    let root = defaults::parse(&data)?;
    let alle = root.get("AllSpacesAndDisplays")?.as_dictionary()?;
    let deel = alle.get("Linked").or_else(|| alle.get("Desktop"))?.as_dictionary()?;
    let keus = deel.get("Content")?.as_dictionary()?.get("Choices")?.as_array()?.first()?.as_dictionary()?;
    let provider = keus.get("Provider").and_then(|v| v.as_string()).unwrap_or_default().to_string();
    let bestand = keus
        .get("Files")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|f| f.as_dictionary())
        .and_then(|f| f.get("relative"))
        .and_then(|v| v.as_string())
        .and_then(pad_uit_url)
        .filter(|p| p.is_file());
    Some((bestand, provider))
}

fn lettertype_soort(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn bestanden_in(map: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(map)
        .follow_links(false)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.') && e.file_name() != "desktop.ini")
        .map(|e| e.into_path())
        .collect()
}

fn tekstvervangingen(omg: &Omgeving) -> Option<Vec<serde_json::Value>> {
    let db = tekstvervanging_db(&omg.thuis);
    if !db.is_file() {
        return None;
    }
    // hex() en een gewone regel per item: werkt ook met de oude sqlite3 van macOS 11 (zonder -json).
    let sql = "select hex(ZSHORTCUT)||'|'||hex(coalesce(ZPHRASE,'')) from ZTEXTREPLACEMENTENTRY where coalesce(ZWASDELETED,0)=0 and ZSHORTCUT is not null";
    let db_s = db.to_string_lossy().into_owned();
    let uit = omg.uitvoerder.draai("sqlite3", &["-readonly", &db_s, sql], None).ok()?;
    if !uit.ok() {
        return None;
    }
    Some(
        uit.tekst()
            .lines()
            .filter_map(|l| {
                let (a, b) = l.split_once('|')?;
                Some(json!({ "shortcut": uit_hex(a)?, "phrase": uit_hex(b)? }))
            })
            .collect(),
    )
}

fn mac_standaardbrowser(omg: &Omgeving) -> Option<String> {
    let d = defaults::lees(omg.uitvoerder.as_ref(), LS_DOMEIN, false).ok()?;
    d.get("LSHandlers")?.as_array()?.iter().filter_map(|x| x.as_dictionary()).find_map(|x| {
        (x.get("LSHandlerURLScheme").and_then(|v| v.as_string()) == Some("https"))
            .then(|| x.get("LSHandlerRoleAll").and_then(|v| v.as_string()).map(|s| s.to_lowercase()))
            .flatten()
    })
}

fn browser_naam(bundel: Option<&str>, progid: Option<&str>) -> Option<(&'static str, &'static str, &'static str)> {
    BROWSERS.iter().copied().find(|(_, b, p)| bundel.is_some_and(|x| x.eq_ignore_ascii_case(b)) || progid.is_some_and(|x| !p.is_empty() && x.starts_with(p)))
}

/// Exe-pad uit een opdrachtregel uit de Run-sleutel.
pub fn exe_uit_regel(regel: &str) -> String {
    let r = regel.trim();
    if let Some(rest) = r.strip_prefix('"') {
        return rest.split('"').next().unwrap_or_default().to_string();
    }
    let laag = r.to_lowercase();
    match laag.find(".exe") {
        Some(i) => r[..i + 4].to_string(),
        None => r.split(' ').next().unwrap_or_default().to_string(),
    }
}

pub fn scan(omg: &Omgeving) -> Vec<Onderdeel> {
    let os = omg.apparaat.os;
    let mut uit = vec![];
    let thuis = &omg.thuis;
    let alleen_hier = |o: &mut Onderdeel, t: Dekking| match os {
        Os::Mac => o.naar_windows = t,
        Os::Windows => o.naar_mac = t,
    };
    let win = if os == Os::Windows { register::lees(omg.uitvoerder.as_ref(), &[DESKTOP, FONTS, RUN, USERCHOICE]).unwrap_or_default() } else { Default::default() };
    let win_waarde = |k: &str, n: &str| win.get(k).and_then(|l| l.iter().find(|w| w.n.eq_ignore_ascii_case(n))).map(|w| w.v.clone());

    // achtergrond
    let achter: Option<(Option<PathBuf>, bool)> = match os {
        Os::Mac => match mac_achtergrond(thuis) {
            Some((b, _)) => {
                let sys = b.is_none();
                Some((b, sys))
            }
            None => mac_achtergrond_oud(omg).map(|p| (Some(p), false)),
        },
        Os::Windows => {
            let p = win_waarde(DESKTOP, "WallPaper").filter(|s| !s.is_empty()).map(|s| win_pad(&s, omg)).filter(|p| p.is_file());
            let p = p.or_else(|| Some(onder(&win_roaming(thuis), "Microsoft/Windows/Themes/TranscodedWallpaper")).filter(|p| p.is_file()));
            p.map(|p| (Some(p), false))
        }
    };
    if let Some((bestand, sys)) = achter {
        let mut o = onderdeel("systeem:achtergrond", Soort::Systeem, Tekst::new("Achtergrond", "Wallpaper"));
        if let Some(b) = &bestand {
            let naam = b.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            o.uitleg = Some(Tekst::new(naam.clone(), naam));
            o.grootte = b.metadata().map(|m| m.len()).unwrap_or(0);
        } else {
            o.uitleg = Some(Tekst::new("Een standaardachtergrond van macOS", "A standard macOS wallpaper"));
        }
        if sys {
            alleen_hier(&mut o, niet("Dit is een achtergrond van macOS zelf; kies op Windows zelf een achtergrond.", "This is a built-in macOS wallpaper; pick one yourself on Windows."));
        }
        o.meta = json!({ "bestand": bestand, "systeem": sys });
        uit.push(o);
    }

    // lettertypen
    let fonts = if os == Os::Mac { mac_fonts(thuis) } else { win_fonts(thuis) };
    let lijst = bestanden_in(&fonts);
    if !lijst.is_empty() {
        let mut o = onderdeel("systeem:lettertypen", Soort::Systeem, Tekst::new("Lettertypen", "Fonts"));
        o.aantal = Some(lijst.len() as u64);
        o.grootte = lijst.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
        o.uitleg = Some(aantal(lijst.len() as u64, ("lettertype", "lettertypen"), ("font", "fonts")));
        zet_dekking(&mut o, os, deels("Alleen TrueType- en OpenType-lettertypen.", "Only TrueType and OpenType fonts."));
        uit.push(o);
    }

    // tekstvervanging (alleen Mac)
    if os == Os::Mac {
        if let Some(v) = tekstvervangingen(omg).filter(|v| !v.is_empty()) {
            let mut o = onderdeel("systeem:tekstvervanging", Soort::Systeem, Tekst::new("Tekstvervanging", "Text replacements"));
            o.uitleg = Some(aantal(v.len() as u64, ("vervanging", "vervangingen"), ("replacement", "replacements")));
            o.aantal = Some(v.len() as u64);
            o.naar_mac = deels(
                "Met iCloud komen ze vanzelf. Anders sleep je één bestand in Instellingen.",
                "With iCloud they come by themselves. Otherwise you drag one file into Settings.",
            );
            o.naar_windows = niet("Windows heeft geen tekstvervanging.", "Windows has no text replacements.");
            uit.push(o);
        }
    }

    // inlogonderdelen
    match os {
        Os::Mac => {
            let mut o = onderdeel("systeem:inlogonderdelen", Soort::Systeem, Tekst::new("Openen bij inloggen", "Open at login"));
            o.uitleg = Some(Tekst::new("Programma's die starten als je inlogt", "Apps that start when you log in"));
            o.naar_windows = niet("Op Windows zet je dit per programma zelf aan.", "On Windows you turn this on per app.");
            uit.push(o);
        }
        Os::Windows => {
            let run = win.get(RUN).map(|l| l.len()).unwrap_or(0);
            let opstart = bestanden_in(&win_opstart(thuis)).len();
            if run + opstart > 0 {
                let mut o = onderdeel("systeem:inlogonderdelen", Soort::Systeem, Tekst::new("Opstarten bij aanmelden", "Start at sign-in"));
                o.uitleg = Some(aantal((run + opstart) as u64, ("programma", "programma's"), ("app", "apps")));
                o.naar_mac = niet("Op de Mac zet je dit per programma zelf aan.", "On the Mac you turn this on per app.");
                uit.push(o);
            }
        }
    }

    // standaardbrowser
    let (bundel, progid) = match os {
        Os::Mac => (mac_standaardbrowser(omg), None),
        Os::Windows => (None, win_waarde(USERCHOICE, "ProgId")),
    };
    if let Some((naam, b, _)) = browser_naam(bundel.as_deref(), progid.as_deref()) {
        let systeem_eigen = (os == Os::Mac && b == "com.apple.safari") || (os == Os::Windows && naam == "Microsoft Edge");
        if !systeem_eigen {
            let mut o = onderdeel("systeem:standaardbrowser", Soort::Systeem, Tekst::new(format!("Standaardbrowser: {naam}"), format!("Default browser: {naam}")));
            o.naar_mac = deels("Je Mac vraagt of je dit wilt.", "Your Mac asks you to confirm.");
            o.naar_windows = deels("Je kiest hem met één klik in Instellingen.", "You choose it in Settings with one click.");
            o.meta = json!({ "naam": naam, "bundel": b, "progid": progid });
            uit.push(o);
        }
    }
    uit
}

pub fn inpakken(o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Option<Result<OnderdeelInhoud>> {
    let r = match o.id.as_str() {
        "systeem:achtergrond" => achtergrond_inpakken(o, pak, omg),
        "systeem:lettertypen" => lettertypen_inpakken(o, pak, omg),
        "systeem:tekstvervanging" => (|| {
            let v = tekstvervangingen(omg).unwrap_or_default();
            let data = serde_json::to_vec_pretty(&v)?;
            pak.gegevens("vervangingen.json", &data)?;
            Ok(inhoud(o, "systeem.tekstvervanging", data.len() as u64, json!({ "aantal": v.len() })))
        })(),
        "systeem:inlogonderdelen" => inlog_inpakken(o, pak, omg),
        "systeem:standaardbrowser" => Ok(inhoud(o, "systeem.browser", 0, o.meta.clone())),
        _ => return None,
    };
    Some(r)
}

fn achtergrond_inpakken(o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
    let bestand = o.meta.get("bestand").and_then(|v| v.as_str()).map(PathBuf::from);
    let systeem = o.meta.get("systeem").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut meta = json!({ "systeem": systeem });
    let mut grootte = 0;
    if let Some(b) = bestand.filter(|b| b.is_file()) {
        let mut naam = b.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "achtergrond".into());
        if b.extension().is_none() {
            naam.push_str(".jpg"); // TranscodedWallpaper van Windows is een jpg zonder extensie
        }
        pak.bestand(&format!("afbeelding/{naam}"), &b)?;
        grootte = b.metadata().map(|m| m.len()).unwrap_or(0);
        meta["afbeelding"] = json!(naam);
    }
    if systeem && omg.apparaat.os == Os::Mac {
        let idx = mac_index(&omg.thuis);
        pak.bestand("index.plist", &idx)?;
    }
    if omg.apparaat.os == Os::Windows {
        let w = register::lees(omg.uitvoerder.as_ref(), &[DESKTOP])?;
        let stijl: Vec<register::Waarde> = w
            .get(DESKTOP)
            .map(|l| l.iter().filter(|x| x.n == "WallpaperStyle" || x.n == "TileWallpaper").cloned().collect())
            .unwrap_or_default();
        meta["stijl"] = json!(stijl);
    }
    Ok(inhoud(o, "systeem.achtergrond", grootte, meta))
}

fn lettertypen_inpakken(o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
    let (map, registratie) = match omg.apparaat.os {
        Os::Mac => (mac_fonts(&omg.thuis), serde_json::Map::new()),
        Os::Windows => {
            let w = register::lees(omg.uitvoerder.as_ref(), &[FONTS])?;
            let mut r = serde_json::Map::new();
            for x in w.get(FONTS).cloned().unwrap_or_default() {
                let bestand = x.v.rsplit(['\\', '/']).next().unwrap_or_default().to_lowercase();
                if !bestand.is_empty() {
                    r.insert(bestand, json!(x.n));
                }
            }
            (win_fonts(&omg.thuis), r)
        }
    };
    let n = pak.map("lettertypen", &map, &|rel, m| {
        let naam = rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        m.is_dir() || (!naam.starts_with('.') && naam != "desktop.ini")
    })?;
    Ok(inhoud(o, "systeem.lettertypen", n, json!({ "registratie": registratie })))
}

fn inlog_inpakken(o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
    match omg.apparaat.os {
        Os::Mac => {
            let mut paden: Vec<String> = vec![];
            if !omg.proef {
                // Vraagt één keer toestemming om "Systeemgebeurtenissen" te gebruiken.
                let r = omg.uitvoerder.draai(
                    "osascript",
                    &[
                        "-e",
                        "tell application \"System Events\" to set l to path of every login item",
                        "-e",
                        "set AppleScript's text item delimiters to linefeed",
                        "-e",
                        "return l as text",
                    ],
                    None,
                )?;
                if r.ok() {
                    paden = r.tekst().lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
                }
            }
            pak.gegevens("inlog.json", &serde_json::to_vec(&paden)?)?;
            Ok(inhoud(o, "systeem.inlog", 0, json!({ "aantal": paden.len() })))
        }
        Os::Windows => {
            let w = register::lees(omg.uitvoerder.as_ref(), &[RUN])?;
            let run = w.get(RUN).cloned().unwrap_or_default();
            pak.gegevens("run.json", &serde_json::to_vec_pretty(&run)?)?;
            let map = win_opstart(&omg.thuis);
            let mut n = 0;
            if map.is_dir() {
                n = pak.map("opstart", &map, &|rel, _| rel.file_name().is_some_and(|f| f != "desktop.ini"))?;
            }
            Ok(inhoud(o, "systeem.inlog", n, json!({ "aantal": run.len() })))
        }
    }
}

// ── neerzetten ──

pub fn neerzetten(inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
    match inh.code.as_str() {
        "systeem.achtergrond" => achtergrond_neerzetten(inh, map, h),
        "systeem.lettertypen" => lettertypen_neerzetten(inh, map, h),
        "systeem.tekstvervanging" => tekstvervanging_neerzetten(inh, map, h),
        "systeem.inlog" => inlog_neerzetten(inh, map, h),
        "systeem.browser" => browser_neerzetten(inh, h),
        c => anyhow::bail!("onbekende code {c}"),
    }
}

fn jxa_achtergrond(pad: &str) -> String {
    let p = serde_json::to_string(pad).unwrap_or_default();
    format!(
        "ObjC.import('AppKit');var u=$.NSURL.fileURLWithPath({p});var s=$.NSScreen.screens;var ok=true;\
for(var i=0;i<s.count;i++){{ok=$.NSWorkspace.sharedWorkspace.setDesktopImageURLForScreenOptionsError(u,s.objectAtIndex(i),$({{}}),null)&&ok;}}ok?'ok':'mis'"
    )
}

fn ps_achtergrond(pad: &str) -> String {
    format!(
        "Add-Type -TypeDefinition 'using System.Runtime.InteropServices; public class VerhuisAchtergrond {{ [DllImport(\"user32.dll\", CharSet=CharSet.Unicode, SetLastError=true)] public static extern bool SystemParametersInfo(int a, int b, string c, int d); }}'\n\
if(-not [VerhuisAchtergrond]::SystemParametersInfo(20,0,{},3)){{ exit 1 }}",
        ps_tekst(pad)
    )
}

fn draai_vec(h: &Herstel, v: &[String]) -> bool {
    let a: Vec<&str> = v[1..].iter().map(|s| s.as_str()).collect();
    matches!(h.uitvoerder.draai(&v[0], &a, None), Ok(u) if u.ok())
}

fn achtergrond_neerzetten(inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
    let mut u = Uitkomst::gelukt(&inh.id);
    let afbeelding = inh.meta.get("afbeelding").and_then(|v| v.as_str()).map(String::from);
    let systeem = inh.meta.get("systeem").and_then(|v| v.as_bool()).unwrap_or(false);
    match h.doel.os {
        Os::Mac => {
            if let Some(naam) = afbeelding {
                let doel = h.thuis.join("Pictures").join("Achtergronden").join(&naam);
                // Terugdraaien: eerst het oude bestand met de keuze terug, dan het systeem opnieuw laten lezen.
                // macOS 14 en nieuwer: WallpaperAgent met Index.plist; ouder: de Dock met desktoppicture.db.
                if mac_versie(&h.doel.os_versie) >= 14 {
                    h.bij_terugdraaien("killall", &["WallpaperAgent"]);
                    let idx = mac_index(&h.thuis);
                    h.bewaar(&idx)?;
                } else {
                    h.bij_terugdraaien("killall", &["Dock"]);
                    let db = mac_desktopdb(&h.thuis);
                    h.bewaar(&db)?;
                }
                h.plaats(&map.join("afbeelding").join(&naam), &doel)?;
                let script = jxa_achtergrond(&doel.to_string_lossy());
                let v = vec!["osascript".to_string(), "-l".into(), "JavaScript".into(), "-e".into(), script];
                if draai_vec(h, &v) {
                    u.regels.push(Tekst::new(format!("Achtergrond gezet: {naam}"), format!("Wallpaper set: {naam}")));
                } else {
                    u.status = Status::Deels;
                    u.regels.push(Tekst::new("De afbeelding staat klaar, maar zetten lukte niet", "The image is ready, but setting it failed"));
                    u.handmatig.push(Stap {
                        tekst: Tekst::new(format!("Kies {naam} in Achtergrond"), format!("Choose {naam} in Wallpaper")),
                        open: Some(mac_paneel(&h.doel.os_versie, "com.apple.Wallpaper-Settings.extension", "com.apple.preference.desktopscreeneffect")),
                        knop: Some(Tekst::new("Open Achtergrond", "Open Wallpaper")),
                    });
                }
            } else if systeem && h.bron.os == Os::Mac && map.join("index.plist").is_file() && mac_versie(&h.doel.os_versie) < 14 {
                return Ok(niet_over(
                    inh,
                    niet("Deze achtergrond van macOS bestaat niet op deze oudere Mac; kies er zelf een.", "This macOS wallpaper does not exist on this older Mac; pick one yourself."),
                ));
            } else if systeem && h.bron.os == Os::Mac && map.join("index.plist").is_file() {
                let data = fs::read(map.join("index.plist"))?;
                let mut d = defaults::parse(&data).context("index.plist lezen")?;
                d.remove("Displays"); // horen bij de schermen van de oude Mac
                d.remove("Spaces");
                let idx = mac_index(&h.thuis);
                h.bij_terugdraaien("killall", &["WallpaperAgent"]);
                h.schrijf(&idx, &defaults::naar_xml(&d)?)?;
                h.na(&["killall", "WallpaperAgent"]);
                u.regels.push(Tekst::new("Zelfde achtergrond van macOS gezet", "Same macOS wallpaper set"));
            } else {
                return Ok(niet_over(inh, niet("Geen afbeelding om te zetten.", "No image to set.")));
            }
        }
        Os::Windows => {
            let Some(naam) = afbeelding else {
                return Ok(niet_over(inh, niet("Dit is een achtergrond van macOS zelf; kies op Windows zelf een achtergrond.", "This is a built-in macOS wallpaper; pick one yourself on Windows.")));
            };
            let doel = h.thuis.join("Pictures").join("Achtergronden").join(&naam);
            h.plaats(&map.join("afbeelding").join(&naam), &doel)?;
            let oud = register::lees(h.uitvoerder.as_ref(), &[DESKTOP])?
                .get(DESKTOP)
                .and_then(|l| l.iter().find(|w| w.n.eq_ignore_ascii_case("WallPaper")).map(|w| w.v.clone()))
                .unwrap_or_default();
            let stijl: Vec<register::Waarde> = if h.bron.os == Os::Windows {
                inh.meta.get("stijl").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()
            } else {
                vec![register::Waarde::tekst("WallpaperStyle", "10"), register::Waarde::tekst("TileWallpaper", "0")] // vullen
            };
            if !stijl.is_empty() {
                register::schrijf(h, DESKTOP, &stijl, &[])?;
            }
            let pad = pad_tekst(&doel, Os::Windows);
            if draai_vec(h, &powershell(&ps_achtergrond(&pad))) {
                let terug = powershell(&ps_achtergrond(&oud));
                let a: Vec<&str> = terug[1..].iter().map(|s| s.as_str()).collect();
                h.bij_terugdraaien(&terug[0], &a);
                u.regels.push(Tekst::new(format!("Achtergrond gezet: {naam}"), format!("Wallpaper set: {naam}")));
            } else {
                u.status = Status::Deels;
                u.handmatig.push(Stap {
                    tekst: Tekst::new(format!("Kies {naam} uit Afbeeldingen\\Achtergronden"), format!("Choose {naam} from Pictures\\Achtergronden")),
                    open: Some("ms-settings:personalization-background".into()),
                    knop: Some(Tekst::new("Open Achtergrond", "Open Background")),
                });
            }
        }
    }
    Ok(u)
}

fn lettertypen_neerzetten(inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
    let mut u = Uitkomst::gelukt(&inh.id);
    let bron = map.join("lettertypen");
    let (mut gezet, mut niet_passend) = (0u64, 0u64);
    match h.doel.os {
        Os::Mac => {
            let doel = mac_fonts(&h.thuis);
            if h.bron.os == Os::Mac {
                let (g, zelfde) = h.voeg_samen(&bron, &doel)?;
                gezet = g + zelfde;
            } else {
                for f in bestanden_in(&bron) {
                    if matches!(lettertype_soort(&f).as_str(), "ttf" | "otf" | "ttc" | "otc") {
                        let naam = f.file_name().unwrap_or_default().to_owned();
                        h.plaats(&f, &doel.join(naam))?;
                        gezet += 1;
                    } else {
                        niet_passend += 1;
                    }
                }
            }
        }
        Os::Windows => {
            let doel = win_fonts(&h.thuis);
            let registratie = inh.meta.get("registratie").and_then(|v| v.as_object()).cloned().unwrap_or_default();
            let mut waarden = vec![];
            for f in bestanden_in(&bron) {
                let soort = lettertype_soort(&f);
                let past = matches!(soort.as_str(), "ttf" | "otf" | "ttc" | "otc") || (h.bron.os == Os::Windows && matches!(soort.as_str(), "fon" | "fnt"));
                if !past {
                    niet_passend += 1;
                    continue;
                }
                let naam = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let d = doel.join(&naam);
                h.plaats(&f, &d)?;
                gezet += 1;
                let stam = Path::new(&naam).file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let label = registratie
                    .get(&naam.to_lowercase())
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .unwrap_or_else(|| format!("{stam} ({})", if soort == "otf" { "OpenType" } else { "TrueType" }));
                waarden.push(register::Waarde::tekst(&label, &pad_tekst(&d, Os::Windows)));
            }
            if !waarden.is_empty() {
                let (_, mis) = register::schrijf(h, FONTS, &waarden, &[])?;
                if !mis.is_empty() {
                    u.status = Status::Deels;
                    u.regels.push(Tekst::new(format!("Niet aangemeld: {}", mis.join(", ")), format!("Not registered: {}", mis.join(", "))));
                }
            }
        }
    }
    u.regels.insert(0, aantal(gezet, ("lettertype neergezet", "lettertypen neergezet"), ("font installed", "fonts installed")));
    if niet_passend > 0 {
        u.status = Status::Deels;
        u.regels.push(aantal(niet_passend, ("lettertype past niet op dit systeem", "lettertypen passen niet op dit systeem"), ("font does not work on this system", "fonts do not work on this system")));
    }
    u.regels.push(Tekst::new("Werkt in programma's die je opnieuw opent", "Works in apps you reopen"));
    Ok(u)
}

fn tekstvervanging_neerzetten(inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
    if h.doel.os != Os::Mac {
        return Ok(niet_over(inh, niet("Windows heeft geen tekstvervanging.", "Windows has no text replacements.")));
    }
    let data = fs::read(map.join("vervangingen.json"))?;
    let lijst: Vec<serde_json::Value> = serde_json::from_slice(&data).unwrap_or_default();
    let mut arr = vec![];
    for x in &lijst {
        let (Some(s), Some(p)) = (x.get("shortcut").and_then(|v| v.as_str()), x.get("phrase").and_then(|v| v.as_str())) else { continue };
        let mut d = Dictionary::new();
        d.insert("phrase".into(), Value::String(p.into()));
        d.insert("shortcut".into(), Value::String(s.into()));
        arr.push(Value::Dictionary(d));
    }
    let mut xml = vec![];
    Value::Array(arr.clone()).to_writer_xml(&mut xml)?;
    let doel = h.thuis.join("Desktop").join("Tekstvervanging.plist");
    h.schrijf(&doel, &xml)?;
    let mut u = Uitkomst::gelukt(&inh.id);
    u.status = Status::Deels;
    u.regels.push(aantal(arr.len() as u64, ("vervanging klaargezet", "vervangingen klaargezet"), ("replacement ready", "replacements ready")));
    u.regels.push(Tekst::new("Gebruik je iCloud, dan komen ze ook vanzelf", "If you use iCloud, they also come by themselves"));
    u.handmatig.push(Stap {
        tekst: Tekst::new(
            "Open Toetsenbord, klik op Tekstvervanging en sleep het bestand Tekstvervanging.plist van je bureaublad in de lijst.",
            "Open Keyboard, click Text Replacements and drag the file Tekstvervanging.plist from your desktop into the list.",
        ),
        open: Some(mac_paneel(&h.doel.os_versie, "com.apple.Keyboard-Settings.extension", "com.apple.preference.keyboard?Text")),
        knop: Some(Tekst::new("Open Toetsenbord", "Open Keyboard")),
    });
    Ok(u)
}

fn as_tekst(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn inlog_neerzetten(inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
    if h.bron.os != h.doel.os {
        return Ok(niet_over(
            inh,
            niet("Programma's die bij het inloggen starten zet je op het nieuwe systeem per programma aan.", "Turn on start at login per app on the new system."),
        ));
    }
    let mut u = Uitkomst::gelukt(&inh.id);
    let (mut gezet, mut weg) = (0, vec![]);
    match h.doel.os {
        Os::Mac => {
            let paden: Vec<String> = serde_json::from_slice(&fs::read(map.join("inlog.json"))?).unwrap_or_default();
            for p in paden {
                let oud = PathBuf::from(&p);
                let naam = oud.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let Some(nieuw) = programma_op_doel(&oud, h) else {
                    weg.push(naam);
                    continue;
                };
                let maak = format!(
                    "tell application \"System Events\" to make login item at end with properties {{path:{}, hidden:false}}",
                    as_tekst(&nieuw.to_string_lossy())
                );
                match h.uitvoerder.draai("osascript", &["-e", &maak], None) {
                    Ok(r) if r.ok() => {
                        gezet += 1;
                        let tegen = format!("tell application \"System Events\" to delete login item {}", as_tekst(&naam));
                        h.bij_terugdraaien("osascript", &["-e", &tegen]);
                    }
                    _ => weg.push(naam),
                }
            }
        }
        Os::Windows => {
            let run: Vec<register::Waarde> = serde_json::from_slice(&fs::read(map.join("run.json"))?).unwrap_or_default();
            let mut goed = vec![];
            for w in run {
                let exe = exe_uit_regel(&w.v);
                if exe.contains('%') || Path::new(&exe).is_file() {
                    goed.push(w);
                } else {
                    weg.push(w.n);
                }
            }
            if !goed.is_empty() {
                let (g, mis) = register::schrijf(h, RUN, &goed, &[])?;
                gezet += g;
                weg.extend(mis);
            }
            let opstart = map.join("opstart");
            if opstart.is_dir() {
                let (g, _) = h.voeg_samen(&opstart, &win_opstart(&h.thuis))?;
                gezet += g as usize;
            }
        }
    }
    u.regels.push(aantal(gezet as u64, ("programma start bij inloggen", "programma's starten bij inloggen"), ("app starts at login", "apps start at login")));
    if !weg.is_empty() {
        u.status = Status::Deels;
        u.regels.push(Tekst::new(
            format!("Niet gezet omdat ze hier (nog) niet staan: {}", weg.join(", ")),
            format!("Not set because they are not here (yet): {}", weg.join(", ")),
        ));
    }
    Ok(u)
}

fn browser_neerzetten(inh: &OnderdeelInhoud, h: &mut Herstel) -> Result<Uitkomst> {
    let naam = inh.meta.get("naam").and_then(|v| v.as_str()).unwrap_or("je browser").to_string();
    let bundel = inh.meta.get("bundel").and_then(|v| v.as_str()).unwrap_or_default().to_string();
    let mut u = Uitkomst::gelukt(&inh.id);
    u.status = Status::Deels;
    match h.doel.os {
        Os::Mac => {
            // Het systeem laat zelf een vraag zien ("Wil je ... als standaardbrowser?").
            let script = format!(
                "ObjC.import('AppKit');var ws=$.NSWorkspace.sharedWorkspace;var a=ws.URLForApplicationWithBundleIdentifier({});\
if(a.isNil()){{'geen'}}else{{ws.setDefaultApplicationAtURLToOpenURLsWithSchemeCompletionHandler(a,'http',null);delay(2);'ok'}}",
                serde_json::to_string(&bundel).unwrap_or_default()
            );
            // Die vraag bestaat pas sinds macOS 12; daarvoor alleen de knop.
            let gevraagd = mac_versie(&h.doel.os_versie) >= 12
                && matches!(h.uitvoerder.draai("osascript", &["-l", "JavaScript", "-e", &script], None), Ok(x) if x.ok() && x.tekst().trim() == "ok");
            if gevraagd {
                u.regels.push(Tekst::new(format!("Je Mac vroeg of {naam} de standaardbrowser mag worden"), format!("Your Mac asked whether {naam} may become the default browser")));
            }
            u.handmatig.push(Stap {
                tekst: Tekst::new(
                    format!("Kies {naam} bij Standaardbrowser als dat nog niet zo is."),
                    format!("Choose {naam} under Default web browser if it is not set yet."),
                ),
                open: Some(mac_paneel(&h.doel.os_versie, "com.apple.Desktop-Settings.extension", "com.apple.preference.general")),
                knop: Some(if mac_versie(&h.doel.os_versie) >= 13 {
                    Tekst::new("Open Bureaublad en Dock", "Open Desktop & Dock")
                } else {
                    Tekst::new("Open Algemeen", "Open General")
                }),
            });
        }
        Os::Windows => {
            u.handmatig.push(Stap {
                tekst: Tekst::new(format!("Kies {naam} als standaardbrowser."), format!("Choose {naam} as your default browser.")),
                open: Some("ms-settings:defaultapps".into()),
                knop: Some(Tekst::new("Open Standaard-apps", "Open Default apps")),
            });
        }
    }
    Ok(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exe_uit_run() {
        assert_eq!(exe_uit_regel("\"C:\\Program Files\\X\\x.exe\" /min"), "C:\\Program Files\\X\\x.exe");
        assert_eq!(exe_uit_regel("C:\\Tools\\y.exe --tray"), "C:\\Tools\\y.exe");
    }

    #[test]
    fn browsers_herkennen() {
        assert_eq!(browser_naam(Some("com.google.chrome"), None).unwrap().0, "Google Chrome");
        assert_eq!(browser_naam(None, Some("FirefoxURL-308046B0AF4A39CB")).unwrap().0, "Firefox");
        assert!(browser_naam(None, Some("Iets")).is_none());
    }
}
