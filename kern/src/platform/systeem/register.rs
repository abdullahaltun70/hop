//! Windows-register (alleen HKCU) lezen en schrijven, altijd via de `Uitvoerder`.
//!
//! Lezen: één PowerShell-aanroep voor een lijst sleutels, uitvoer als JSON in UTF-8
//! (dus ook "€" en accenten komen goed mee). Schrijven: `reg add ... /f` per waarde, met
//! als tegen-opdracht de vorige waarde of `reg delete ... /v <naam> /f`.

use super::gemeen::{powershell, ps_tekst};
use crate::herstel::Herstel;
use crate::uitvoer::Uitvoerder;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Eén registerwaarde. `t` is de soort zoals .NET hem noemt (DWord, QWord, String,
/// ExpandString, Binary, MultiString); `v` is de waarde als tekst (getallen decimaal
/// zonder teken, binair als hex, meerdere teksten gescheiden door een nul-teken).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waarde {
    pub n: String,
    pub t: String,
    pub v: String,
}

impl Waarde {
    pub fn dword(n: &str, v: u32) -> Waarde {
        Waarde { n: n.into(), t: "DWord".into(), v: v.to_string() }
    }
    pub fn tekst(n: &str, v: &str) -> Waarde {
        Waarde { n: n.into(), t: "String".into(), v: v.into() }
    }
    pub fn als_getal(&self) -> Option<u64> {
        self.v.trim().parse().ok()
    }
}

pub type Sleutels = BTreeMap<String, Vec<Waarde>>;

/// Het PowerShell-script dat sleutels uitleest.
pub fn leesscript(sleutels: &[&str]) -> String {
    let lijst: Vec<String> = sleutels.iter().map(|s| ps_tekst(s)).collect();
    format!(
        r#"$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
$uit=[ordered]@{{}}
foreach($s in @({lijst})){{
  $l=@()
  $k=Get-Item -LiteralPath ('Registry::'+($s -replace '^HKCU\\','HKEY_CURRENT_USER\'))
  if($k){{
    foreach($n in $k.GetValueNames()){{
      if($n -eq ''){{continue}}
      $t=$k.GetValueKind($n).ToString()
      $v=$k.GetValue($n,$null,'DoNotExpandEnvironmentNames')
      if($t -eq 'Binary'){{$v=(@($v)|ForEach-Object{{$_.ToString('x2')}}) -join ''}}
      elseif($t -eq 'MultiString'){{$v=@($v) -join [char]0}}
      elseif($t -eq 'DWord'){{$v=[BitConverter]::ToUInt32([BitConverter]::GetBytes([int32]$v),0).ToString()}}
      elseif($t -eq 'QWord'){{$v=[BitConverter]::ToUInt64([BitConverter]::GetBytes([int64]$v),0).ToString()}}
      else{{$v=[string]$v}}
      $l+=,([ordered]@{{n=$n;t=$t;v=$v}})
    }}
  }}
  $uit[$s]=$l
}}
ConvertTo-Json -InputObject $uit -Depth 5 -Compress"#,
        lijst = lijst.join(",")
    )
}

/// Lees sleutels (zoals "HKCU\Control Panel\Desktop"). Ontbrekende sleutels geven een lege lijst.
pub fn lees(u: &dyn Uitvoerder, sleutels: &[&str]) -> Result<Sleutels> {
    if sleutels.is_empty() {
        return Ok(Sleutels::new());
    }
    let opdracht = powershell(&leesscript(sleutels));
    let args: Vec<&str> = opdracht[1..].iter().map(|s| s.as_str()).collect();
    let uit = u.draai(&opdracht[0], &args, None)?;
    Ok(parse(&uit.tekst()))
}

/// Lees de JSON van het leesscript. PowerShell maakt van een lijst met één element soms
/// een los object; dat vangen we op.
pub fn parse(json: &str) -> Sleutels {
    let mut uit = Sleutels::new();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json.trim_start_matches('\u{feff}').trim()) else { return uit };
    let Some(obj) = v.as_object() else { return uit };
    for (sleutel, lijst) in obj {
        let items: Vec<serde_json::Value> = match lijst {
            serde_json::Value::Array(a) => a.clone(),
            serde_json::Value::Object(_) => vec![lijst.clone()],
            _ => vec![],
        };
        let waarden = items.into_iter().filter_map(|i| serde_json::from_value::<Waarde>(i).ok()).collect();
        uit.insert(sleutel.clone(), waarden);
    }
    uit
}

fn reg_soort(t: &str) -> &'static str {
    match t {
        "DWord" => "REG_DWORD",
        "QWord" => "REG_QWORD",
        "ExpandString" => "REG_EXPAND_SZ",
        "Binary" => "REG_BINARY",
        "MultiString" => "REG_MULTI_SZ",
        _ => "REG_SZ",
    }
}

/// Argumenten voor `reg add` die deze waarde zetten.
pub fn add_args(sleutel: &str, w: &Waarde) -> Vec<String> {
    let data = if w.t == "MultiString" { w.v.replace('\0', "\\0") } else { w.v.clone() };
    vec![
        "add".into(),
        sleutel.into(),
        "/v".into(),
        w.n.clone(),
        "/t".into(),
        reg_soort(&w.t).into(),
        "/d".into(),
        data,
        "/f".into(),
    ]
}

/// Schrijf waarden onder één sleutel. Geeft (gelukt, namen die niet lukten).
/// `weg` zijn namen die weg moeten (bestaan ze, dan worden ze verwijderd).
pub fn schrijf(h: &mut Herstel, sleutel: &str, waarden: &[Waarde], weg: &[&str]) -> Result<(usize, Vec<String>)> {
    let oud = lees(h.uitvoerder.as_ref(), &[sleutel])?.remove(sleutel).unwrap_or_default();
    let vorige = |n: &str| oud.iter().find(|w| w.n.eq_ignore_ascii_case(n)).cloned();
    let mut gelukt = 0;
    let mut mis = vec![];
    for w in waarden {
        let v = vorige(&w.n);
        if v.as_ref() == Some(w) {
            continue;
        }
        let args = add_args(sleutel, w);
        let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        match h.uitvoerder.draai("reg", &a, None) {
            Ok(u) if u.ok() => {
                gelukt += 1;
                tegen(h, sleutel, &w.n, v.as_ref());
            }
            _ => mis.push(w.n.clone()),
        }
    }
    for n in weg {
        let Some(v) = vorige(n) else { continue };
        let a = ["delete", sleutel, "/v", n, "/f"];
        match h.uitvoerder.draai("reg", &a, None) {
            Ok(u) if u.ok() => {
                gelukt += 1;
                tegen(h, sleutel, n, Some(&v));
            }
            _ => mis.push(n.to_string()),
        }
    }
    Ok((gelukt, mis))
}

fn tegen(h: &mut Herstel, sleutel: &str, naam: &str, vorige: Option<&Waarde>) {
    match vorige {
        Some(v) => {
            let args = add_args(sleutel, v);
            let a: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
            h.bij_terugdraaien("reg", &a);
        }
        None => h.bij_terugdraaien("reg", &["delete", sleutel, "/v", naam, "/f"]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_lezen() {
        let j = r#"{"HKCU\\A":[{"n":"X","t":"DWord","v":"1"}],"HKCU\\B":{"n":"Y","t":"String","v":"€"},"HKCU\\C":[]}"#;
        let s = parse(j);
        assert_eq!(s["HKCU\\A"][0], Waarde::dword("X", 1));
        assert_eq!(s["HKCU\\B"][0].v, "€");
        assert!(s["HKCU\\C"].is_empty());
    }

    #[test]
    fn reg_add() {
        let w = Waarde { n: "L".into(), t: "MultiString".into(), v: "a\0b".into() };
        assert_eq!(add_args("HKCU\\K", &w).join(" "), "add HKCU\\K /v L /t REG_MULTI_SZ /d a\\0b /f");
    }
}
