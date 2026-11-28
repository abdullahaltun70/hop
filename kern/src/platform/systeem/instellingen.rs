//! Systeeminstellingen: de catalogus (welke domeinen en registersleutels per onderdeel),
//! plus scannen, inpakken en neerzetten van de gewone soorten. De bijzondere soorten
//! (achtergrond, lettertypen, tekstvervanging, inlogonderdelen, standaardbrowser) staan
//! in `extra.rs`; het vertalen tussen Mac en Windows in `kruis.rs`.

use super::gemeen::{mac_versie, win_bouw, aantal, deels, herschrijf_thuis, inhoud, niet, onderdeel, pad_uit_url, procent, samen, zet_dekking};
use super::{defaults, extra, kruis, register};
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Status, Tekst, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::{Context, Result};
use plist::{Dictionary, Value};
use serde_json::json;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

pub struct MacDeel {
    pub domein: &'static str,
    /// `-currentHost` (instellingen per Mac, "ByHost").
    pub host: bool,
    /// Leeg is het hele domein. Anders precies deze sleutels; een sleutel die op de
    /// bron ontbreekt wordt op het doel weggehaald (zo komt bijvoorbeeld licht uiterlijk mee).
    pub sleutels: &'static [&'static str],
}

pub struct WinDeel {
    pub sleutel: &'static str,
    /// Leeg is alle waarden van de sleutel.
    pub waarden: &'static [&'static str],
}

pub struct Def {
    pub id: &'static str,
    pub nl: &'static str,
    pub en: &'static str,
    pub mac: &'static [MacDeel],
    pub win: &'static [WinDeel],
    /// Opdrachten die na het neerzetten één keer draaien.
    pub na: &'static [&'static [&'static str]],
}

const G: &str = "NSGlobalDomain";
const ACTIVATE: &[&str] = &["/System/Library/PrivateFrameworks/SystemAdministration.framework/Resources/activateSettings", "-u"];
const EXPLORER: &[&str] = &["powershell", "-NoProfile", "-NonInteractive", "-Command", "Stop-Process -Name explorer -Force"];

pub const DOCK_SLEUTELS: &[&str] = &[
    "persistent-apps", "persistent-others", "tilesize", "largesize", "magnification", "orientation", "autohide",
    "autohide-delay", "autohide-time-modifier", "show-recents", "minimize-to-application", "mineffect", "launchanim",
    "show-process-indicators", "static-only", "mru-spaces", "expose-group-apps", "showhidden", "scroll-to-open",
];

pub const MAC: &[Def] = &[
    Def { id: "systeem:dock", nl: "Dock", en: "Dock", mac: &[MacDeel { domein: "com.apple.dock", host: false, sleutels: DOCK_SLEUTELS }], win: &[], na: &[&["killall", "Dock"]] },
    Def {
        id: "systeem:hoeken",
        nl: "Actieve hoeken",
        en: "Hot corners",
        mac: &[MacDeel {
            domein: "com.apple.dock",
            host: false,
            sleutels: &["wvous-tl-corner", "wvous-tl-modifier", "wvous-tr-corner", "wvous-tr-modifier", "wvous-bl-corner", "wvous-bl-modifier", "wvous-br-corner", "wvous-br-modifier"],
        }],
        win: &[],
        na: &[&["killall", "Dock"]],
    },
    Def {
        id: "systeem:trackpad",
        nl: "Trackpad en muis",
        en: "Trackpad and mouse",
        mac: &[
            MacDeel { domein: "com.apple.AppleMultitouchTrackpad", host: false, sleutels: &[] },
            MacDeel { domein: "com.apple.driver.AppleBluetoothMultitouch.trackpad", host: false, sleutels: &[] },
            MacDeel { domein: "com.apple.AppleMultitouchMouse", host: false, sleutels: &[] },
            MacDeel { domein: "com.apple.driver.AppleBluetoothMultitouch.mouse", host: false, sleutels: &[] },
            MacDeel {
                domein: G,
                host: false,
                sleutels: &[
                    "com.apple.swipescrolldirection", "com.apple.trackpad.scaling", "com.apple.trackpad.forceClick", "com.apple.mouse.scaling",
                    "com.apple.scrollwheel.scaling", "com.apple.mouse.doubleClickThreshold", "com.apple.springing.enabled", "com.apple.springing.delay",
                ],
            },
            MacDeel { domein: G, host: true, sleutels: &["com.apple.mouse.tapBehavior"] },
        ],
        win: &[],
        na: &[ACTIVATE],
    },
    Def {
        id: "systeem:toetsenbord",
        nl: "Toetsenbord",
        en: "Keyboard",
        mac: &[
            MacDeel {
                domein: G,
                host: false,
                sleutels: &[
                    "KeyRepeat", "InitialKeyRepeat", "ApplePressAndHoldEnabled", "AppleKeyboardUIMode", "com.apple.keyboard.fnState",
                    "NSAutomaticSpellingCorrectionEnabled", "NSAutomaticCapitalizationEnabled", "NSAutomaticPeriodSubstitutionEnabled",
                    "NSAutomaticQuoteSubstitutionEnabled", "NSAutomaticDashSubstitutionEnabled", "NSAutomaticTextCompletionEnabled",
                    "WebAutomaticSpellingCorrectionEnabled", "NSUserKeyEquivalents",
                ],
            },
            MacDeel {
                domein: "com.apple.HIToolbox",
                host: false,
                sleutels: &["AppleEnabledInputSources", "AppleSelectedInputSources", "AppleInputSourceHistory", "AppleCurrentKeyboardLayoutInputSourceID", "AppleFnUsageType"],
            },
            MacDeel { domein: "com.apple.symbolichotkeys", host: false, sleutels: &["AppleSymbolicHotKeys"] },
        ],
        win: &[],
        na: &[ACTIVATE],
    },
    Def {
        id: "systeem:uiterlijk",
        nl: "Uiterlijk",
        en: "Appearance",
        mac: &[MacDeel {
            domein: G,
            host: false,
            sleutels: &[
                "AppleInterfaceStyle", "AppleInterfaceStyleSwitchesAutomatically", "AppleAccentColor", "AppleHighlightColor", "AppleAquaColorVariant",
                "AppleShowScrollBars", "AppleReduceDesktopTinting", "NSTableViewDefaultSizeMode", "AppleActionOnDoubleClick", "AppleMiniaturizeOnDoubleClick",
                "AppleWindowTabbingMode", "NSQuitAlwaysKeepsWindows", "AppleIconAppearanceTheme", "AppleIconAppearanceTintColor",
            ],
        }],
        win: &[],
        na: &[],
    },
    Def {
        id: "systeem:regio",
        nl: "Taal en regio",
        en: "Language and region",
        mac: &[
            MacDeel {
                domein: G,
                host: false,
                sleutels: &[
                    "AppleLanguages", "AppleLocale", "AppleMeasurementUnits", "AppleMetricUnits", "AppleTemperatureUnit", "AppleICUForce24HourTime",
                    "AppleICUForce12HourTime", "AppleFirstWeekday", "AppleICUDateFormatStrings", "AppleICUNumberSymbols",
                ],
            },
            MacDeel { domein: "com.apple.menuextra.clock", host: false, sleutels: &[] },
        ],
        win: &[],
        na: &[],
    },
    Def {
        id: "systeem:finder",
        nl: "Finder",
        en: "Finder",
        mac: &[
            MacDeel {
                domein: "com.apple.finder",
                host: false,
                sleutels: &[
                    "ShowPathbar", "ShowStatusBar", "FXPreferredViewStyle", "AppleShowAllFiles", "FXDefaultSearchScope", "NewWindowTarget",
                    "NewWindowTargetPath", "ShowExternalHardDrivesOnDesktop", "ShowHardDrivesOnDesktop", "ShowRemovableMediaOnDesktop",
                    "ShowMountedServersOnDesktop", "_FXSortFoldersFirst", "_FXSortFoldersFirstOnDesktop", "FXEnableExtensionChangeWarning",
                    "FXRemoveOldTrashItems", "WarnOnEmptyTrash", "ShowRecentTags", "_FXShowPosixPathInTitle", "FXArrangeGroupViewBy",
                ],
            },
            MacDeel { domein: G, host: false, sleutels: &["AppleShowAllExtensions"] },
        ],
        win: &[],
        na: &[&["killall", "Finder"]],
    },
    Def {
        id: "systeem:schermafbeeldingen",
        nl: "Schermafbeeldingen",
        en: "Screenshots",
        mac: &[MacDeel { domein: "com.apple.screencapture", host: false, sleutels: &[] }],
        win: &[],
        na: &[&["killall", "SystemUIServer"]],
    },
];

const ADV: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
pub const PERSONALIZE: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub const TOUCHPAD: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad";
pub const KEYBOARD: &str = r"HKCU\Control Panel\Keyboard";
pub const INTERNATIONAL: &str = r"HKCU\Control Panel\International";

pub const WIN: &[Def] = &[
    Def {
        id: "systeem:uiterlijk",
        nl: "Uiterlijk",
        en: "Appearance",
        mac: &[],
        win: &[
            WinDeel { sleutel: PERSONALIZE, waarden: &["AppsUseLightTheme", "SystemUsesLightTheme", "EnableTransparency", "ColorPrevalence"] },
            WinDeel { sleutel: r"HKCU\Software\Microsoft\Windows\DWM", waarden: &["AccentColor", "ColorizationColor", "ColorizationAfterglow", "ColorPrevalence", "EnableWindowColorization"] },
            WinDeel { sleutel: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent", waarden: &["AccentColorMenu", "AccentPalette", "StartColorMenu"] },
            WinDeel { sleutel: r"HKCU\Control Panel\Desktop", waarden: &["AutoColorization"] },
        ],
        na: &[],
    },
    Def {
        id: "systeem:taakbalk",
        nl: "Taakbalk",
        en: "Taskbar",
        mac: &[],
        win: &[
            WinDeel {
                sleutel: ADV,
                waarden: &["TaskbarAl", "ShowTaskViewButton", "TaskbarDa", "TaskbarMn", "TaskbarGlomLevel", "MMTaskbarEnabled", "MMTaskbarGlomLevel", "TaskbarSmallIcons", "TaskbarSi", "ShowCopilotButton"],
            },
            WinDeel { sleutel: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Search", waarden: &["SearchboxTaskbarMode"] },
            WinDeel { sleutel: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3", waarden: &["Settings"] },
        ],
        na: &[EXPLORER],
    },
    Def {
        id: "systeem:verkenner",
        nl: "Verkenner",
        en: "File Explorer",
        mac: &[],
        win: &[WinDeel {
            sleutel: ADV,
            waarden: &["HideFileExt", "Hidden", "ShowSuperHidden", "LaunchTo", "NavPaneExpandToCurrentFolder", "NavPaneShowAllFolders", "SeparateProcess", "ShowStatusBar", "ShowInfoTip", "Start_TrackDocs"],
        }],
        na: &[EXPLORER],
    },
    Def {
        id: "systeem:muis",
        nl: "Muis en touchpad",
        en: "Mouse and touchpad",
        mac: &[],
        win: &[
            WinDeel {
                sleutel: r"HKCU\Control Panel\Mouse",
                waarden: &["MouseSensitivity", "MouseSpeed", "MouseThreshold1", "MouseThreshold2", "DoubleClickSpeed", "SwapMouseButtons", "MouseTrails", "SnapToDefaultButton"],
            },
            WinDeel { sleutel: r"HKCU\Control Panel\Desktop", waarden: &["WheelScrollLines", "WheelScrollChars"] },
            WinDeel { sleutel: r"HKCU\Control Panel\Cursors", waarden: &[] },
            WinDeel {
                sleutel: TOUCHPAD,
                waarden: &["ScrollDirection", "TapsEnabled", "TwoFingerTapEnabled", "RightClickZoneEnabled", "CursorSpeed", "AAPThreshold", "ZoomEnabled", "PanEnabled"],
            },
        ],
        na: &[],
    },
    Def {
        id: "systeem:toetsenbord",
        nl: "Toetsenbord",
        en: "Keyboard",
        mac: &[],
        win: &[
            WinDeel { sleutel: KEYBOARD, waarden: &["KeyboardDelay", "KeyboardSpeed", "InitialKeyboardIndicators"] },
            WinDeel { sleutel: r"HKCU\Keyboard Layout\Preload", waarden: &[] },
            WinDeel { sleutel: r"HKCU\Keyboard Layout\Substitutes", waarden: &[] },
            WinDeel { sleutel: r"HKCU\Keyboard Layout\Toggle", waarden: &[] },
        ],
        na: &[],
    },
    Def { id: "systeem:regio", nl: "Taal en regio", en: "Language and region", mac: &[], win: &[WinDeel { sleutel: INTERNATIONAL, waarden: &[] }], na: &[] },
];

/// Sleutels die macOS pas vanaf een bepaalde versie kent. Een ouder doel slaat ze over.
pub const MAC_VANAF: &[(&str, u32)] = &[("AppleIconAppearanceTheme", 15), ("AppleIconAppearanceTintColor", 15)];

/// Waarden die alleen Windows 11 (bouw 22000 en hoger) kent.
pub const ALLEEN_WIN11: &[&str] = &["TaskbarAl", "TaskbarMn", "TaskbarDa", "ShowCopilotButton"];

pub fn kent_mac(sleutel: &str, versie: u32) -> bool {
    MAC_VANAF.iter().all(|(k, v)| *k != sleutel || versie >= *v)
}

pub fn kent_win(naam: &str, bouw: u32) -> bool {
    bouw >= 22000 || !ALLEEN_WIN11.iter().any(|k| k.eq_ignore_ascii_case(naam))
}

pub fn def(os: Os, id: &str) -> Option<&'static Def> {
    match os {
        Os::Mac => MAC.iter().find(|d| d.id == id),
        Os::Windows => WIN.iter().find(|d| d.id == id),
    }
}

/// Wat er naar het andere OS gaat, per onderdeel.
pub fn kruis_dekking(id: &str) -> Dekking {
    match id {
        "systeem:uiterlijk" => deels("Alleen donker of licht; de accentkleur niet.", "Only dark or light; not the accent colour."),
        "systeem:trackpad" | "systeem:muis" => deels("Alleen de scrollrichting.", "Only the scroll direction."),
        "systeem:toetsenbord" => deels("Alleen de herhaalsnelheid en de wachttijd.", "Only key repeat rate and delay."),
        "systeem:regio" => deels("Alleen de 24-uursklok.", "Only the 24-hour clock."),
        "systeem:dock" => niet("De Dock en de taakbalk werken anders; programma's vastzetten doe je zelf.", "The Dock and the taskbar work differently; pin your apps yourself."),
        "systeem:taakbalk" => niet("De taakbalk en de Dock werken anders.", "The taskbar and the Dock work differently."),
        _ => niet("Bestaat niet op het andere systeem.", "Does not exist on the other system."),
    }
}

// ── scannen en inpakken ──

fn mac_lezen(omg: &Omgeving, def: &Def, cache: &mut HashMap<(String, bool), Dictionary>) -> Vec<Dictionary> {
    def.mac
        .iter()
        .map(|d| {
            let alles = cache
                .entry((d.domein.to_string(), d.host))
                .or_insert_with(|| defaults::lees(omg.uitvoerder.as_ref(), d.domein, d.host).unwrap_or_default())
                .clone();
            filter_mac(&alles, d)
        })
        .collect()
}

fn filter_mac(alles: &Dictionary, d: &MacDeel) -> Dictionary {
    if d.sleutels.is_empty() {
        return alles.clone();
    }
    let mut uit = Dictionary::new();
    for s in d.sleutels {
        if let Some(v) = alles.get(s) {
            uit.insert(s.to_string(), v.clone());
        }
    }
    uit
}

fn win_sleutels(defs: &[&Def]) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = vec![];
    for d in defs {
        for w in d.win {
            if !v.contains(&w.sleutel) {
                v.push(w.sleutel);
            }
        }
    }
    v
}

fn filter_win(alles: &register::Sleutels, def: &Def) -> register::Sleutels {
    let mut uit = register::Sleutels::new();
    for w in def.win {
        let lijst = alles.get(w.sleutel).cloned().unwrap_or_default();
        let gekozen: Vec<register::Waarde> =
            lijst.into_iter().filter(|x| w.waarden.is_empty() || w.waarden.iter().any(|n| n.eq_ignore_ascii_case(&x.n))).collect();
        uit.entry(w.sleutel.to_string()).or_default().extend(gekozen);
    }
    uit
}

fn telling(n: usize) -> Tekst {
    aantal(n as u64, ("instelling", "instellingen"), ("setting", "settings"))
}

pub struct SysteemVerzamelaar;

impl Verzamelaar for SysteemVerzamelaar {
    fn naam(&self) -> &'static str {
        "systeem"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let os = omg.apparaat.os;
        let mut uit = vec![];
        match os {
            Os::Mac => {
                let mut cache = HashMap::new();
                for d in MAC {
                    let delen = mac_lezen(omg, d, &mut cache);
                    let n: usize = delen.iter().map(|x| x.len()).sum();
                    if n == 0 {
                        continue;
                    }
                    let mut o = onderdeel(d.id, Soort::Systeem, Tekst::new(d.nl, d.en));
                    o.uitleg = Some(telling(n));
                    if d.id == "systeem:dock" {
                        let apps = delen[0].get("persistent-apps").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
                        o.uitleg = Some(samen(aantal(apps as u64, ("programma", "programma's"), ("app", "apps")), telling(n)));
                    }
                    zet_dekking(&mut o, os, kruis_dekking(d.id));
                    o.meta = json!({ "code": "systeem.mac" });
                    uit.push(o);
                }
            }
            Os::Windows => {
                let defs: Vec<&Def> = WIN.iter().collect();
                let alles = register::lees(omg.uitvoerder.as_ref(), &win_sleutels(&defs))?;
                for d in WIN {
                    let n: usize = filter_win(&alles, d).values().map(|v| v.len()).sum();
                    if n == 0 {
                        continue;
                    }
                    let mut o = onderdeel(d.id, Soort::Systeem, Tekst::new(d.nl, d.en));
                    o.uitleg = Some(telling(n));
                    zet_dekking(&mut o, os, kruis_dekking(d.id));
                    o.meta = json!({ "code": "systeem.win" });
                    uit.push(o);
                }
            }
        }
        uit.extend(extra::scan(omg));
        Ok(uit)
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let os = omg.apparaat.os;
        if let Some(r) = extra::inpakken(o, pak, omg) {
            return r;
        }
        let d = def(os, &o.id).with_context(|| format!("onbekend onderdeel {}", o.id))?;
        match os {
            Os::Mac => {
                let delen = mac_lezen(omg, d, &mut HashMap::new());
                let mut meta = vec![];
                let mut grootte = 0;
                for (i, (dict, deel)) in delen.iter().zip(d.mac).enumerate() {
                    let bestand = format!("mac/{i}.plist");
                    let xml = defaults::naar_xml(dict)?;
                    grootte += xml.len() as u64;
                    pak.gegevens(&bestand, &xml)?;
                    meta.push(json!({ "domein": deel.domein, "host": deel.host, "bestand": bestand, "sleutels": deel.sleutels }));
                }
                Ok(inhoud(o, "systeem.mac", grootte, json!({ "delen": meta })))
            }
            Os::Windows => {
                let alles = register::lees(omg.uitvoerder.as_ref(), &win_sleutels(&[d]))?;
                let json = serde_json::to_vec_pretty(&filter_win(&alles, d))?;
                pak.gegevens("win.json", &json)?;
                Ok(inhoud(o, "systeem.win", json.len() as u64, json!({})))
            }
        }
    }
}

// ── neerzetten ──

/// Uit de bundel gelezen Mac-instellingen: (domein, host, waarden, sleutellijst).
pub type MacDelen = Vec<(String, bool, Dictionary, Vec<String>)>;

pub fn lees_mac_delen(inh: &OnderdeelInhoud, map: &Path) -> Result<MacDelen> {
    let mut uit = vec![];
    for d in inh.meta.get("delen").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
        let domein = d["domein"].as_str().unwrap_or_default().to_string();
        let host = d["host"].as_bool().unwrap_or(false);
        let bestand = d["bestand"].as_str().unwrap_or_default();
        let sleutels: Vec<String> = d["sleutels"].as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(String::from)).collect()).unwrap_or_default();
        let data = fs::read(map.join(crate::pak::veilig_relatief(bestand)?)).with_context(|| format!("{bestand} lezen"))?;
        let dict = defaults::parse(&data).unwrap_or_default();
        if !domein.is_empty() {
            uit.push((domein, host, dict, sleutels));
        }
    }
    Ok(uit)
}

pub fn lees_win(map: &Path) -> Result<register::Sleutels> {
    let data = fs::read(map.join("win.json")).context("win.json lezen")?;
    Ok(serde_json::from_slice(&data).unwrap_or_default())
}

/// Vervang de oude thuismap in alle teksten van een waarde.
fn herschrijf_waarde(v: &mut Value, h: &Herstel) {
    match v {
        Value::String(s) => *s = herschrijf_thuis(s, &h.bron.thuis, h.bron.os, &h.thuis, h.doel.os),
        Value::Array(a) => a.iter_mut().for_each(|x| herschrijf_waarde(x, h)),
        Value::Dictionary(d) => {
            for (_, x) in d.iter_mut() {
                herschrijf_waarde(x, h)
            }
        }
        _ => {}
    }
}

fn tegel_url(tegel: &mut Value) -> Option<&mut Value> {
    tegel.as_dictionary_mut()?.get_mut("tile-data")?.as_dictionary_mut()?.get_mut("file-data")?.as_dictionary_mut()?.get_mut("_CFURLString")
}

/// Zoek een programma op het doel: zelfde naam in de map met programma's (of Hulpprogramma's,
/// of ~/Applications). Programma's van macOS zelf (onder /System) blijven staan.
pub fn programma_op_doel(oud: &Path, h: &Herstel) -> Option<PathBuf> {
    if oud.starts_with("/System") {
        return Some(oud.to_path_buf());
    }
    let naam = oud.file_name()?;
    [h.programmas.join(naam), h.programmas.join("Utilities").join(naam), h.thuis.join("Applications").join(naam)].into_iter().find(|p| p.exists())
}

/// Herschrijf de Dock: programma's naar hun plek op het doel (wat er niet is valt weg),
/// mappen naar de nieuwe thuismap. Geeft de namen van wat wegviel.
pub fn herschrijf_dock(d: &mut Dictionary, h: &Herstel) -> Vec<String> {
    let mut weg = vec![];
    for (sleutel, is_app) in [("persistent-apps", true), ("persistent-others", false)] {
        let Some(Value::Array(tegels)) = d.get_mut(sleutel) else { continue };
        tegels.retain_mut(|t| {
            let Some(Value::String(url)) = tegel_url(t) else { return true }; // spatie of iets anders: laten staan
            let Some(oud) = pad_uit_url(url) else { return true };
            let nieuw = if is_app {
                programma_op_doel(&oud, h)
            } else {
                let p = PathBuf::from(herschrijf_thuis(&oud.to_string_lossy(), &h.bron.thuis, h.bron.os, &h.thuis, h.doel.os));
                p.exists().then_some(p)
            };
            match nieuw {
                Some(p) => {
                    *url = format!("file://{}/", procent(&p.to_string_lossy()));
                    if let Some(td) = t.as_dictionary_mut().and_then(|x| x.get_mut("tile-data")).and_then(|x| x.as_dictionary_mut()) {
                        td.remove("book"); // oude verwijzing klopt niet meer; de Dock maakt een nieuwe
                    }
                    true
                }
                None => {
                    weg.push(oud.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default());
                    false
                }
            }
        });
    }
    weg
}

pub struct SysteemHersteller;

impl Hersteller for SysteemHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["systeem.mac", "systeem.win", "systeem.achtergrond", "systeem.lettertypen", "systeem.tekstvervanging", "systeem.inlog", "systeem.browser"]
    }

    fn neerzetten(&self, inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        if inh.code != "systeem.mac" && inh.code != "systeem.win" {
            return extra::neerzetten(inh, map, h);
        }
        let mut u = Uitkomst::gelukt(&inh.id);
        let (bron, doel) = (h.bron.os, h.doel.os);
        let mut gezet = 0usize;
        let mut mis: Vec<String> = vec![];
        let mut na: Vec<Vec<String>> = vec![];
        let mut onbekend: Vec<String> = vec![];
        let mac_v = mac_versie(&h.doel.os_versie);
        let win_b = win_bouw(&h.doel.os_versie);
        match (bron, doel) {
            (Os::Mac, Os::Mac) => {
                let delen = lees_mac_delen(inh, map)?;
                for (domein, host, mut dict, sleutels) in delen {
                    if inh.id == "systeem:dock" {
                        let weg = herschrijf_dock(&mut dict, h);
                        if !weg.is_empty() {
                            u.regels.push(Tekst::new(
                                format!("Niet in de Dock gezet omdat ze hier (nog) niet staan: {}", weg.join(", ")),
                                format!("Left out of the Dock because they are not here (yet): {}", weg.join(", ")),
                            ));
                        }
                    }
                    let mut w: defaults::Wijziging = vec![];
                    for (k, v) in dict.iter() {
                        let mut v = v.clone();
                        herschrijf_waarde(&mut v, h);
                        w.push((k.clone(), Some(v)));
                    }
                    for s in &sleutels {
                        if dict.get(s).is_none() {
                            w.push((s.clone(), None));
                        }
                    }
                    w.retain(|(k, v)| kent_mac(k, mac_v) || {
                        if v.is_some() {
                            onbekend.push(k.clone());
                        }
                        false
                    });
                    let (g, m) = defaults::schrijf(h, &domein, host, &w)?;
                    gezet += g;
                    mis.extend(m);
                }
                if let Some(d) = def(Os::Mac, &inh.id) {
                    na.extend(d.na.iter().map(|o| o.iter().map(|s| s.to_string()).collect()));
                }
            }
            (Os::Windows, Os::Windows) => {
                let sleutels = lees_win(map)?;
                for (sleutel, waarden) in &sleutels {
                    let waarden: Vec<register::Waarde> = waarden
                        .iter()
                        .filter(|w| kent_win(&w.n, win_b) || {
                            onbekend.push(w.n.clone());
                            false
                        })
                        .map(|w| register::Waarde { v: herschrijf_thuis(&w.v, &h.bron.thuis, bron, &h.thuis, doel), ..w.clone() })
                        .collect();
                    let (g, m) = register::schrijf(h, sleutel, &waarden, &[])?;
                    gezet += g;
                    mis.extend(m);
                }
                if let Some(d) = def(Os::Windows, &inh.id) {
                    na.extend(d.na.iter().map(|o| o.iter().map(|s| s.to_string()).collect()));
                }
            }
            (Os::Mac, Os::Windows) => {
                let delen = lees_mac_delen(inh, map)?;
                let v = kruis::mac_naar_win(&inh.id, &delen);
                if v.waarden.is_empty() {
                    return Ok(niet_over(inh, kruis_dekking(&inh.id)));
                }
                for (sleutel, waarden) in &v.waarden {
                    let (g, m) = register::schrijf(h, sleutel, waarden, &[])?;
                    gezet += g;
                    mis.extend(m);
                }
                u.regels.extend(v.regels);
            }
            (Os::Windows, Os::Mac) => {
                let sleutels = lees_win(map)?;
                let v = kruis::win_naar_mac(&inh.id, &sleutels);
                if v.waarden.is_empty() {
                    return Ok(niet_over(inh, kruis_dekking(&inh.id)));
                }
                for (domein, host, w) in &v.waarden {
                    let (g, m) = defaults::schrijf(h, domein, *host, w)?;
                    gezet += g;
                    mis.extend(m);
                }
                u.regels.extend(v.regels);
                na.push(ACTIVATE.iter().map(|s| s.to_string()).collect());
            }
        }
        if !onbekend.is_empty() {
            u.regels.push(Tekst::new(
                format!("Overgeslagen omdat dit systeem ze nog niet kent: {}", onbekend.join(", ")),
                format!("Skipped because this system does not know them yet: {}", onbekend.join(", ")),
            ));
        }
        for o in &na {
            let a: Vec<&str> = o.iter().map(|s| s.as_str()).collect();
            h.na(&a);
        }
        u.regels.insert(0, if gezet == 0 && mis.is_empty() {
            Tekst::new("Stond al goed", "Already set")
        } else {
            let t = telling(gezet);
            Tekst::new(format!("{} gezet", t.nl), format!("{} set", t.en))
        });
        if !mis.is_empty() {
            u.status = Status::Deels;
            u.regels.push(Tekst::new(format!("Lukte niet: {}", mis.join(", ")), format!("Failed: {}", mis.join(", "))));
        }
        if matches!(inh.id.as_str(), "systeem:uiterlijk" | "systeem:regio" | "systeem:trackpad" | "systeem:muis" | "systeem:toetsenbord") {
            u.regels.push(Tekst::new("Helemaal zichtbaar na opnieuw inloggen", "Fully visible after signing in again"));
        }
        Ok(u)
    }
}

/// Uitkomst voor iets dat niet naar dit OS kan.
pub fn niet_over(inh: &OnderdeelInhoud, d: Dekking) -> Uitkomst {
    let mut u = Uitkomst::gelukt(&inh.id);
    u.status = Status::Overgeslagen;
    match d {
        Dekking::Niet(t) | Dekking::Deels(t) => u.regels.push(t),
        Dekking::Volledig => {}
    }
    u
}
