//! Eindproef van een hele verhuizing op een verse machine (GitHub-runner), met de echte
//! verzamelaars, herstellers, routes en het echte doel. Alleen nepgegevens van de
//! voorbereiding (`kern/tests/e_e2e/e2e.py`). Zie `.github/workflows/e2e.yml`.
//!
//! - `e2e oud <uitmap>`: scan, kies (zie `kies`), verstuur via internet (code in
//!   `<uitmap>/code.txt`) en via een bestand (`<uitmap>/bundel.hop`, wachtwoord uit
//!   `E2E_WACHTWOORD`). Schrijft `keuze.json` en `opdrachten.json`.
//! - `e2e nieuw internet <codebestand> <uitmap>` of `e2e nieuw bestand <pad.hop> <uitmap>`:
//!   ontvang, `ontvangst`, `neerzetten` met alle herstellers en het echte doel. Schrijft
//!   `sessie.txt`, `ontvangst.json`, `verslag.json` en `opdrachten.json`.
//! - `e2e terug <uitmap>`: `terugdraaien` van de sessie uit `<uitmap>/sessie.txt`,
//!   schrijft `terug.json`.
//!
//! Elke externe opdracht loopt via `Begrensd`: zoals `Echt`, maar met een tijdgrens
//! (`E2E_GRENS` seconden, standaard 300) en een logregel, zodat een systeemvraag die
//! op een runner niemand beantwoordt de proef niet laat hangen maar zichtbaar wordt.
//! Alleen publieke functies van `werk`.

use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};
use verhuis_kern::crypto::InternetCode;
use verhuis_kern::model::{Onderdeel, Status, Toestemming};
use verhuis_kern::platform;
use verhuis_kern::route::internet::Relay;
use verhuis_kern::uitvoer::{Uitvoer, Uitvoerder};
use verhuis_kern::werk::{self, Doel, Klus};

// ── Opdrachten met een tijdgrens ──

#[derive(Serialize, Clone)]
struct Opdracht {
    regel: String,
    code: i32,
    seconden: f64,
    tijdgrens: bool,
}

struct Begrensd {
    grens: Duration,
    log: Mutex<Vec<Opdracht>>,
    begin: Instant,
}

impl Begrensd {
    fn new() -> Arc<Begrensd> {
        let s = std::env::var("E2E_GRENS").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
        Arc::new(Begrensd { grens: Duration::from_secs(s), log: Mutex::new(vec![]), begin: Instant::now() })
    }
    fn bewaar(&self, pad: &Path) {
        let l = self.log.lock().unwrap().clone();
        let _ = std::fs::write(pad, serde_json::to_vec_pretty(&l).unwrap_or_default());
    }
}

/// Opdrachtregel voor het logboek: lange argumenten ingekort, wat na `-w` komt verborgen.
fn kort(prog: &str, args: &[&str]) -> String {
    let mut uit = vec![prog.to_string()];
    let mut verberg = false;
    for a in args {
        if verberg {
            uit.push("***".into());
            verberg = false;
            continue;
        }
        verberg = *a == "-w";
        let a: String = a.chars().take(100).collect();
        uit.push(if a.contains(' ') { format!("'{a}'") } else { a });
    }
    let r = uit.join(" ");
    if r.chars().count() > 400 {
        r.chars().take(400).collect::<String>() + "..."
    } else {
        r
    }
}

fn lees_op_achtergrond<R: Read + Send + 'static>(r: Option<R>) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut b = vec![];
        if let Some(mut r) = r {
            let _ = r.read_to_end(&mut b);
        }
        let _ = tx.send(b);
    });
    rx
}

impl Uitvoerder for Begrensd {
    fn draai(&self, prog: &str, args: &[&str], invoer: Option<&[u8]>) -> Result<Uitvoer> {
        let begin = Instant::now();
        let mut cmd = Command::new(prog);
        cmd.args(args)
            .stdin(if invoer.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let regel = kort(prog, args);
        let mut kind = match cmd.spawn() {
            Ok(k) => k,
            Err(e) => {
                eprintln!("[opdracht] start mislukt: {regel}: {e}");
                return Err(e).with_context(|| format!("{prog} starten"));
            }
        };
        if let (Some(data), Some(mut stdin)) = (invoer, kind.stdin.take()) {
            let data = data.to_vec();
            std::thread::spawn(move || {
                let _ = stdin.write_all(&data);
            });
        }
        let uit = lees_op_achtergrond(kind.stdout.take());
        let fout = lees_op_achtergrond(kind.stderr.take());
        let mut tijdgrens = false;
        let code = loop {
            if let Some(st) = kind.try_wait()? {
                break st.code().unwrap_or(-1);
            }
            if begin.elapsed() > self.grens {
                let _ = kind.kill();
                let _ = kind.wait();
                tijdgrens = true;
                break -1;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let stdout = uit.recv_timeout(Duration::from_secs(5)).unwrap_or_default();
        let mut stderr = fout.recv_timeout(Duration::from_secs(5)).unwrap_or_default();
        if tijdgrens {
            stderr.extend_from_slice(b"\n[e2e] tijdgrens bereikt, gestopt");
        }
        let sec = begin.elapsed().as_secs_f64();
        let t = self.begin.elapsed().as_secs();
        if tijdgrens {
            eprintln!("[opdracht +{t}s] TIJDGRENS na {sec:.0}s: {regel}");
        } else {
            eprintln!("[opdracht +{t}s] {sec:.1}s code {code}: {regel}");
        }
        self.log.lock().unwrap().push(Opdracht { regel, code, seconden: sec, tijdgrens });
        Ok(Uitvoer { code, stdout, stderr })
    }
}

// ── Keuze ──

fn lijst(naam: &str) -> Vec<String> {
    std::env::var(naam)
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Past `id` op een regel uit de lijst? Een regel die eindigt op `:` of `*` is een voorvoegsel.
fn past(id: &str, regels: &[String]) -> bool {
    let id = id.to_lowercase();
    regels.iter().any(|r| match r.strip_suffix('*') {
        Some(v) => id.starts_with(v),
        None if r.ends_with(':') => id.starts_with(r.as_str()),
        None => id == *r,
    })
}

#[derive(Serialize)]
struct Keuze {
    id: String,
    naam: String,
    soort: String,
    grootte: u64,
    vraagt: Vec<Toestemming>,
    hoort_bij: Option<String>,
    gekozen: bool,
    reden: String,
}

/// Alles wat standaard aan staat, behalve:
/// - systeemvragen die op een runner niemand beantwoordt (Beheerder, Volledige schijftoegang,
///   Sleutelhanger; `E2E_TOESTAAN` noemt onderdelen waarvan de voorbereiding de sleutel zonder vraag leesbaar maakte);
/// - programma's buiten `E2E_APPS`, en app-gegevens van programma's buiten die lijst;
/// - persoonlijke mappen buiten `E2E_BESTANDEN` (de runner heeft zijn werkmappen in de thuismap);
/// - wat `E2E_OVERSLAAN` noemt, en wat groter is dan `E2E_MAX_MB` (standaard 300).
fn kies(onderdelen: &[Onderdeel]) -> Vec<Keuze> {
    let apps = lijst("E2E_APPS");
    let bestanden = lijst("E2E_BESTANDEN");
    let overslaan = lijst("E2E_OVERSLAAN");
    let toestaan = lijst("E2E_TOESTAAN");
    let max: u64 = std::env::var("E2E_MAX_MB").ok().and_then(|s| s.parse().ok()).unwrap_or(300) * 1_000_000;
    let gekozen_app = |id: &str| id.starts_with("app:") && past(id, &apps);
    onderdelen
        .iter()
        .map(|o| {
            let reden = if !o.standaard_aan {
                Some("staat standaard uit".to_string())
            } else if past(&o.id, &overslaan) {
                Some("buiten de proef (E2E_OVERSLAAN)".into())
            } else if o.id.starts_with("app:") && !gekozen_app(&o.id) {
                Some("programma buiten E2E_APPS".into())
            } else if o.id.starts_with("appdata:") && o.hoort_bij.as_deref().is_some_and(|h| h.starts_with("app:") && !gekozen_app(h)) {
                Some("hoort bij een programma buiten de proef".into())
            } else if o.id.starts_with("bestanden:") && !past(&o.id, &bestanden) {
                Some("map buiten E2E_BESTANDEN".into())
            } else if o.vraagt.iter().any(|v| matches!(v, Toestemming::Beheerder | Toestemming::VolledigeSchijftoegang)) {
                Some(format!("vraagt {:?}, op een runner beantwoordt niemand dat", o.vraagt))
            } else if o.vraagt.iter().any(|v| matches!(v, Toestemming::Sleutelhanger { .. })) && !past(&o.id, &toestaan) {
                Some("vraagt de sleutelhanger, op een runner beantwoordt niemand dat".into())
            } else if o.grootte > max {
                Some(format!("groter dan E2E_MAX_MB ({} MB)", o.grootte / 1_000_000))
            } else {
                None
            };
            Keuze {
                id: o.id.clone(),
                naam: o.naam.nl.clone(),
                soort: format!("{:?}", o.soort),
                grootte: o.grootte,
                vraagt: o.vraagt.clone(),
                hoort_bij: o.hoort_bij.clone(),
                gekozen: reden.is_none(),
                reden: reden.unwrap_or_default(),
            }
        })
        .collect()
}

// ── Seintjes ──

fn klus() -> Klus {
    let begin = Instant::now();
    let laatst: Arc<Mutex<(String, Option<String>)>> = Arc::new(Mutex::new((String::new(), None)));
    Klus::new(Arc::new(move |v| {
        let mut l = laatst.lock().unwrap();
        if l.0 != v.fase || l.1 != v.onderdeel {
            let tekst = v.tekst.as_ref().map(|t| t.nl.clone()).unwrap_or_default();
            eprintln!("[voortgang +{}s] {} {} {}/{} {}", begin.elapsed().as_secs(), v.fase, v.onderdeel.clone().unwrap_or_default(), v.gedaan, v.totaal, tekst);
            *l = (v.fase.clone(), v.onderdeel.clone());
        }
    }))
}

fn schrijf_json<T: Serialize>(pad: &Path, w: &T) -> Result<()> {
    std::fs::write(pad, serde_json::to_vec_pretty(w)?).with_context(|| format!("{} schrijven", pad.display()))
}

fn wachtwoord() -> String {
    std::env::var("E2E_WACHTWOORD").unwrap_or_else(|_| "proef-wachtwoord-e2e".into())
}

// ── Standen ──

fn oud(uit: &Path) -> Result<()> {
    std::fs::create_dir_all(uit)?;
    let begrensd = Begrensd::new();
    let apparaat = werk::apparaat(begrensd.as_ref());
    eprintln!("bron: {:?} {} {} {}", apparaat.os, apparaat.os_versie, apparaat.arch, apparaat.thuis.display());
    let mut omg = werk::omgeving(&apparaat);
    omg.uitvoerder = begrensd.clone();
    let verzamelaars = platform::verzamelaars();
    let k = klus();
    let t = Instant::now();
    let scan = werk::scan(&verzamelaars, &omg, &k);
    eprintln!("scan: {} onderdelen in {:.1}s", scan.onderdelen.len(), t.elapsed().as_secs_f64());
    for (n, r) in &scan.mislukt {
        eprintln!("SCAN MISLUKT {n}: {}", r.nl);
    }
    let keuze = kies(&scan.onderdelen);
    for c in &keuze {
        eprintln!(
            "{} {:<44} {:>9} KB  {}",
            if c.gekozen { "[x]" } else { "[ ]" },
            c.id,
            c.grootte / 1000,
            if c.gekozen { String::new() } else { c.reden.clone() }
        );
    }
    schrijf_json(&uit.join("keuze.json"), &keuze)?;
    schrijf_json(&uit.join("scan-mislukt.json"), &scan.mislukt)?;
    let ids: Vec<String> = keuze.iter().filter(|c| c.gekozen).map(|c| c.id.clone()).collect();
    eprintln!("gekozen: {} onderdelen, ongeveer {} MB", ids.len(), scan.grootte(&ids) / 1_000_000);
    let sluit = scan.sluit_eerst(&ids);
    let open = werk::draaiende_apps(&sluit, begrensd.as_ref());
    if !open.is_empty() {
        eprintln!("nog open, sluiten: {open:?}");
        werk::sluit_apps(&open, begrensd.as_ref(), Duration::from_secs(20));
    }

    let t = Instant::now();
    let pad = uit.join("bundel.hop");
    let r_bestand = werk::verstuur_bestand(&pad, &wachtwoord(), &scan, &ids, &verzamelaars, &omg, &k);
    match &r_bestand {
        Ok(()) => eprintln!("bestand klaar in {:.1}s: {} MB", t.elapsed().as_secs_f64(), std::fs::metadata(&pad).map(|m| m.len()).unwrap_or(0) / 1_000_000),
        Err(e) => eprintln!("BESTAND MISLUKT: {e:#}"),
    }

    let t = Instant::now();
    let code = InternetCode::nieuw();
    let r_internet = Relay::standaard().and_then(|relay| werk::verstuur_internet(&code, &relay, &scan, &ids, &verzamelaars, &omg, &k));
    match &r_internet {
        Ok(()) => {
            std::fs::write(uit.join("code.txt"), code.weergave())?;
            eprintln!("internet klaar in {:.1}s", t.elapsed().as_secs_f64());
        }
        Err(e) => eprintln!("INTERNET MISLUKT: {e:#}"),
    }
    begrensd.bewaar(&uit.join("opdrachten.json"));
    if r_bestand.is_err() || r_internet.is_err() {
        bail!("versturen mislukt");
    }
    Ok(())
}

fn nieuw(route: &str, bron: &Path, uit: &Path) -> Result<()> {
    std::fs::create_dir_all(uit)?;
    let begrensd = Begrensd::new();
    let apparaat = werk::apparaat(begrensd.as_ref());
    eprintln!("doel: {:?} {} {} {}", apparaat.os, apparaat.os_versie, apparaat.arch, apparaat.thuis.display());
    let k = klus();
    let t = Instant::now();
    let sessie = match route {
        "internet" => {
            let code = std::fs::read_to_string(bron).context("code lezen")?;
            werk::ontvang_internet(code.trim(), &Relay::standaard()?, &werk::ontvangen_map(), &k)?
        }
        "bestand" => werk::ontvang_bestand(bron, &wachtwoord(), &werk::ontvangen_map(), &k)?,
        _ => bail!("route is internet of bestand"),
    };
    eprintln!("ontvangen in {:.1}s: sessie {sessie}", t.elapsed().as_secs_f64());
    std::fs::write(uit.join("sessie.txt"), &sessie)?;
    let herstellers = platform::herstellers();
    let o = werk::ontvangst(&werk::sessie_map(&sessie)?, &herstellers)?;
    eprintln!("ontvangst: {} onderdelen van {:?}, beheerder {}, sluit eerst {:?}", o.onderdelen.len(), o.bron.os, o.beheerder, o.sluit_eerst);
    for (id, r) in &o.mislukt {
        eprintln!("NIET INGEPAKT {id}: {}", r.nl);
    }
    schrijf_json(&uit.join("ontvangst.json"), &o)?;
    let open = werk::draaiende_apps(&o.sluit_eerst, begrensd.as_ref());
    if !open.is_empty() {
        eprintln!("nog open, sluiten: {open:?}");
        werk::sluit_apps(&open, begrensd.as_ref(), Duration::from_secs(20));
    }

    let mut doel = Doel::echt(apparaat, &sessie, true)?;
    doel.uitvoerder = begrensd.clone();
    let t = Instant::now();
    let v = werk::neerzetten(&sessie, &[], &herstellers, &doel, &k)?;
    eprintln!("neergezet in {:.1}s", t.elapsed().as_secs_f64());
    for u in &v.uitkomsten {
        eprintln!("{:<12} {}", format!("{:?}", u.status), u.id);
        for r in &u.regels {
            eprintln!("               {}", r.nl);
        }
    }
    for s in &v.handmatig {
        eprintln!("ZELF DOEN: {}", s.tekst.nl);
    }
    let n = |s: Status| v.uitkomsten.iter().filter(|u| u.status == s).count();
    eprintln!(
        "samen: {} gelukt, {} deels, {} mislukt, {} overgeslagen",
        n(Status::Gelukt),
        n(Status::Deels),
        n(Status::Mislukt),
        n(Status::Overgeslagen)
    );
    schrijf_json(&uit.join("verslag.json"), &v)?;
    match werk::bewaar_verslag(&sessie, Some(uit), true) {
        Ok(p) => eprintln!("verslag als html: {}", p.display()),
        Err(e) => eprintln!("VERSLAG ALS HTML MISLUKT: {e:#}"),
    }
    begrensd.bewaar(&uit.join("opdrachten.json"));
    Ok(())
}

fn terug(uit: &Path) -> Result<()> {
    let sessie = std::fs::read_to_string(uit.join("sessie.txt")).context("sessie.txt lezen")?;
    let begrensd = Begrensd::new();
    let t = Instant::now();
    let niet = werk::terugdraaien(sessie.trim(), begrensd.as_ref())?;
    eprintln!("teruggedraaid in {:.1}s, {} regels niet gelukt", t.elapsed().as_secs_f64(), niet.len());
    for r in &niet {
        eprintln!("NIET TERUG: {r}");
    }
    schrijf_json(&uit.join("terug.json"), &niet)?;
    begrensd.bewaar(&uit.join("opdrachten-terug.json"));
    Ok(())
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    match a.as_slice() {
        ["oud", uit] => oud(Path::new(uit)),
        ["nieuw", route, bron, uit] => nieuw(route, &PathBuf::from(bron), Path::new(uit)),
        ["terug", uit] => terug(Path::new(uit)),
        _ => bail!("gebruik: e2e oud <uitmap> | e2e nieuw internet|bestand <code-of-bestand> <uitmap> | e2e terug <uitmap>"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn past_op_voorvoegsel_en_naam() {
        let r = vec!["dev:cli:".to_string(), "app:firefox".into(), "sleutels*".into()];
        assert!(past("dev:cli:gh", &r));
        assert!(past("APP:Firefox", &r));
        assert!(!past("app:firefox-dev", &r));
        assert!(past("sleutels:referenties", &r));
        assert!(!past("dev:git", &r));
    }

    #[test]
    fn kort_verbergt_wachtwoord() {
        assert_eq!(kort("security", &["add-generic-password", "-w", "geheim", "-s", "a b"]), "security add-generic-password -w *** -s 'a b'");
    }
}
