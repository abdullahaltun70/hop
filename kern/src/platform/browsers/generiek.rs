//! Opgeslagen inloggegevens van programma's en CLI's.
//!
//! Mac: de lijst komt eerst zonder geheimen (`dump-keychain`), daarna lezen we
//! per item (de Mac vraagt per item om het wachtwoord; het scherm kondigt dat
//! aan). iCloud-items staan niet in die lijst; die synchroniseren zelf. De items
//! vallen in groepen, elk een eigen onderdeel dat aan het onderdeel van stroom S
//! hangt:
//! - `sleutels:cli-gh` (dienst `gh:<host>`) hoort bij `dev:cli:gh`
//! - `sleutels:cli-docker` (label `Docker Credentials`) bij `dev:cli:docker`
//! - `sleutels:cli-supabase` (dienst `Supabase CLI`) bij `dev:cli:supabase`
//! - `sleutels:cli-claude` (dienst `Claude Code-credentials`) bij `dev:cli:claude`
//! - `sleutels:git` (internetwachtwoorden van git-credential-osxkeychain) bij `dev:git`
//! - `sleutels:ssh` (label `SSH: <pad>`) bij `dev:ssh`
//! - `sleutels:sleutelhanger`: de rest.
//!
//! Op het doel schrijven we alleen items die er nog niet zijn. Paden onder de oude
//! thuismap en de oude gebruikersnaam in account en label worden herschreven naar
//! het doel. Kruislings: Claude Code naar zijn bestand `~/.claude/.credentials.json`
//! (zo bewaart Claude Code het op Windows); de rest krijgt een stap "log opnieuw in".
//!
//! Windows: `sleutels:referenties`, generieke referenties van de gebruiker, zonder
//! de referenties die aan dit apparaat of een Microsoft-account vastzitten.

use super::referenties_win::{hoort_bij_apparaat, Referentie};
use super::sleutelhanger_mac::{Item, Sleutelhanger};
use super::{onder, os_str, t, Diensten};
use crate::bundel::onderdeel_map;
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Tekst, Toestemming, Uitkomst};
use crate::pak::Inpakker;
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use anyhow::{bail, Result};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Een groep sleutelhangeritems die samen één onderdeel vormen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Groep {
    pub id: &'static str,
    pub naam: (&'static str, &'static str),
    pub hoort_bij: Option<&'static str>,
    /// Opdracht om op een ander OS opnieuw in te loggen, voor de stap.
    pub opnieuw: Option<&'static str>,
}

pub const GROEPEN: &[Groep] = &[
    Groep { id: "sleutels:cli-gh", naam: ("Inlog van GitHub CLI", "GitHub CLI sign-in"), hoort_bij: Some("dev:cli:gh"), opnieuw: Some("gh auth login") },
    Groep { id: "sleutels:cli-docker", naam: ("Inlog van Docker", "Docker sign-in"), hoort_bij: Some("dev:cli:docker"), opnieuw: Some("docker login") },
    Groep { id: "sleutels:cli-supabase", naam: ("Inlog van Supabase CLI", "Supabase CLI sign-in"), hoort_bij: Some("dev:cli:supabase"), opnieuw: Some("supabase login") },
    Groep { id: "sleutels:cli-claude", naam: ("Inlog van Claude Code", "Claude Code sign-in"), hoort_bij: Some("dev:cli:claude"), opnieuw: None },
    Groep { id: "sleutels:git", naam: ("Git-inlog (https)", "Git sign-in (https)"), hoort_bij: Some("dev:git"), opnieuw: Some("git push") },
    Groep { id: "sleutels:ssh", naam: ("Wachtzinnen van ssh-sleutels", "SSH key passphrases"), hoort_bij: Some("dev:ssh"), opnieuw: Some("ssh-add") },
    Groep { id: "sleutels:sleutelhanger", naam: ("Sleutelhanger", "Keychain"), hoort_bij: None, opnieuw: None },
];

/// Hoort dit item bij macOS zelf, bij een browser of bij een app-sleutel? Dan niet hier.
pub fn is_overig(i: &Item) -> bool {
    const SYSTEEM: &[&str] = &[
        "com.apple.", "Apple", "iCloud", "AirPort", "Safari", "Siri", "CloudKit", "MetadataKeychain", "NetworkServiceProxy",
        "ids:", "IDS", "Handoff", "AirPlay", "GameCenter", "Find My", "FMIP", "Continuity", "BluetoothGlobal", "accountsd",
        "TelephonyUtilities", "WebKit", "com.microsoft.adalcache", "Hop", "nl.aaltun.hop",
    ];
    let naam = if i.is_inet() { i.server.clone().unwrap_or_default() } else { i.dienst.clone() };
    if naam.is_empty() || naam.ends_with(" Safe Storage") {
        return false;
    }
    let label = i.label.as_deref().unwrap_or_default();
    !SYSTEEM.iter().any(|s| naam.starts_with(s) || label.starts_with(s)) && !naam.ends_with(".apple.com") && !naam.ends_with("icloud.com")
}

/// In welke groep valt dit item?
pub fn groep_van(i: &Item) -> &'static Groep {
    let label = i.label.as_deref().unwrap_or_default();
    let id = if label == "Docker Credentials" {
        "sleutels:cli-docker"
    } else if label.starts_with("SSH: ") {
        "sleutels:ssh"
    } else if !i.is_inet() && i.dienst.starts_with("gh:") {
        "sleutels:cli-gh"
    } else if !i.is_inet() && i.dienst == "Supabase CLI" {
        "sleutels:cli-supabase"
    } else if !i.is_inet() && i.dienst.starts_with("Claude Code-credentials") {
        "sleutels:cli-claude"
    } else if i.is_inet() && i.soort.as_deref() != Some("Web form password") && matches!(i.protocol.as_deref(), Some("htps") | Some("http") | None) {
        "sleutels:git"
    } else {
        "sleutels:sleutelhanger"
    };
    GROEPEN.iter().find(|g| g.id == id).expect("groep")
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
    item: Item,
    geheim: String,
}

/// Oude thuismap en gebruikersnaam vervangen door die van het doel.
pub fn herschrijf(i: &Item, h: &Herstel) -> Item {
    let mut n = i.clone();
    let oud = h.bron.thuis.to_string_lossy().into_owned();
    let nieuw = h.thuis.to_string_lossy().into_owned();
    let vervang = |s: &str| if !oud.is_empty() && s.contains(&oud) { s.replace(&oud, &nieuw) } else { s.to_string() };
    n.account = vervang(&n.account);
    if !h.bron.gebruiker.is_empty() && n.account == h.bron.gebruiker {
        n.account = h.doel.gebruiker.clone();
    }
    n.label = n.label.as_deref().map(vervang);
    n.dienst = vervang(&n.dienst);
    n
}

/// Boven dit aantal wachtwoordvragen staat een groep standaard uit.
const VEEL_VRAGEN: usize = 5;

fn tekst_aantal(n: usize) -> Tekst {
    if n <= VEEL_VRAGEN {
        t(&format!("{n} opgeslagen inloggegevens. Je Mac vraagt per item je wachtwoord."), &format!("{n} saved sign-ins. Your Mac asks for your password for each one."))
    } else {
        t(
            &format!("{n} opgeslagen inloggegevens. Staat uit: je Mac zou {n} keer je wachtwoord vragen."),
            &format!("{n} saved sign-ins. Off by default: your Mac would ask for your password {n} times."),
        )
    }
}

fn dekking_windows(g: &Groep) -> Dekking {
    match (g.id, g.opnieuw) {
        ("sleutels:cli-claude", _) => Dekking::Volledig,
        (_, Some(o)) => Dekking::Niet(t(
            &format!("Windows bewaart deze inlog anders. Log daar opnieuw in met \"{o}\"."),
            &format!("Windows stores this sign-in differently. Sign in again there with \"{o}\"."),
        )),
        _ => Dekking::Niet(t(
            "Windows bewaart inloggegevens anders. Log op je nieuwe computer opnieuw in bij je programma's.",
            "Windows stores sign-ins differently. Sign in to your apps again on your new computer.",
        )),
    }
}

pub struct SleutelsVerzamelaar {
    pub d: Diensten,
}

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
                let mut uit = vec![];
                for g in GROEPEN {
                    let eigen: Vec<&Item> = items.iter().filter(|i| groep_van(i).id == g.id).collect();
                    if eigen.is_empty() {
                        continue;
                    }
                    let n = eigen.len();
                    uit.push(Onderdeel {
                        id: g.id.into(),
                        soort: if g.hoort_bij.is_some() { Soort::Ontwikkelaar } else { Soort::Sleutels },
                        naam: t(g.naam.0, g.naam.1),
                        uitleg: Some(tekst_aantal(n)),
                        grootte: 0,
                        aantal: Some(n as u64),
                        // Meer dan een handvol wachtwoordvragen is voor de meeste mensen te
                        // veel: dan staat het uit, en zegt de uitleg waarom.
                        standaard_aan: n <= VEEL_VRAGEN,
                        hoort_bij: g.hoort_bij.map(String::from),
                        naar_mac: Dekking::Volledig,
                        naar_windows: dekking_windows(g),
                        icoon: None,
                        vraagt: vec![Toestemming::Sleutelhanger { aantal: n as u32 }],
                        sluit_eerst: vec![],
                        meta: serde_json::json!({ "items": eigen }),
                    });
                }
                Ok(uit)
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
                    match kc.lees_item(i) {
                        Ok(g) => bewaard.push(Bewaard { item: i.clone(), geheim: B64.encode(g) }),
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
            soort: o.soort,
            naam: o.naam.clone(),
            code: code.into(),
            map: onderdeel_map(&o.id),
            hoort_bij: o.hoort_bij.clone(),
            grootte: 0,
            meta: serde_json::json!({ "os": os_str(omg.apparaat.os), "aantal": aantal, "niet_gelezen": mislukt }),
        })
    }
}

pub struct SleutelsHersteller {
    pub d: Diensten,
}

impl SleutelsHersteller {
    /// Mac-items op Windows: alleen Claude Code heeft daar een bestand; de rest een stap.
    fn naar_windows(&self, items: Vec<Bewaard>, u: &mut Uitkomst, h: &mut Herstel) -> Result<(u64, u64)> {
        let (mut gezet, mut stond) = (0, 0);
        let mut stappen: Vec<&'static str> = vec![];
        for b in items {
            let g = groep_van(&b.item);
            if g.id == "sleutels:cli-claude" {
                let pad = onder(&h.thuis, ".claude/.credentials.json");
                if pad.exists() {
                    stond += 1;
                    continue;
                }
                h.schrijf(&pad, &B64.decode(&b.geheim)?)?;
                gezet += 1;
            } else if let Some(o) = g.opnieuw {
                if !stappen.contains(&o) {
                    stappen.push(o);
                }
            }
        }
        for o in stappen {
            u.status = Status::Deels;
            u.handmatig.push(Stap {
                tekst: t(&format!("Log opnieuw in: typ \"{o}\" in de terminal."), &format!("Sign in again: type \"{o}\" in the terminal.")),
                open: None,
                knop: None,
            });
        }
        Ok((gezet, stond))
    }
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
                let uit = h.uitvoerder.clone();
                let kc = Sleutelhanger::new(uit.as_ref(), pad);
                for b in items {
                    let item = herschrijf(&b.item, h);
                    if kc.bestaat_item(&item)? {
                        stond += 1;
                        continue;
                    }
                    let geheim = B64.decode(&b.geheim)?;
                    if kc.schrijf_item(&item, &geheim, &[]).is_err() {
                        u.status = Status::Deels;
                        continue;
                    }
                    let tegen = kc.verwijder_item_opdracht(&item);
                    let r: Vec<&str> = tegen.iter().map(|s| s.as_str()).collect();
                    h.bij_terugdraaien("security", &r);
                    gezet += 1;
                }
            }
            ("sleutels.sleutelhanger", Os::Windows) => {
                let items: Vec<Bewaard> = serde_json::from_slice(&fs::read(map.join("items.json"))?)?;
                let (g, s) = self.naar_windows(items, &mut u, h)?;
                gezet = g;
                stond = s;
                if gezet == 0 && stond == 0 && u.handmatig.is_empty() {
                    u.status = Status::Overgeslagen;
                    u.regels.push(t(
                        "Opgeslagen inloggegevens gaan niet van de Mac naar Windows. Log opnieuw in bij je programma's.",
                        "Saved sign-ins cannot move from the Mac to Windows. Sign in to your apps again.",
                    ));
                    return Ok(u);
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
                    "Opgeslagen inloggegevens gaan niet van Windows naar de Mac. Log opnieuw in bij je programma's.",
                    "Saved sign-ins cannot move from Windows to the Mac. Sign in to your apps again.",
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
