//! `sleutels:sleutelhanger` (Mac) en `sleutels:referenties` (Windows): opgeslagen
//! inloggegevens van programma's en CLI's (gh, docker, Claude Code, ...).
//!
//! Mac: lijst eerst zonder geheimen, dan per item lezen (de Mac vraagt per item om
//! het wachtwoord, het scherm kondigt dat aan). iCloud-items staan niet in de
//! lijst van `dump-keychain` (die synchroniseren zelf). Op het doel schrijven we
//! alleen items die er nog niet zijn; bestaande blijven onaangeroerd.
//! Windows: generieke referenties van de gebruiker, zonder de referenties die aan
//! dit apparaat of een Microsoft-account vastzitten.

use super::referenties_win::{hoort_bij_apparaat, Referentie};
use super::sleutelhanger_mac::{Item, Sleutelhanger};
use super::{onder, os_str, t, Diensten};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Status, Toestemming, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::{bail, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Hoort dit item bij een ander onderdeel of bij macOS zelf?
pub fn is_overig(i: &Item) -> bool {
    const SYSTEEM: &[&str] = &[
        "com.apple.", "Apple", "iCloud", "AirPort", "Safari", "Siri", "CloudKit", "MetadataKeychain", "NetworkServiceProxy",
        "ids:", "IDS", "Handoff", "AirPlay", "GameCenter", "Find My", "FMIP", "Continuity", "BluetoothGlobal", "accountsd",
        "TelephonyUtilities", "WebKit", "com.microsoft.adalcache", "Hop",
    ];
    if i.dienst.is_empty() || i.dienst.ends_with(" Safe Storage") {
        return false;
    }
    !SYSTEEM.iter().any(|s| i.dienst.starts_with(s))
}

/// De sleutelhanger om te lezen: een opgegeven proefsleutelhanger, anders de
/// inlogsleutelhanger in de thuismap, anders de standaard.
pub fn sleutelhanger_pad(d: &Diensten, thuis: &Path) -> Option<PathBuf> {
    if let Some(p) = &d.sleutelhanger {
        return Some(p.clone());
    }
    let login = onder(thuis, "Library/Keychains/login.keychain-db");
    login.is_file().then_some(login)
}

#[derive(Serialize, Deserialize)]
struct Bewaard {
    dienst: String,
    account: String,
    label: Option<String>,
    geheim: String,
}

pub struct SleutelsVerzamelaar {
    pub d: Diensten,
}

/// Boven dit aantal wachtwoordvragen staat de sleutelhanger standaard uit.
const VEEL_VRAGEN: u32 = 5;

impl Verzamelaar for SleutelsVerzamelaar {
    fn naam(&self) -> &'static str {
        "sleutels"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        match omg.apparaat.os {
            Os::Mac => {
                let kc = Sleutelhanger::new(omg.uitvoerder.as_ref(), sleutelhanger_pad(&self.d, &omg.thuis));
                let items: Vec<Item> = match kc.lijst() {
                    Ok(l) => l.into_iter().filter(is_overig).collect(),
                    Err(_) => return Ok(vec![]),
                };
                if items.is_empty() {
                    return Ok(vec![]);
                }
                let n = items.len() as u32;
                Ok(vec![Onderdeel {
                    id: "sleutels:sleutelhanger".into(),
                    soort: Soort::Sleutels,
                    naam: t("Sleutelhanger", "Keychain"),
                    // Meer dan een handvol vragen is voor de meeste mensen te veel: dan
                    // staat het uit, en zegt de uitleg waarom.
                    uitleg: Some(if n <= VEEL_VRAGEN {
                        t(
                            &format!("{n} opgeslagen inloggegevens van programma's. Je Mac vraagt per item je wachtwoord."),
                            &format!("{n} saved sign-ins of apps. Your Mac asks for your password for each one."),
                        )
                    } else {
                        t(
                            &format!("{n} opgeslagen inloggegevens van programma's. Staat uit: je Mac zou {n} keer je wachtwoord vragen."),
                            &format!("{n} saved sign-ins of apps. Off by default: your Mac would ask for your password {n} times."),
                        )
                    }),
                    grootte: 0,
                    aantal: Some(n as u64),
                    standaard_aan: n <= VEEL_VRAGEN,
                    hoort_bij: None,
                    naar_mac: Dekking::Volledig,
                    naar_windows: Dekking::Niet(t(
                        "Windows bewaart inloggegevens anders. Log op je nieuwe computer opnieuw in bij je programma's.",
                        "Windows stores sign-ins differently. Sign in to your apps again on your new computer.",
                    )),
                    icoon: None,
                    vraagt: vec![Toestemming::Sleutelhanger { aantal: n }],
                    sluit_eerst: vec![],
                    meta: serde_json::json!({ "items": items }),
                }])
            }
            Os::Windows => {
                let n = match self.d.referenties.lijst() {
                    Ok(l) => l.iter().filter(|r| !hoort_bij_apparaat(&r.doel)).count(),
                    Err(_) => 0,
                };
                if n == 0 {
                    return Ok(vec![]);
                }
                Ok(vec![Onderdeel {
                    id: "sleutels:referenties".into(),
                    soort: Soort::Sleutels,
                    naam: t("Referentiebeheer", "Credential Manager"),
                    uitleg: Some(t(&format!("{n} opgeslagen inloggegevens van programma's"), &format!("{n} saved sign-ins of apps"))),
                    grootte: 0,
                    aantal: Some(n as u64),
                    standaard_aan: true,
                    hoort_bij: None,
                    naar_mac: Dekking::Niet(t(
                        "De Mac bewaart inloggegevens anders. Log op je nieuwe Mac opnieuw in bij je programma's.",
                        "The Mac stores sign-ins differently. Sign in to your apps again on your new Mac.",
                    )),
                    naar_windows: Dekking::Volledig,
                    icoon: None,
                    vraagt: vec![],
                    sluit_eerst: vec![],
                    meta: serde_json::Value::Null,
                }])
            }
        }
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let (code, aantal, mislukt) = match omg.apparaat.os {
            Os::Mac => {
                let items: Vec<Item> = serde_json::from_value(o.meta.get("items").cloned().unwrap_or_default()).unwrap_or_default();
                let kc = Sleutelhanger::new(omg.uitvoerder.as_ref(), sleutelhanger_pad(&self.d, &omg.thuis));
                let mut bewaard = vec![];
                let mut mislukt = 0u64;
                for i in &items {
                    if pak.geannuleerd() {
                        bail!("geannuleerd");
                    }
                    if omg.proef {
                        continue;
                    }
                    match kc.lees(&i.dienst, Some(&i.account)) {
                        Ok(g) => bewaard.push(Bewaard { dienst: i.dienst.clone(), account: i.account.clone(), label: i.label.clone(), geheim: B64.encode(g) }),
                        Err(_) => mislukt += 1,
                    }
                }
                pak.gegevens("items.json", &serde_json::to_vec(&bewaard)?)?;
                ("sleutels.sleutelhanger", bewaard.len(), mislukt)
            }
            Os::Windows => {
                let refs: Vec<Referentie> = self.d.referenties.lijst()?.into_iter().filter(|r| !hoort_bij_apparaat(&r.doel)).collect();
                pak.gegevens("referenties.json", &serde_json::to_vec(&refs)?)?;
                ("sleutels.referenties", refs.len(), 0)
            }
        };
        Ok(OnderdeelInhoud {
            id: o.id.clone(),
            soort: Soort::Sleutels,
            naam: o.naam.clone(),
            code: code.into(),
            map: onderdeel_map(&o.id),
            hoort_bij: None,
            grootte: 0,
            meta: serde_json::json!({ "os": os_str(omg.apparaat.os), "aantal": aantal, "niet_gelezen": mislukt }),
        })
    }
}

pub struct SleutelsHersteller {
    pub d: Diensten,
}

impl Hersteller for SleutelsHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["sleutels.sleutelhanger", "sleutels.referenties"]
    }

    fn neerzetten(&self, inhoud: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let mut u = Uitkomst::gelukt(&inhoud.id);
        let niet_gelezen = inhoud.meta.get("niet_gelezen").and_then(|v| v.as_u64()).unwrap_or(0);
        let (mut gezet, mut stond) = (0u64, 0u64);
        match (inhoud.code.as_str(), h.doel.os) {
            ("sleutels.sleutelhanger", Os::Mac) => {
                let items: Vec<Bewaard> = serde_json::from_slice(&fs::read(map.join("items.json"))?)?;
                let pad = self.d.sleutelhanger.clone();
                for i in items {
                    let uit = h.uitvoerder.clone();
                    let kc = Sleutelhanger::new(uit.as_ref(), pad.clone());
                    if kc.bestaat(&i.dienst, Some(&i.account))? {
                        stond += 1;
                        continue;
                    }
                    let geheim = B64.decode(&i.geheim)?;
                    if kc.schrijf(&i.dienst, &i.account, i.label.as_deref(), &geheim, &[]).is_err() {
                        u.status = Status::Deels;
                        continue;
                    }
                    let tegen = kc.verwijder_opdracht(&i.dienst, &i.account);
                    let r: Vec<&str> = tegen.iter().map(|s| s.as_str()).collect();
                    h.bij_terugdraaien("security", &r);
                    gezet += 1;
                }
            }
            ("sleutels.referenties", Os::Windows) => {
                let refs: Vec<Referentie> = serde_json::from_slice(&fs::read(map.join("referenties.json"))?)?;
                for r in refs {
                    if self.d.referenties.bestaat(&r.doel)? {
                        stond += 1;
                        continue;
                    }
                    if self.d.referenties.schrijf(&r).is_err() {
                        u.status = Status::Deels;
                        continue;
                    }
                    h.bij_terugdraaien("cmdkey", &[&format!("/delete:{}", r.doel)]);
                    gezet += 1;
                }
            }
            _ => {
                u.status = Status::Overgeslagen;
                u.regels.push(t(
                    "Opgeslagen inloggegevens gaan niet tussen Mac en Windows. Log opnieuw in bij je programma's.",
                    "Saved sign-ins cannot move between Mac and Windows. Sign in to your apps again.",
                ));
                return Ok(u);
            }
        }
        u.regels.push(t(&format!("{gezet} inloggegevens gezet"), &format!("{gezet} sign-ins restored")));
        if stond > 0 {
            u.regels.push(t(&format!("{stond} stonden er al en zijn niet veranderd"), &format!("{stond} were already there and were left alone")));
        }
        if niet_gelezen > 0 {
            u.status = Status::Deels;
            u.regels.push(t(
                &format!("{niet_gelezen} konden op het oude apparaat niet gelezen worden (geweigerd)"),
                &format!("{niet_gelezen} could not be read on the old device (denied)"),
            ));
        }
        Ok(u)
    }
}
