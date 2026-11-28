//! Mac-instellingen lezen en schrijven met `defaults`, altijd via de `Uitvoerder`.
//!
//! Lezen: `defaults [-currentHost] export <domein> -` (hele domein als XML).
//! Schrijven: per sleutel `defaults write <domein> <sleutel> '<xml-fragment>'`, met als
//! tegen-opdracht de vorige waarde (zelfde manier) of `defaults delete` als hij er niet was.

use crate::herstel::Herstel;
use crate::uitvoer::Uitvoerder;
use anyhow::{bail, Result};
use plist_s as plist;
use plist::{Dictionary, Value};

fn basis(host: bool) -> Vec<String> {
    if host {
        vec!["-currentHost".to_string()]
    } else {
        vec![]
    }
}

/// Lees een heel domein. Bestaat het niet, dan een leeg woordenboek.
pub fn lees(u: &dyn Uitvoerder, domein: &str, host: bool) -> Result<Dictionary> {
    let mut a = basis(host);
    a.extend(["export".to_string(), domein.to_string(), "-".to_string()]);
    let args: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    let uit = u.draai("defaults", &args, None)?;
    if !uit.ok() || uit.stdout.is_empty() {
        return Ok(Dictionary::new());
    }
    Ok(parse(&uit.stdout).unwrap_or_default())
}

/// Lees een plist (XML of binair) als woordenboek.
pub fn parse(data: &[u8]) -> Option<Dictionary> {
    let v = Value::from_reader(std::io::Cursor::new(data)).ok()?;
    v.into_dictionary()
}

/// Woordenboek naar XML-bytes.
pub fn naar_xml(d: &Dictionary) -> Result<Vec<u8>> {
    let mut uit = vec![];
    Value::Dictionary(d.clone()).to_writer_xml(&mut uit)?;
    Ok(uit)
}

/// Eén waarde als XML-fragment zonder kop en zonder `<plist>`, zoals `defaults write` het slikt.
pub fn fragment(v: &Value) -> Result<String> {
    let mut uit = vec![];
    v.to_writer_xml(&mut uit)?;
    let s = String::from_utf8(uit)?;
    let Some(start) = s.find("<plist") else { bail!("onverwachte plist-uitvoer") };
    let na_kop = &s[start..];
    let Some(open_einde) = na_kop.find('>') else { bail!("onverwachte plist-uitvoer") };
    let binnen = &na_kop[open_einde + 1..];
    let Some(eind) = binnen.rfind("</plist>") else { bail!("onverwachte plist-uitvoer") };
    Ok(binnen[..eind].trim().to_string())
}

/// Wat er met een sleutel moet gebeuren: een nieuwe waarde, of weghalen.
pub type Wijziging = Vec<(String, Option<Value>)>;

/// Schrijf sleutels naar een domein. Geeft het aantal gelukte wijzigingen en de
/// sleutels die niet lukten. Elke gelukte wijziging krijgt een tegen-opdracht.
pub fn schrijf(h: &mut Herstel, domein: &str, host: bool, wijziging: &Wijziging) -> Result<(usize, Vec<String>)> {
    let oud = lees(h.uitvoerder.as_ref(), domein, host)?;
    let mut gelukt = 0;
    let mut mis = vec![];
    for (sleutel, nieuw) in wijziging {
        let vorige = oud.get(sleutel);
        if vorige == nieuw.as_ref() {
            continue; // staat al goed
        }
        let mut a = basis(host);
        match nieuw {
            Some(v) => {
                a.extend(["write".to_string(), domein.to_string(), sleutel.clone(), fragment(v)?]);
            }
            None => {
                if vorige.is_none() {
                    continue;
                }
                a.extend(["delete".to_string(), domein.to_string(), sleutel.clone()]);
            }
        }
        let args: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
        let r = h.uitvoerder.draai("defaults", &args, None);
        match r {
            Ok(u) if u.ok() => {
                gelukt += 1;
                let mut t = basis(host);
                match vorige {
                    Some(v) => t.extend(["write".to_string(), domein.to_string(), sleutel.clone(), fragment(v)?]),
                    None => t.extend(["delete".to_string(), domein.to_string(), sleutel.clone()]),
                }
                let targs: Vec<&str> = t.iter().map(|s| s.as_str()).collect();
                h.bij_terugdraaien("defaults", &targs);
            }
            _ => mis.push(sleutel.clone()),
        }
    }
    Ok((gelukt, mis))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragment_zonder_kop() {
        let mut d = Dictionary::new();
        d.insert("a".into(), Value::Integer(3.into()));
        let f = fragment(&Value::Dictionary(d)).unwrap();
        assert!(f.starts_with("<dict>"), "{f}");
        assert!(f.ends_with("</dict>"), "{f}");
        assert_eq!(fragment(&Value::Boolean(true)).unwrap(), "<true/>");
        assert_eq!(fragment(&Value::String("a & b".into())).unwrap(), "<string>a &amp; b</string>");
    }
}
