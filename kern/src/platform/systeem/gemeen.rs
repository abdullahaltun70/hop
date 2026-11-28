//! Kleine hulpjes die systeem, bestanden en ontwikkelaar delen.

use crate::bundel::onderdeel_map;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Tekst};
use std::path::{Path, PathBuf};

/// Een onderdeel met redelijke standaarden: komt overal volledig over, staat aan.
pub fn onderdeel(id: &str, soort: Soort, naam: Tekst) -> Onderdeel {
    Onderdeel {
        id: id.to_string(),
        soort,
        naam,
        uitleg: None,
        grootte: 0,
        aantal: None,
        standaard_aan: true,
        hoort_bij: None,
        naar_mac: Dekking::Volledig,
        naar_windows: Dekking::Volledig,
        icoon: None,
        vraagt: vec![],
        sluit_eerst: vec![],
        meta: serde_json::Value::Null,
    }
}

/// De inhoud voor het manifest, met de vaste map.
pub fn inhoud(o: &Onderdeel, code: &str, grootte: u64, meta: serde_json::Value) -> OnderdeelInhoud {
    OnderdeelInhoud {
        id: o.id.clone(),
        soort: o.soort,
        naam: o.naam.clone(),
        code: code.to_string(),
        map: onderdeel_map(&o.id),
        hoort_bij: o.hoort_bij.clone(),
        grootte,
        meta,
    }
}

/// Dekking voor het doel-OS, gezien vanaf een bron-OS: zelfde OS volledig, anders `kruis`.
pub fn dekking(bron: Os, doel: Os, kruis: Dekking) -> Dekking {
    if bron == doel {
        Dekking::Volledig
    } else {
        kruis
    }
}

/// Zet `naar_mac` en `naar_windows` vanaf het bron-OS.
pub fn zet_dekking(o: &mut Onderdeel, bron: Os, kruis: Dekking) {
    o.naar_mac = dekking(bron, Os::Mac, kruis.clone());
    o.naar_windows = dekking(bron, Os::Windows, kruis);
}

pub fn niet(nl: &str, en: &str) -> Dekking {
    Dekking::Niet(Tekst::new(nl, en))
}

pub fn deels(nl: &str, en: &str) -> Dekking {
    Dekking::Deels(Tekst::new(nl, en))
}

/// Grootte in gewone woorden ("1,4 GB" en "1.4 GB").
pub fn grootte_tekst(bytes: u64) -> Tekst {
    const EENHEDEN: [&str; 5] = ["bytes", "kB", "MB", "GB", "TB"];
    let mut w = bytes as f64;
    let mut i = 0;
    while w >= 1000.0 && i < EENHEDEN.len() - 1 {
        w /= 1000.0;
        i += 1;
    }
    let en = if i == 0 { format!("{bytes} bytes") } else if w < 10.0 { format!("{w:.1} {}", EENHEDEN[i]) } else { format!("{w:.0} {}", EENHEDEN[i]) };
    Tekst::new(en.replace('.', ","), en)
}

/// Getal met punt als duizendtal (nl) en komma (en).
pub fn getal(n: u64) -> (String, String) {
    let s = n.to_string();
    let mut uit = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            uit.push('.');
        }
        uit.push(c);
    }
    (uit.clone(), uit.replace('.', ","))
}

/// "1 bestand" of "12 bestanden" in beide talen.
pub fn aantal(n: u64, nl: (&str, &str), en: (&str, &str)) -> Tekst {
    let (gnl, gen) = getal(n);
    Tekst::new(
        format!("{gnl} {}", if n == 1 { nl.0 } else { nl.1 }),
        format!("{gen} {}", if n == 1 { en.0 } else { en.1 }),
    )
}

/// Twee teksten achter elkaar met een middenpunt.
pub fn samen(a: Tekst, b: Tekst) -> Tekst {
    Tekst::new(format!("{} · {}", a.nl, b.nl), format!("{} · {}", a.en, b.en))
}

/// Grootte en aantal bestanden van een pad (bestand of map), zonder koppelingen te volgen.
pub fn grootte_van(pad: &Path, overslaan: &dyn Fn(&Path) -> bool) -> (u64, u64) {
    let Ok(m) = pad.symlink_metadata() else { return (0, 0) };
    if m.is_file() {
        return (m.len(), 1);
    }
    let (mut b, mut n) = (0u64, 0u64);
    let mut it = walkdir::WalkDir::new(pad).follow_links(false).min_depth(1).into_iter();
    while let Some(e) = it.next() {
        let Ok(e) = e else { continue };
        let rel = e.path().strip_prefix(pad).unwrap_or(e.path());
        if overslaan(rel) {
            if e.file_type().is_dir() {
                it.skip_current_dir();
            }
            continue;
        }
        if e.file_type().is_file() {
            if let Ok(m) = e.metadata() {
                b += m.len();
                n += 1;
            }
        }
    }
    (b, n)
}

/// Roaming-map van Windows binnen de thuismap.
pub fn win_roaming(thuis: &Path) -> PathBuf {
    thuis.join("AppData").join("Roaming")
}

/// Local-map van Windows binnen de thuismap.
pub fn win_local(thuis: &Path) -> PathBuf {
    thuis.join("AppData").join("Local")
}

/// Relatief pad met schuine strepen omzetten naar een pad onder `basis`.
pub fn onder(basis: &Path, rel: &str) -> PathBuf {
    let mut p = basis.to_path_buf();
    for d in rel.split('/').filter(|d| !d.is_empty()) {
        p.push(d);
    }
    p
}

/// Pad als tekst met schuine strepen zoals het doel-OS ze schrijft.
pub fn pad_tekst(p: &Path, os: Os) -> String {
    let s = p.to_string_lossy().into_owned();
    match os {
        Os::Windows => s.replace('/', "\\"),
        Os::Mac => s,
    }
}

/// Vervang de thuismap van de bron in tekst door die van het doel. Werkt met
/// beide soorten schuine strepen en met `file://`-adressen.
pub fn herschrijf_thuis(tekst: &str, bron: &Path, bron_os: Os, doel: &Path, doel_os: Os) -> String {
    let b = pad_tekst(bron, bron_os);
    let d = pad_tekst(doel, doel_os);
    if b.is_empty() || b == d {
        return tekst.to_string();
    }
    let mut uit = tekst.replace(&b, &d);
    if bron_os == Os::Windows {
        // ook de variant met gewone schuine strepen (C:/Users/x)
        uit = uit.replace(&b.replace('\\', "/"), &d);
    }
    let bu = format!("file://{}", procent(&b.replace('\\', "/")));
    let du = format!("file://{}", procent(&d.replace('\\', "/")));
    uit.replace(&bu, &du)
}

/// Procent-codering voor paden in file://-adressen (zoals de Dock ze schrijft).
pub fn procent(pad: &str) -> String {
    let mut uit = String::new();
    for b in pad.bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            uit.push(b as char);
        } else {
            uit.push_str(&format!("%{b:02X}"));
        }
    }
    uit
}

/// Terug van procent-codering naar tekst.
pub fn ontprocent(s: &str) -> String {
    let b = s.as_bytes();
    let mut uit = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && s.is_char_boundary(i + 3) {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                uit.push(v);
                i += 3;
                continue;
            }
        }
        uit.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&uit).into_owned()
}

/// Pad uit een file://-adres ("file:///Applications/Slack.app/" wordt "/Applications/Slack.app").
pub fn pad_uit_url(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    let s = ontprocent(rest);
    let s = s.trim_end_matches('/');
    if s.is_empty() {
        return None;
    }
    Some(PathBuf::from(s))
}

/// Base64 (standaard alfabet), voor PowerShell -EncodedCommand.
pub fn base64(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut uit = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        uit.push(A[(n >> 18) as usize & 63] as char);
        uit.push(A[(n >> 12) as usize & 63] as char);
        uit.push(if c.len() > 1 { A[(n >> 6) as usize & 63] as char } else { '=' });
        uit.push(if c.len() > 2 { A[n as usize & 63] as char } else { '=' });
    }
    uit
}

/// Opdrachtregel voor PowerShell met het script veilig gecodeerd (UTF-16LE, base64).
pub fn powershell(script: &str) -> Vec<String> {
    let mut b = Vec::with_capacity(script.len() * 2);
    for u in script.encode_utf16() {
        b.extend_from_slice(&u.to_le_bytes());
    }
    vec![
        "powershell".into(),
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-ExecutionPolicy".into(),
        "Bypass".into(),
        "-EncodedCommand".into(),
        base64(&b),
    ]
}

/// Tekst veilig tussen enkele aanhalingstekens voor PowerShell.
pub fn ps_tekst(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Tekst veilig tussen enkele aanhalingstekens voor een Unix-shell.
pub fn sh_tekst(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Is dit een veilige pakketnaam om aan een shell te geven?
pub fn veilige_naam(s: &str) -> bool {
    !s.is_empty() && s.len() < 200 && s.chars().all(|c| c.is_ascii_alphanumeric() || "@/._-+".contains(c)) && !s.starts_with('-')
}

/// Draai een opdracht in de shell van de gebruiker (Mac: login-zsh zodat PATH klopt;
/// Windows: cmd). Geeft (prog, args).
pub fn shell_opdracht(os: Os, regel: &str) -> (String, Vec<String>) {
    match os {
        Os::Mac => ("/bin/zsh".into(), vec!["-lc".into(), regel.into()]),
        Os::Windows => ("cmd".into(), vec!["/d".into(), "/c".into(), regel.into()]),
    }
}

/// Hoofdversie van macOS uit `Apparaat.os_versie` ("10.15.7" geeft 10, "27.2" geeft 27).
/// Onbekend telt als nieuw.
pub fn mac_versie(os_versie: &str) -> u32 {
    os_versie.split('.').next().and_then(|d| d.trim().parse().ok()).unwrap_or(99)
}

/// Bouwnummer van Windows uit `os_versie` ("10.0.22631" geeft 22631). Onbekend telt als nieuw.
pub fn win_bouw(os_versie: &str) -> u32 {
    os_versie.split('.').nth(2).and_then(|d| d.trim().parse().ok()).unwrap_or(99_999)
}

/// Adres van een paneel in Systeeminstellingen (macOS 13 en nieuwer) of Systeemvoorkeuren (ouder).
pub fn mac_paneel(os_versie: &str, nieuw: &str, oud: &str) -> String {
    format!("x-apple.systempreferences:{}", if mac_versie(os_versie) >= 13 { nieuw } else { oud })
}

/// Tekst uit hex (zoals `sqlite3` met `hex()` hem geeft).
pub fn uit_hex(s: &str) -> Option<String> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let b: Option<Vec<u8>> = (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect();
    String::from_utf8(b?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grootte_en_getal() {
        assert_eq!(grootte_tekst(1_400_000_000).nl, "1,4 GB");
        assert_eq!(grootte_tekst(1_400_000_000).en, "1.4 GB");
        assert_eq!(grootte_tekst(12).nl, "12 bytes");
        assert_eq!(getal(1234567).0, "1.234.567");
        assert_eq!(aantal(1, ("bestand", "bestanden"), ("file", "files")).nl, "1 bestand");
    }

    #[test]
    fn versies() {
        assert_eq!(mac_versie("10.15.7"), 10);
        assert_eq!(mac_versie("27.2"), 27);
        assert_eq!(mac_versie("proef"), 99);
        assert_eq!(win_bouw("10.0.17763"), 17763);
        assert_eq!(uit_hex("6F6D77").as_deref(), Some("omw"));
        assert!(mac_paneel("12.6", "a", "b").ends_with(":b"));
    }

    #[test]
    fn base64_klopt() {
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
    }

    #[test]
    fn urls() {
        assert_eq!(pad_uit_url("file:///Applications/Google%20Chrome.app/").unwrap(), PathBuf::from("/Applications/Google Chrome.app"));
        assert_eq!(procent("/Applications/Google Chrome.app"), "/Applications/Google%20Chrome.app");
        let t = herschrijf_thuis("file:///Users/oud/Downloads/ en /Users/oud/x", Path::new("/Users/oud"), Os::Mac, Path::new("/Users/nieuw"), Os::Mac);
        assert_eq!(t, "file:///Users/nieuw/Downloads/ en /Users/nieuw/x");
        let w = herschrijf_thuis("C:\\Users\\oud\\a en C:/Users/oud/b", Path::new("C:\\Users\\oud"), Os::Windows, Path::new("/Users/nieuw"), Os::Mac);
        assert_eq!(w, "/Users/nieuw\\a en /Users/nieuw/b");
    }
}
