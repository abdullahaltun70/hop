//! Vertalen van systeeminstellingen tussen Mac en Windows. Bewust een kleine tabel:
//!
//! | Wat                | Mac                                        | Windows                                              |
//! |--------------------|--------------------------------------------|------------------------------------------------------|
//! | donker of licht    | `AppleInterfaceStyle` = "Dark" of afwezig  | `Personalize\AppsUseLightTheme`, `SystemUsesLightTheme` |
//! | natuurlijk scrollen| `com.apple.swipescrolldirection` (standaard aan) | `PrecisionTouchPad\ScrollDirection` 0 (standaard) of ffffffff (omgekeerd) |
//! | herhaalsnelheid    | `KeyRepeat` (x 15 ms), `InitialKeyRepeat` (x 15 ms) | `Keyboard\KeyboardSpeed` 0..31, `KeyboardDelay` 0..3 |
//! | 24-uursklok        | `AppleICUForce24HourTime` / `AppleICUForce12HourTime` | `International\sShortTime`, `sTimeFormat`, `iTime`   |
//!
//! Achtergrond en lettertypen gaan als bestand (zie `extra.rs`).

use super::defaults::Wijziging;
use super::instellingen::{MacDelen, INTERNATIONAL, KEYBOARD, PERSONALIZE, TOUCHPAD};
use super::register::{Sleutels, Waarde};
use crate::model::Tekst;
use plist_s as plist;
use plist::Value;

const G: &str = "NSGlobalDomain";

#[derive(Default)]
pub struct NaarWin {
    pub waarden: Vec<(String, Vec<Waarde>)>,
    pub regels: Vec<Tekst>,
}

#[derive(Default)]
pub struct NaarMac {
    pub waarden: Vec<(String, bool, Wijziging)>,
    pub regels: Vec<Tekst>,
}

fn mac<'a>(delen: &'a MacDelen, domein: &str, sleutel: &str) -> Option<&'a Value> {
    delen.iter().filter(|d| d.0 == domein).find_map(|d| d.2.get(sleutel))
}

fn getal(v: &Value) -> Option<f64> {
    v.as_signed_integer().map(|i| i as f64).or(v.as_real()).or_else(|| v.as_string().and_then(|s| s.parse().ok()))
}

fn waar(v: &Value) -> Option<bool> {
    v.as_boolean().or_else(|| v.as_signed_integer().map(|i| i != 0))
}

fn win<'a>(s: &'a Sleutels, sleutel: &str, naam: &str) -> Option<&'a Waarde> {
    s.get(sleutel)?.iter().find(|w| w.n.eq_ignore_ascii_case(naam))
}

/// Mac-herhaling (eenheden van 15 ms) naar Windows-snelheid 0..31.
pub fn herhaling_naar_win(key_repeat: f64) -> u32 {
    if key_repeat >= 120.0 {
        return 0;
    }
    let interval = (key_repeat.max(1.0)) * 15.0;
    let per_seconde = 1000.0 / interval;
    ((per_seconde - 2.5) * 31.0 / 27.5).round().clamp(0.0, 31.0) as u32
}

/// Windows-snelheid 0..31 naar Mac-herhaling (eenheden van 15 ms).
pub fn herhaling_naar_mac(snelheid: u32) -> i64 {
    let per_seconde = 2.5 + snelheid.min(31) as f64 * 27.5 / 31.0;
    (1000.0 / per_seconde / 15.0).round().clamp(2.0, 120.0) as i64
}

/// Mac-wachttijd (eenheden van 15 ms) naar Windows 0..3 (250 tot 1000 ms).
pub fn wachttijd_naar_win(initial: f64) -> u32 {
    (initial * 15.0 / 250.0 - 1.0).round().clamp(0.0, 3.0) as u32
}

pub fn wachttijd_naar_mac(delay: u32) -> i64 {
    ((delay.min(3) as f64 + 1.0) * 250.0 / 15.0).round().clamp(15.0, 120.0) as i64
}

pub fn mac_naar_win(id: &str, delen: &MacDelen) -> NaarWin {
    let mut uit = NaarWin::default();
    match id {
        "systeem:uiterlijk" => {
            let donker = mac(delen, G, "AppleInterfaceStyle").and_then(|v| v.as_string()) == Some("Dark");
            let licht = if donker { 0 } else { 1 };
            uit.waarden.push((PERSONALIZE.into(), vec![Waarde::dword("AppsUseLightTheme", licht), Waarde::dword("SystemUsesLightTheme", licht)]));
            uit.regels.push(if donker { Tekst::new("Donker uiterlijk", "Dark mode") } else { Tekst::new("Licht uiterlijk", "Light mode") });
        }
        "systeem:trackpad" => {
            let natuurlijk = mac(delen, G, "com.apple.swipescrolldirection").and_then(waar).unwrap_or(true);
            uit.waarden.push((TOUCHPAD.into(), vec![Waarde::dword("ScrollDirection", if natuurlijk { 0 } else { u32::MAX })]));
            uit.regels.push(if natuurlijk {
                Tekst::new("Scrollen zoals op de Mac (inhoud volgt je vingers)", "Scrolling like on the Mac (content follows your fingers)")
            } else {
                Tekst::new("Scrollrichting omgekeerd, zoals je gewend was", "Reversed scroll direction, as you were used to")
            });
        }
        "systeem:toetsenbord" => {
            let mut w = vec![];
            if let Some(k) = mac(delen, G, "KeyRepeat").and_then(getal) {
                w.push(Waarde::tekst("KeyboardSpeed", &herhaling_naar_win(k).to_string()));
            }
            if let Some(k) = mac(delen, G, "InitialKeyRepeat").and_then(getal) {
                w.push(Waarde::tekst("KeyboardDelay", &wachttijd_naar_win(k).to_string()));
            }
            if !w.is_empty() {
                uit.waarden.push((KEYBOARD.into(), w));
                uit.regels.push(Tekst::new("Herhaalsnelheid van toetsen", "Key repeat rate"));
            }
        }
        "systeem:regio" => {
            let w = if mac(delen, G, "AppleICUForce24HourTime").and_then(waar) == Some(true) {
                Some(("HH:mm", "HH:mm:ss", "1"))
            } else if mac(delen, G, "AppleICUForce12HourTime").and_then(waar) == Some(true) {
                Some(("h:mm tt", "h:mm:ss tt", "0"))
            } else {
                None
            };
            if let Some((kort, lang, i)) = w {
                uit.waarden.push((
                    INTERNATIONAL.into(),
                    vec![Waarde::tekst("sShortTime", kort), Waarde::tekst("sTimeFormat", lang), Waarde::tekst("iTime", i)],
                ));
                uit.regels.push(if i == "1" { Tekst::new("24-uursklok", "24-hour clock") } else { Tekst::new("12-uursklok", "12-hour clock") });
            }
        }
        _ => {}
    }
    uit
}

pub fn win_naar_mac(id: &str, s: &Sleutels) -> NaarMac {
    let mut uit = NaarMac::default();
    match id {
        "systeem:uiterlijk" => {
            if let Some(w) = win(s, PERSONALIZE, "AppsUseLightTheme") {
                let donker = w.als_getal() == Some(0);
                uit.waarden.push((
                    G.into(),
                    false,
                    vec![
                        ("AppleInterfaceStyle".into(), donker.then(|| Value::String("Dark".into()))),
                        ("AppleInterfaceStyleSwitchesAutomatically".into(), None),
                    ],
                ));
                uit.regels.push(if donker { Tekst::new("Donker uiterlijk", "Dark mode") } else { Tekst::new("Licht uiterlijk", "Light mode") });
            }
        }
        "systeem:muis" => {
            if let Some(w) = win(s, TOUCHPAD, "ScrollDirection") {
                let natuurlijk = w.als_getal() == Some(0);
                uit.waarden.push((G.into(), false, vec![("com.apple.swipescrolldirection".into(), Some(Value::Boolean(natuurlijk)))]));
                uit.regels.push(Tekst::new("Scrollrichting zoals je gewend was", "Scroll direction as you were used to"));
            }
        }
        "systeem:toetsenbord" => {
            let mut w: Wijziging = vec![];
            if let Some(v) = win(s, KEYBOARD, "KeyboardSpeed").and_then(|w| w.als_getal()) {
                w.push(("KeyRepeat".into(), Some(Value::Integer(herhaling_naar_mac(v as u32).into()))));
            }
            if let Some(v) = win(s, KEYBOARD, "KeyboardDelay").and_then(|w| w.als_getal()) {
                w.push(("InitialKeyRepeat".into(), Some(Value::Integer(wachttijd_naar_mac(v as u32).into()))));
            }
            if !w.is_empty() {
                uit.waarden.push((G.into(), false, w));
                uit.regels.push(Tekst::new("Herhaalsnelheid van toetsen", "Key repeat rate"));
            }
        }
        "systeem:regio" => {
            let kort = win(s, INTERNATIONAL, "sShortTime").map(|w| w.v.clone());
            let i = win(s, INTERNATIONAL, "iTime").map(|w| w.v.clone());
            if kort.is_some() || i.is_some() {
                let h24 = i.as_deref() == Some("1") || kort.as_deref().is_some_and(|k| k.contains('H'));
                uit.waarden.push((
                    G.into(),
                    false,
                    vec![
                        ("AppleICUForce24HourTime".into(), h24.then_some(Value::Boolean(true))),
                        ("AppleICUForce12HourTime".into(), (!h24).then_some(Value::Boolean(true))),
                    ],
                ));
                uit.regels.push(if h24 { Tekst::new("24-uursklok", "24-hour clock") } else { Tekst::new("12-uursklok", "12-hour clock") });
            }
        }
        _ => {}
    }
    uit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn herhaling_heen_en_terug() {
        // Mac snelste (2 = 30 ms) is ongeveer Windows 31; Mac standaard (6 = 90 ms) ongeveer 10.
        assert_eq!(herhaling_naar_win(2.0), 31);
        assert_eq!(herhaling_naar_win(6.0), 10);
        assert_eq!(herhaling_naar_win(120.0), 0);
        assert_eq!(herhaling_naar_mac(31), 2);
        assert_eq!(herhaling_naar_mac(10), 6);
        assert_eq!(wachttijd_naar_win(15.0), 0);
        assert_eq!(wachttijd_naar_win(68.0), 3);
        assert_eq!(wachttijd_naar_mac(0), 17);
    }
}
