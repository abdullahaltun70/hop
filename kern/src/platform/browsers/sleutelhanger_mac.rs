//! Mac-sleutelhanger via `/usr/bin/security`, altijd via de `Uitvoerder`.
//!
//! - Lijst zonder geheimen: `security dump-keychain <kc>` (zonder -d) vraagt niets.
//! - Bestaat een item: `find-generic-password` zonder -w/-g vraagt niets.
//! - Lezen: `find-generic-password -g`; de Mac vraagt dan per item om het wachtwoord
//!   (behalve als het item `security` zelf vertrouwt). Binaire waarden komen als hex.
//! - Schrijven: via `security -i` met de opdracht op stdin en het geheim als hex
//!   (`-X`), zodat het nooit in de opdrachtregel (ps) staat. `-T <app>` geeft die
//!   app toegang zonder vraag (gemeten: de toegangslijst krijgt dan de
//!   codehandtekening van de app, met team-id).

use crate::uitvoer::Uitvoerder;
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};

/// Eén item uit de lijst (zonder geheim): een algemeen wachtwoord ("genp") of
/// een internetwachtwoord ("inet", bijvoorbeeld van git of Docker).
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct Item {
    /// "genp" of "inet".
    #[serde(default = "genp")]
    pub klasse: String,
    /// Dienst (svce), alleen bij genp.
    #[serde(default)]
    pub dienst: String,
    pub account: String,
    pub label: Option<String>,
    /// Alleen bij inet: server, protocol (vier tekens, "htps"), poort, pad, domein.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poort: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pad: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domein: Option<String>,
    /// Soort zoals de Mac hem noemt (desc), bijvoorbeeld "Web form password".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soort: Option<String>,
}

fn genp() -> String {
    "genp".into()
}

impl Item {
    pub fn is_inet(&self) -> bool {
        self.klasse == "inet"
    }
}

/// Toegang tot één sleutelhanger.
pub struct Sleutelhanger<'a> {
    pub uit: &'a dyn Uitvoerder,
    /// None: de standaardsleutelhanger van de gebruiker.
    pub pad: Option<PathBuf>,
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn van_hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// Zet een waarde tussen aanhalingstekens voor `security -i`.
fn citeer(s: &str) -> Result<String> {
    if s.contains('"') || s.contains('\n') || s.contains('\\') {
        bail!("naam met een teken dat security -i niet aankan");
    }
    Ok(format!("\"{s}\""))
}

/// Haal de waarde uit een regel als `"svce"<blob>="Chrome Safe Storage"` of
/// `0x00000007 <blob>=0x4142  "AB"`.
fn attribuut_waarde(regel: &str) -> Option<String> {
    let (_, rest) = regel.split_once("=")?;
    let rest = rest.trim();
    if rest == "<NULL>" {
        return None;
    }
    if let Some(h) = rest.strip_prefix("0x") {
        let hexdeel = h.split_whitespace().next()?;
        let bytes = van_hex(hexdeel)?;
        let bytes: Vec<u8> = bytes.into_iter().take_while(|b| *b != 0).collect();
        return Some(String::from_utf8_lossy(&bytes).into_owned());
    }
    let s = rest.strip_prefix('"')?.strip_suffix('"')?;
    Some(s.to_string())
}

fn uint_waarde(regel: &str) -> Option<u32> {
    let (_, rest) = regel.split_once('=')?;
    let h = rest.trim().strip_prefix("0x")?;
    u32::from_str_radix(h.split_whitespace().next()?, 16).ok()
}

/// Leest de uitvoer van `security dump-keychain` (zonder -d): algemene en
/// internetwachtwoorden. Sleutels en certificaten slaan we over.
pub fn lees_lijst(tekst: &str) -> Vec<Item> {
    let mut uit = vec![];
    let mut huidig: Option<Item> = None;
    let sluit = |h: &mut Option<Item>, uit: &mut Vec<Item>| {
        if let Some(i) = h.take() {
            let geldig = match i.klasse.as_str() {
                "genp" => !i.dienst.is_empty(),
                "inet" => i.server.is_some(),
                _ => false,
            };
            if geldig {
                uit.push(i);
            }
        }
    };
    for regel in tekst.lines() {
        let r = regel.trim();
        if r.starts_with("keychain:") {
            sluit(&mut huidig, &mut uit);
            huidig = Some(Item::default());
        } else if let Some(k) = r.strip_prefix("class:") {
            if let Some(h) = huidig.as_mut() {
                h.klasse = k.trim().trim_matches('"').to_string();
            }
        } else if let Some(h) = huidig.as_mut() {
            let sleutel = r.split('<').next().unwrap_or_default().trim();
            match sleutel {
                "\"svce\"" => h.dienst = attribuut_waarde(r).unwrap_or_default(),
                "\"acct\"" => h.account = attribuut_waarde(r).unwrap_or_default(),
                "0x00000007" => h.label = attribuut_waarde(r),
                "\"srvr\"" => h.server = attribuut_waarde(r),
                "\"ptcl\"" => h.protocol = attribuut_waarde(r).filter(|p| p.len() == 4),
                "\"port\"" => h.poort = uint_waarde(r).filter(|p| *p != 0),
                "\"path\"" => h.pad = attribuut_waarde(r),
                "\"sdmn\"" => h.domein = attribuut_waarde(r),
                "\"desc\"" => h.soort = attribuut_waarde(r),
                _ => {}
            }
        }
    }
    sluit(&mut huidig, &mut uit);
    uit
}

/// Haal het wachtwoord uit de uitvoer van `find-generic-password -g` (stderr).
pub fn lees_wachtwoord_regel(tekst: &str) -> Option<Vec<u8>> {
    for regel in tekst.lines() {
        let Some(rest) = regel.strip_prefix("password: ") else { continue };
        let rest = rest.trim_end();
        if let Some(h) = rest.strip_prefix("0x") {
            return van_hex(h.split_whitespace().next()?);
        }
        if let Some(s) = rest.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            return Some(s.as_bytes().to_vec());
        }
        if rest.is_empty() {
            return Some(vec![]);
        }
    }
    None
}

impl<'a> Sleutelhanger<'a> {
    pub fn new(uit: &'a dyn Uitvoerder, pad: Option<PathBuf>) -> Sleutelhanger<'a> {
        Sleutelhanger { uit, pad }
    }

    fn met_pad<'b>(&'b self, mut args: Vec<&'b str>) -> Vec<&'b str> {
        if let Some(p) = &self.pad {
            args.push(p.to_str().unwrap_or_default());
        }
        args
    }

    /// Alle generieke items, zonder geheimen. Vraagt niets.
    pub fn lijst(&self) -> Result<Vec<Item>> {
        let r = self.uit.draai("security", &self.met_pad(vec!["dump-keychain"]), None)?;
        if !r.ok() {
            bail!("sleutelhanger niet te lezen: {}", r.fout().trim());
        }
        Ok(lees_lijst(&r.tekst()))
    }

    /// Bestaat dit item? Vraagt niets.
    pub fn bestaat(&self, dienst: &str, account: Option<&str>) -> Result<bool> {
        let mut a = vec!["find-generic-password", "-s", dienst];
        if let Some(acc) = account {
            a.push("-a");
            a.push(acc);
        }
        let r = self.uit.draai("security", &self.met_pad(a), None)?;
        Ok(r.ok())
    }

    /// Lees het geheim. De Mac kan hier om het wachtwoord vragen.
    pub fn lees(&self, dienst: &str, account: Option<&str>) -> Result<Vec<u8>> {
        let mut a = vec!["find-generic-password", "-s", dienst];
        if let Some(acc) = account {
            a.push("-a");
            a.push(acc);
        }
        a.push("-g");
        let r = self.uit.draai("security", &self.met_pad(a), None)?;
        if !r.ok() {
            bail!("sleutel \"{dienst}\" niet gelezen (geweigerd of niet gevonden)");
        }
        // -g schrijft het wachtwoord naar stderr; in tests staat het soms in stdout.
        lees_wachtwoord_regel(&r.fout())
            .or_else(|| lees_wachtwoord_regel(&r.tekst()))
            .ok_or_else(|| anyhow!("geen wachtwoord in het antwoord van security"))
    }

    /// Schrijf een nieuw item. `apps`: programma's die er zonder vraag bij mogen.
    pub fn schrijf(&self, dienst: &str, account: &str, label: Option<&str>, geheim: &[u8], apps: &[&Path]) -> Result<()> {
        let mut regel = format!("add-generic-password -a {} -s {}", citeer(account)?, citeer(dienst)?);
        if let Some(l) = label {
            regel.push_str(&format!(" -l {}", citeer(l)?));
        }
        regel.push_str(&format!(" -X {}", hex(geheim)));
        for app in apps {
            regel.push_str(&format!(" -T {}", citeer(&app.to_string_lossy())?));
        }
        if let Some(p) = &self.pad {
            regel.push_str(&format!(" {}", citeer(&p.to_string_lossy())?));
        }
        regel.push('\n');
        let r = self.uit.draai("security", &["-i"], Some(regel.as_bytes()))?;
        if !r.ok() || r.fout().contains("rror") {
            bail!("sleutel \"{dienst}\" niet opgeslagen: {}", r.fout().trim());
        }
        Ok(())
    }

    fn item_args<'b>(i: &'b Item, a: &mut Vec<&'b str>) {
        if i.is_inet() {
            if let Some(s) = &i.server {
                a.extend(["-s", s.as_str()]);
            }
            if !i.account.is_empty() {
                a.extend(["-a", i.account.as_str()]);
            }
            if let Some(p) = &i.protocol {
                a.extend(["-r", p.as_str()]);
            }
        } else {
            a.extend(["-s", i.dienst.as_str(), "-a", i.account.as_str()]);
        }
    }

    fn soort_opdracht(i: &Item, wat: &'static str) -> &'static str {
        match (i.is_inet(), wat) {
            (true, "find") => "find-internet-password",
            (true, _) => "delete-internet-password",
            (false, "find") => "find-generic-password",
            (false, _) => "delete-generic-password",
        }
    }

    /// Bestaat dit item (algemeen of internet)? Vraagt niets.
    pub fn bestaat_item(&self, i: &Item) -> Result<bool> {
        let mut a = vec![Self::soort_opdracht(i, "find")];
        Self::item_args(i, &mut a);
        Ok(self.uit.draai("security", &self.met_pad(a), None)?.ok())
    }

    /// Lees het geheim van een item. De Mac kan om het wachtwoord vragen.
    pub fn lees_item(&self, i: &Item) -> Result<Vec<u8>> {
        let mut a = vec![Self::soort_opdracht(i, "find")];
        Self::item_args(i, &mut a);
        a.push("-g");
        let r = self.uit.draai("security", &self.met_pad(a), None)?;
        if !r.ok() {
            bail!("item niet gelezen (geweigerd of niet gevonden)");
        }
        lees_wachtwoord_regel(&r.fout())
            .or_else(|| lees_wachtwoord_regel(&r.tekst()))
            .ok_or_else(|| anyhow!("geen wachtwoord in het antwoord van security"))
    }

    /// Schrijf een item (algemeen of internet), via stdin met het geheim als hex.
    pub fn schrijf_item(&self, i: &Item, geheim: &[u8], apps: &[&Path]) -> Result<()> {
        if !i.is_inet() {
            return self.schrijf(&i.dienst, &i.account, i.label.as_deref(), geheim, apps);
        }
        let server = i.server.as_deref().ok_or_else(|| anyhow!("internetwachtwoord zonder server"))?;
        let mut regel = format!("add-internet-password -a {} -s {}", citeer(&i.account)?, citeer(server)?);
        if let Some(p) = &i.protocol {
            regel.push_str(&format!(" -r {}", citeer(p)?));
        }
        if let Some(p) = i.poort {
            regel.push_str(&format!(" -P {p}"));
        }
        if let Some(p) = &i.pad {
            regel.push_str(&format!(" -p {}", citeer(p)?));
        }
        if let Some(d) = &i.domein {
            regel.push_str(&format!(" -d {}", citeer(d)?));
        }
        if let Some(l) = &i.label {
            regel.push_str(&format!(" -l {}", citeer(l)?));
        }
        if let Some(d) = &i.soort {
            regel.push_str(&format!(" -D {}", citeer(d)?));
        }
        regel.push_str(&format!(" -X {}", hex(geheim)));
        for app in apps {
            regel.push_str(&format!(" -T {}", citeer(&app.to_string_lossy())?));
        }
        if let Some(p) = &self.pad {
            regel.push_str(&format!(" {}", citeer(&p.to_string_lossy())?));
        }
        regel.push('\n');
        let r = self.uit.draai("security", &["-i"], Some(regel.as_bytes()))?;
        if !r.ok() || r.fout().contains("rror") {
            bail!("internetwachtwoord niet opgeslagen: {}", r.fout().trim());
        }
        Ok(())
    }

    /// De tegen-opdracht van `schrijf_item`.
    pub fn verwijder_item_opdracht(&self, i: &Item) -> Vec<String> {
        let mut a = vec![Self::soort_opdracht(i, "delete")];
        Self::item_args(i, &mut a);
        let mut v: Vec<String> = a.into_iter().map(String::from).collect();
        if let Some(p) = &self.pad {
            v.push(p.to_string_lossy().into_owned());
        }
        v
    }

    /// De tegen-opdracht van `schrijf`, voor `Herstel::bij_terugdraaien`.
    pub fn verwijder_opdracht(&self, dienst: &str, account: &str) -> Vec<String> {
        let mut v = vec!["delete-generic-password".to_string(), "-s".into(), dienst.into(), "-a".into(), account.into()];
        if let Some(p) = &self.pad {
            v.push(p.to_string_lossy().into_owned());
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lijst_lezen() {
        let t = r#"keychain: "/x/login.keychain-db"
version: 256
class: "genp"
attributes:
    0x00000007 <blob>="Chrome Safe Storage"
    "acct"<blob>="Chrome"
    "svce"<blob>="Chrome Safe Storage"
keychain: "/x/login.keychain-db"
version: 256
class: "inet"
attributes:
    "acct"<blob>="iemand"
    "port"<uint32>=0x000001BB
    "ptcl"<uint32>="htps"
    "srvr"<blob>="voorbeeld.nl"
keychain: "/x/login.keychain-db"
version: 256
class: "genp"
attributes:
    0x00000007 <blob>=<NULL>
    "acct"<blob>=0x782079  "x y"
    "svce"<blob>="gh:github.com"
"#;
        let l = lees_lijst(t);
        assert_eq!(l.len(), 3);
        assert_eq!(l[0], Item { klasse: "genp".into(), dienst: "Chrome Safe Storage".into(), account: "Chrome".into(), label: Some("Chrome Safe Storage".into()), ..Item::default() });
        assert_eq!((l[1].klasse.as_str(), l[1].server.as_deref(), l[1].protocol.as_deref(), l[1].poort), ("inet", Some("voorbeeld.nl"), Some("htps"), Some(443)));
        assert_eq!(l[2].account, "x y");
        assert_eq!(l[2].dienst, "gh:github.com");
    }

    #[test]
    fn wachtwoord_lezen() {
        assert_eq!(lees_wachtwoord_regel("keychain: x\npassword: \"abc def\"\n"), Some(b"abc def".to_vec()));
        assert_eq!(lees_wachtwoord_regel("password: 0x00FF0A41  \"\\000\\377\\012A\"\n"), Some(vec![0, 255, 10, 65]));
        assert_eq!(lees_wachtwoord_regel("niets"), None);
    }
}
