//! Safari (alleen Mac als bron): bladwijzers en leeslijst (`Bookmarks.plist`),
//! geschiedenis (`History.db`), cookies (`Cookies.binarycookies`). Lezen vraagt
//! Volledige schijftoegang. Wachtwoorden zitten in de iCloud-sleutelhanger en
//! komen daarmee vanzelf; dat zeggen we. Naar Windows: bladwijzers en leeslijst
//! in de standaardbrowser.

use super::bladwijzers;
use super::sqlite;
use super::{onder, os_str, t};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Toestemming, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::Result;
use std::path::Path;

/// (pad in de bundel, pad onder de thuismap). Wat er is gaat mee.
pub const BESTANDEN: &[(&str, &str)] = &[
    ("Safari/Bookmarks.plist", "Library/Safari/Bookmarks.plist"),
    ("Safari/History.db", "Library/Safari/History.db"),
    ("Safari/TopSites.plist", "Library/Safari/TopSites.plist"),
    ("Cookies/container.binarycookies", "Library/Containers/com.apple.Safari/Data/Library/Cookies/Cookies.binarycookies"),
    ("Cookies/Cookies.binarycookies", "Library/Cookies/Cookies.binarycookies"),
];

fn icloud_stap() -> Stap {
    Stap {
        tekst: t(
            "Wachtwoorden uit Safari komen via iCloud: log op je nieuwe Mac in met dezelfde Apple Account en zet Wachtwoorden en sleutelhanger aan.",
            "Safari passwords come through iCloud: sign in on your new Mac with the same Apple Account and turn on Passwords and Keychain.",
        ),
        open: Some("x-apple.systempreferences:com.apple.systempreferences.AppleIDSettings".into()),
        knop: Some(t("Open iCloud-instellingen", "Open iCloud settings")),
    }
}

pub struct SafariVerzamelaar;

impl Verzamelaar for SafariVerzamelaar {
    fn naam(&self) -> &'static str {
        "safari"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        if omg.apparaat.os != Os::Mac || !onder(&omg.thuis, "Library/Safari").exists() {
            return Ok(vec![]);
        }
        // Safari nooit gebruikt: de map bestaat, de bestanden niet. Niets mee te nemen.
        // (Zonder Volledige schijftoegang geeft macOS geen "bestaat niet" maar "geen toegang".)
        let afwezig = |rel: &str| matches!(onder(&omg.thuis, rel).symlink_metadata(), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
        if BESTANDEN.iter().all(|(_, rel)| afwezig(rel)) {
            return Ok(vec![]);
        }
        let mut grootte = 0;
        for (_, rel) in BESTANDEN {
            grootte += onder(&omg.thuis, rel).metadata().map(|m| m.len()).unwrap_or(0);
        }
        let bladw = bladwijzers::uit_safari(&onder(&omg.thuis, "Library/Safari/Bookmarks.plist")).map(|k| bladwijzers::Knoop::aantal_links(&k)).ok();
        let uitleg = match bladw {
            Some(n) => t(&format!("{n} bladwijzers en leeslijst, geschiedenis, ingelogde sites"), &format!("{n} bookmarks and reading list, history, signed-in sites")),
            None => t("Bladwijzers, leeslijst, geschiedenis, ingelogde sites", "Bookmarks, reading list, history, signed-in sites"),
        };
        Ok(vec![Onderdeel {
            id: "browser:safari".into(),
            soort: Soort::Browsers,
            naam: t("Safari", "Safari"),
            uitleg: Some(uitleg),
            grootte,
            aantal: None,
            standaard_aan: true,
            hoort_bij: None,
            naar_mac: Dekking::Deels(t("Wachtwoorden komen via iCloud, niet via Hop.", "Passwords come through iCloud, not through Hop.")),
            naar_windows: Dekking::Deels(t(
                "Alleen bladwijzers en leeslijst, in je standaardbrowser. Wachtwoorden: gebruik iCloud voor Windows.",
                "Only bookmarks and reading list, in your default browser. Passwords: use iCloud for Windows.",
            )),
            icoon: None,
            vraagt: if omg.volledige_schijftoegang { vec![] } else { vec![Toestemming::VolledigeSchijftoegang] },
            sluit_eerst: vec!["Safari".into()],
            meta: serde_json::Value::Null,
        }])
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let mut totaal = 0;
        let mut mee = vec![];
        for (doel, rel) in BESTANDEN {
            let p = onder(&omg.thuis, rel);
            if !p.is_file() {
                continue;
            }
            let r = if sqlite::is_sqlite(&p) {
                let tmp = sqlite::tijdelijk_pad("db");
                sqlite::kopie(&p, &tmp.0).and_then(|_| pak.bestand(doel, &tmp.0))
            } else {
                pak.bestand(doel, &p)
            };
            if r.is_ok() {
                totaal += p.metadata().map(|m| m.len()).unwrap_or(0);
                mee.push(*doel);
            }
        }
        if mee.is_empty() {
            anyhow::bail!("Safari-gegevens niet te lezen; geef Hop Volledige schijftoegang");
        }
        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: Soort::Browsers,
            naam: o.naam.clone(),
            code: "browser.safari".into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte: totaal,
            meta: serde_json::json!({ "os": os_str(omg.apparaat.os), "bestanden": mee }),
        })
    }
}

pub struct SafariHersteller;

impl Hersteller for SafariHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["browser.safari"]
    }

    fn sluit_eerst(&self, _inhoud: &OnderdeelInhoud) -> Vec<String> {
        if Os::huidig() == Os::Mac { vec!["Safari".into()] } else { vec![] }
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        if h.doel.os == Os::Windows {
            let knopen = bladwijzers::uit_safari(&map.join("Safari/Bookmarks.plist")).unwrap_or_default();
            let mut u = bladwijzers::naar_standaard(&inhoud.id, &knopen, "Safari", h)?;
            if u.status == crate::model::Status::Gelukt {
                u.status = crate::model::Status::Deels;
            }
            u.regels.push(t("Geschiedenis en ingelogde sites van Safari gaan niet naar Windows", "Safari history and signed-in sites cannot move to Windows"));
            u.handmatig.push(Stap {
                tekst: t("Wachtwoorden uit Safari: installeer iCloud voor Windows en zet Wachtwoorden aan.", "Safari passwords: install iCloud for Windows and turn on Passwords."),
                open: Some("ms-windows-store://pdp/?productid=9PKTQ5699M62".into()),
                knop: Some(t("iCloud voor Windows", "iCloud for Windows")),
            });
            return Ok(u);
        }
        let mut u = Uitkomst::gelukt(&inhoud.id);
        let mut n = 0;
        for (doel, rel) in BESTANDEN {
            let bron = map.join(doel);
            if bron.is_file() {
                h.plaats(&bron, &onder(&h.thuis, rel))?;
                n += 1;
            }
        }
        u.regels.push(t(&format!("{n} Safari-bestanden neergezet: bladwijzers, leeslijst, geschiedenis, cookies"), &format!("{n} Safari files restored: bookmarks, reading list, history, cookies")));
        u.handmatig.push(icloud_stap());
        Ok(u)
    }
}
