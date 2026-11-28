//! Installeren op een Mac zonder Homebrew: cask-gegevens vers van de Homebrew-API,
//! zelf downloaden, sha256 controleren, dmg koppelen of zip uitpakken, `.app` naar
//! `h.programmas`, `.pkg` als beheerdersstap. Plus de App Store en de meegenomen bundel.

use super::{t, AppMeta, Diensten};
use crate::herstel::Herstel;
use crate::model::{Stap, Status, Tekst, Uitkomst, Voortgang};
use anyhow::{bail, Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Codenamen van macOS zoals Homebrew ze gebruikt, nieuwste eerst.
const CODENAMEN: &[(u32, &str)] = &[
    (27, "golden_gate"),
    (26, "tahoe"),
    (15, "sequoia"),
    (14, "sonoma"),
    (13, "ventura"),
    (12, "monterey"),
    (11, "big_sur"),
    (10, "catalina"),
];

/// Wat er uit één cask geïnstalleerd moet worden, voor dit doelapparaat.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CaskPlan {
    pub token: String,
    pub naam: String,
    pub url: String,
    /// None bij `no_check`: dan alleen de ondertekening controleren.
    pub sha256: Option<String>,
    pub versie: String,
    pub homepage: Option<String>,
    /// (pad in de container, naam in de programmamap)
    pub apps: Vec<(String, String)>,
    /// Mappen met apps (`suite`): (pad in de container, naam in de programmamap).
    pub suites: Vec<(String, String)>,
    pub pkgs: Vec<String>,
    /// Alleen een Intel-versie op Apple silicon: draait via Rosetta.
    pub rosetta: bool,
}

pub fn platformsleutel(os_versie: &str, arch: &str) -> String {
    let mut delen = os_versie.split('.');
    let hoofd: u32 = delen.next().and_then(|d| d.parse().ok()).unwrap_or(0);
    let naam = if hoofd >= CODENAMEN[0].0 {
        CODENAMEN[0].1
    } else {
        CODENAMEN.iter().find(|(v, _)| *v <= hoofd).map(|(_, n)| *n).unwrap_or("catalina")
    };
    if is_arm(arch) {
        format!("arm64_{naam}")
    } else {
        naam.to_string()
    }
}

fn is_arm(arch: &str) -> bool {
    matches!(arch, "aarch64" | "arm64")
}

fn versie_getallen(s: &str) -> Vec<u32> {
    s.split('.').map(|d| d.trim().parse().unwrap_or(0)).collect()
}

/// Kies url, sha256 en artefacten uit de cask-JSON voor dit macOS en deze architectuur.
/// Fout = uitleg voor de gebruiker waarom het niet kan.
pub fn kies_variant(json: &Value, os_versie: &str, arch: &str) -> std::result::Result<CaskPlan, Tekst> {
    let sleutel = platformsleutel(os_versie, arch);
    let mut v = json.clone();
    if let Some(var) = json.get("variations").and_then(|x| x.get(&sleutel)).and_then(|x| x.as_object()) {
        if let Some(obj) = v.as_object_mut() {
            for (k, w) in var {
                obj.insert(k.clone(), w.clone());
            }
        }
    }
    let naam = v.get("name").and_then(|n| n.get(0)).and_then(|n| n.as_str()).unwrap_or("").to_string();
    let mut rosetta = false;
    if let Some(dep) = v.get("depends_on") {
        if let Some(min) = dep.pointer("/macos/>=").and_then(|m| m.get(0)).and_then(|m| m.as_str()) {
            if versie_getallen(os_versie) < versie_getallen(min) {
                return Err(t(
                    &format!("Deze app vraagt macOS {min} of nieuwer."),
                    &format!("This app needs macOS {min} or newer."),
                ));
            }
        }
        if let Some(archs) = dep.get("arch").and_then(|a| a.as_array()) {
            let soorten: Vec<&str> = archs.iter().filter_map(|a| a.get("type").and_then(|t| t.as_str())).collect();
            let wil = if is_arm(arch) { "arm" } else { "intel" };
            if !soorten.is_empty() && !soorten.contains(&wil) {
                if is_arm(arch) && soorten.contains(&"intel") {
                    rosetta = true;
                } else {
                    return Err(t(
                        "Deze app is er alleen voor een ander soort Mac-processor.",
                        "This app only exists for a different kind of Mac processor.",
                    ));
                }
            }
        }
    }
    if let Some(lijst) = json.get("supported_platforms").and_then(|s| s.as_array()) {
        let ok = lijst.is_empty() || lijst.iter().any(|p| p.as_str() == Some(&sleutel));
        if !ok {
            return Err(t(
                "Deze app is er niet voor deze versie van macOS of deze Mac.",
                "This app is not available for this macOS version or this Mac.",
            ));
        }
    }
    let url = v.get("url").and_then(|u| u.as_str()).unwrap_or("").to_string();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(t("Geen downloadadres gevonden.", "No download address found."));
    }
    let sha256 = match v.get("sha256").and_then(|s| s.as_str()) {
        Some("no_check") | None => None,
        Some(s) => Some(s.to_ascii_lowercase()),
    };
    let mut plan = CaskPlan {
        token: v.get("token").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        naam,
        url,
        sha256,
        versie: v.get("version").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        homepage: v.get("homepage").and_then(|x| x.as_str()).map(String::from),
        rosetta,
        ..Default::default()
    };
    for a in v.get("artifacts").and_then(|a| a.as_array()).into_iter().flatten() {
        let Some(obj) = a.as_object() else { continue };
        let doelnaam = |bron: &str, arr: &[Value]| -> String {
            // "target" staat naast het artefact (volledig pad) of als tweede element.
            let t = obj
                .get("target")
                .and_then(|t| t.as_str())
                .or_else(|| arr.get(1).and_then(|x| x.get("target")).and_then(|t| t.as_str()));
            let naam = t.unwrap_or(bron);
            naam.rsplit('/').next().unwrap_or(naam).to_string()
        };
        if let Some(arr) = obj.get("app").and_then(|x| x.as_array()) {
            if let Some(b) = arr.first().and_then(|x| x.as_str()) {
                plan.apps.push((b.to_string(), doelnaam(b, arr)));
            }
        }
        if let Some(arr) = obj.get("suite").and_then(|x| x.as_array()) {
            if let Some(b) = arr.first().and_then(|x| x.as_str()) {
                plan.suites.push((b.to_string(), doelnaam(b, arr)));
            }
        }
        if let Some(arr) = obj.get("pkg").and_then(|x| x.as_array()) {
            if let Some(b) = arr.first().and_then(|x| x.as_str()) {
                plan.pkgs.push(b.to_string());
            }
        }
    }
    if plan.apps.is_empty() && plan.suites.is_empty() && plan.pkgs.is_empty() {
        return Err(t(
            "Deze app installeer je zelf; Hop kan dat hier niet.",
            "You install this app yourself; Hop cannot do it here.",
        ));
    }
    Ok(plan)
}

/// Sha256 van een bestand, als kleine letters.
pub fn sha256_van(p: &Path) -> Result<String> {
    let mut f = fs::File::open(p)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Dmg,
    Zip,
    Pkg,
    Tar,
    Onbekend,
}

/// Soort bestand aan de inhoud zien (adressen zeggen vaak niets).
pub fn container_van(p: &Path) -> Container {
    let mut kop = [0u8; 8];
    let Ok(mut f) = fs::File::open(p) else { return Container::Onbekend };
    let n = f.read(&mut kop).unwrap_or(0);
    let kop = &kop[..n];
    if kop.starts_with(b"PK\x03\x04") {
        return Container::Zip;
    }
    if kop.starts_with(b"xar!") {
        return Container::Pkg;
    }
    // dmg: "koly" in de laatste 512 bytes. Vóór de tar-kop: een schijfkopie met
    // bzip2-blokken (UDBZ) begint zelf ook met "BZh".
    if let Ok(m) = f.metadata() {
        if m.len() >= 512 {
            use std::io::{Seek, SeekFrom};
            let mut staart = [0u8; 4];
            if f.seek(SeekFrom::End(-512)).is_ok() && f.read_exact(&mut staart).is_ok() && &staart == b"koly" {
                return Container::Dmg;
            }
        }
    }
    if kop.starts_with(&[0x1f, 0x8b]) || kop.starts_with(b"BZh") || kop.starts_with(&[0xfd, b'7', b'z', b'X', b'Z', 0]) {
        return Container::Tar;
    }
    let naam = p.to_string_lossy().to_lowercase();
    if naam.ends_with(".dmg") {
        Container::Dmg
    } else {
        Container::Onbekend
    }
}

/// Zoek `naam` in `wortel` tot drie niveaus diep (voor artefacten in een submap).
fn zoek(wortel: &Path, rel: &str) -> Option<PathBuf> {
    let direct = wortel.join(rel);
    if direct.symlink_metadata().is_ok() {
        return Some(direct);
    }
    let naam = rel.rsplit('/').next()?;
    walkdir::WalkDir::new(wortel)
        .max_depth(3)
        .follow_links(false)
        .into_iter()
        .flatten()
        .find(|e| e.file_name().to_string_lossy() == naam)
        .map(|e| e.into_path())
}

fn s(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn meld(h: &Herstel, id: &str, nl: &str, en: &str, gedaan: u64, totaal: u64) {
    h.meld(Voortgang {
        fase: "installeren".into(),
        onderdeel: Some(id.to_string()),
        tekst: Some(Tekst::new(nl, en)),
        gedaan,
        totaal,
    });
}

/// Stond (een van) deze apps er al?
pub fn staat_er_al(h: &Herstel, namen: &[String]) -> Option<String> {
    namen.iter().find(|n| !n.is_empty() && h.programmas.join(n).exists()).cloned()
}

pub fn stond_er_al(id: &str, naam: &str) -> Uitkomst {
    let mut u = Uitkomst::gelukt(id);
    u.status = Status::Overgeslagen;
    u.regels.push(t(&format!("{naam} stond er al"), &format!("{naam} was already there")));
    u
}

/// Installeer een cask. `werk` is een eigen map (in de ontvangen bundel).
pub fn installeer_cask(id: &str, meta: &AppMeta, token: &str, d: &Diensten, h: &mut Herstel, werk: &Path) -> Result<Uitkomst> {
    let naam = meta.naam.clone();
    meld(h, id, &format!("{naam} opzoeken"), &format!("Looking up {naam}"), 0, 0);
    let json = d
        .net
        .tekst(&format!("https://formulae.brew.sh/api/cask/{token}.json"))
        .with_context(|| format!("gegevens van {token} ophalen"))?;
    let v: Value = serde_json::from_str(&json).context("cask-gegevens lezen")?;
    let plan = match kies_variant(&v, &h.doel.os_versie, &h.doel.arch) {
        Ok(p) => p,
        Err(uitleg) => {
            let mut u = Uitkomst::gelukt(id);
            u.status = Status::Mislukt;
            u.regels.push(uitleg);
            u.handmatig.push(zoek_stap(meta));
            return Ok(u);
        }
    };
    let mut namen: Vec<String> = plan.apps.iter().map(|(_, n)| n.clone()).collect();
    namen.extend(meta.mac_apps.iter().cloned());
    if let Some(n) = staat_er_al(h, &namen) {
        return Ok(stond_er_al(id, n.trim_end_matches(".app")));
    }

    fs::create_dir_all(werk)?;
    let bestandsnaam = plan
        .url
        .split(['?', '#'])
        .next()
        .and_then(|u| u.rsplit('/').next())
        .map(super::veilig)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "download".into());
    let download = werk.join(&bestandsnaam);
    meld(h, id, &format!("{naam} downloaden"), &format!("Downloading {naam}"), 0, 0);
    {
        let melder = h.melder.clone();
        let (nl, en) = (format!("{naam} downloaden"), format!("Downloading {naam}"));
        let idc = id.to_string();
        d.net.download(&plan.url, &download, &move |g, tot| {
            melder(Voortgang {
                fase: "installeren".into(),
                onderdeel: Some(idc.clone()),
                tekst: Some(Tekst::new(nl.clone(), en.clone())),
                gedaan: g,
                totaal: tot,
            })
        })?;
    }
    if h.geannuleerd() {
        bail!("geannuleerd");
    }
    if let Some(verwacht) = &plan.sha256 {
        let echt = sha256_van(&download)?;
        if &echt != verwacht {
            let _ = fs::remove_file(&download);
            let mut u = Uitkomst::gelukt(id);
            u.status = Status::Mislukt;
            u.regels.push(t(
                "De download klopte niet met de controlegetallen; niets geïnstalleerd.",
                "The download did not match its checksum; nothing installed.",
            ));
            u.handmatig.push(zoek_stap(meta));
            return Ok(u);
        }
    }
    meld(h, id, &format!("{naam} installeren"), &format!("Installing {naam}"), 0, 0);
    let uit = werk.join("uit");
    if uit.exists() {
        fs::remove_dir_all(&uit)?;
    }
    fs::create_dir_all(&uit)?;
    let u = h.uitvoerder.clone();
    let soort = container_van(&download);
    let mut gekoppeld: Option<PathBuf> = None;
    let wortel: PathBuf = match soort {
        Container::Dmg => {
            let mnt = werk.join("koppel");
            fs::create_dir_all(&mnt)?;
            let o = u.draai(
                "hdiutil",
                &["attach", "-nobrowse", "-readonly", "-noautoopen", "-mountpoint", &s(&mnt), &s(&download)],
                Some(b"Y\n"),
            )?;
            if !o.ok() {
                bail!("schijfkopie openen mislukt: {}", o.fout().trim());
            }
            gekoppeld = Some(mnt.clone());
            mnt
        }
        Container::Zip => {
            let o = u.draai("ditto", &["-x", "-k", &s(&download), &s(&uit)], None)?;
            if !o.ok() {
                bail!("uitpakken mislukt: {}", o.fout().trim());
            }
            uit.clone()
        }
        Container::Tar => {
            let o = u.draai("tar", &["-xf", &s(&download), "-C", &s(&uit)], None)?;
            if !o.ok() {
                bail!("uitpakken mislukt: {}", o.fout().trim());
            }
            uit.clone()
        }
        Container::Pkg => werk.to_path_buf(),
        Container::Onbekend => bail!("onbekend soort download"),
    };
    let resultaat = plaats_artefacten(id, meta, &plan, &wortel, &download, soort, werk, h);
    if let Some(mnt) = gekoppeld {
        let o = u.draai("hdiutil", &["detach", &s(&mnt), "-quiet"], None);
        if !o.is_ok_and(|o| o.ok()) {
            let _ = u.draai("hdiutil", &["detach", &s(&mnt), "-force", "-quiet"], None);
        }
    }
    if plan.pkgs.is_empty() || soort != Container::Pkg {
        let _ = fs::remove_file(&download);
    }
    let _ = fs::remove_dir_all(&uit);
    let mut uitk = resultaat?;
    if plan.rosetta {
        uitk.regels.push(t("Draait via Rosetta (Intel-versie)", "Runs through Rosetta (Intel version)"));
    }
    Ok(uitk)
}

#[allow(clippy::too_many_arguments)]
fn plaats_artefacten(
    id: &str,
    meta: &AppMeta,
    plan: &CaskPlan,
    wortel: &Path,
    download: &Path,
    soort: Container,
    werk: &Path,
    h: &mut Herstel,
) -> Result<Uitkomst> {
    let u = h.uitvoerder.clone();
    let mut uitk = Uitkomst::gelukt(id);
    let klaar = werk.join("klaar");
    fs::create_dir_all(&klaar)?;
    let quarantaine = format!(
        "0081;{:x};Hop;",
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
    );
    for (bron, doelnaam) in plan.apps.iter().chain(plan.suites.iter()) {
        let Some(gevonden) = zoek(wortel, bron) else {
            bail!("{bron} niet gevonden in de download");
        };
        // Eerst uit de (alleen-lezen) schijfkopie naar een eigen map, met ditto zodat
        // koppelingen, rechten en handtekening heel blijven.
        let tussen = klaar.join(doelnaam);
        let o = u.draai("ditto", &[&s(&gevonden), &s(&tussen)], None)?;
        if !o.ok() {
            bail!("kopiëren mislukt: {}", o.fout().trim());
        }
        if plan.sha256.is_none() && !ondertekening_ok(h, &tussen)? {
            let mut m = Uitkomst::gelukt(id);
            m.status = Status::Mislukt;
            m.regels.push(t(
                "De app is niet goed ondertekend; niets geïnstalleerd.",
                "The app is not properly signed; nothing installed.",
            ));
            m.handmatig.push(zoek_stap(meta));
            return Ok(m);
        }
        let _ = u.draai("xattr", &["-w", "com.apple.quarantine", &quarantaine, &s(&tussen)], None);
        let doel = h.programmas.join(doelnaam);
        h.plaats(&tussen, &doel)?;
        uitk.regels.push(t(
            &format!("{} {} geïnstalleerd", doelnaam.trim_end_matches(".app"), plan.versie),
            &format!("{} {} installed", doelnaam.trim_end_matches(".app"), plan.versie),
        ));
    }
    for pkg in &plan.pkgs {
        let pad = if soort == Container::Pkg {
            download.to_path_buf()
        } else {
            let Some(gevonden) = zoek(wortel, pkg) else {
                bail!("{pkg} niet gevonden in de download");
            };
            let doel = klaar.join(pkg.rsplit('/').next().unwrap_or(pkg));
            let o = u.draai("ditto", &[&s(&gevonden), &s(&doel)], None)?;
            if !o.ok() {
                bail!("kopiëren mislukt: {}", o.fout().trim());
            }
            doel
        };
        h.beheerder(
            id,
            t(&format!("{} installeren", meta.naam), &format!("Install {}", meta.naam)),
            vec!["installer".into(), "-pkg".into(), s(&pad), "-target".into(), "/".into()],
        );
        uitk.regels.push(t(
            "Wordt aan het eind geïnstalleerd, met je wachtwoord",
            "Will be installed at the end, with your password",
        ));
    }
    Ok(uitk)
}

/// `codesign --verify` en `spctl` (voor casks zonder controlegetal).
fn ondertekening_ok(h: &Herstel, app: &Path) -> Result<bool> {
    let u = &h.uitvoerder;
    let c = u.draai("codesign", &["--verify", "--deep", "--strict", &s(app)], None)?;
    if !c.ok() {
        return Ok(false);
    }
    let g = u.draai("spctl", &["--assess", "--type", "execute", &s(app)], None)?;
    Ok(g.ok())
}

/// Knop naar de website van de maker, of zoeken.
pub fn zoek_stap(meta: &AppMeta) -> Stap {
    let (open, knop) = match &meta.homepage {
        Some(h) if h.starts_with("http") => (h.clone(), t("Open de website", "Open the website")),
        _ => (
            format!("https://duckduckgo.com/?q={}", procent(&format!("{} download", meta.naam))),
            t("Zoek de app", "Find the app"),
        ),
    };
    Stap {
        tekst: t(&format!("Installeer {} zelf", meta.naam), &format!("Install {} yourself", meta.naam)),
        open: Some(open),
        knop: Some(knop),
    }
}

pub fn procent(s: &str) -> String {
    let mut uit = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            uit.push(b as char);
        } else if b == b' ' {
            uit.push('+');
        } else {
            uit.push_str(&format!("%{b:02X}"));
        }
    }
    uit
}

/// App Store: `mas install` als die er is, anders een stap met de knop.
pub fn installeer_mas(id: &str, meta: &AppMeta, mas_id: u64, d: &Diensten, h: &mut Herstel) -> Result<Uitkomst> {
    if let Some(n) = staat_er_al(h, &meta.mac_apps) {
        return Ok(stond_er_al(id, n.trim_end_matches(".app")));
    }
    let open = format!("macappstore://apps.apple.com/app/id{mas_id}");
    if let Some(mas) = d.mas_paden.iter().find(|p| p.is_file()) {
        meld(h, id, &format!("{} installeren", meta.naam), &format!("Installing {}", meta.naam), 0, 0);
        let o = h.uitvoerder.draai(&s(mas), &["install", &mas_id.to_string()], None)?;
        if o.ok() {
            let mut u = Uitkomst::gelukt(id);
            u.regels.push(t("Geïnstalleerd uit de App Store", "Installed from the App Store"));
            return Ok(u);
        }
    }
    let mut u = Uitkomst::gelukt(id);
    u.status = Status::Deels;
    u.handmatig.push(Stap {
        tekst: t(
            &format!("Installeer {} uit de App Store", meta.naam),
            &format!("Install {} from the App Store", meta.naam),
        ),
        open: Some(open),
        knop: Some(t("Open App Store", "Open App Store")),
    });
    Ok(u)
}

/// Meegenomen app-bundel neerzetten (Mac naar Mac, geen catalogustreffer).
pub fn zet_bundel(id: &str, meta: &AppMeta, map: &Path, h: &mut Herstel) -> Result<Option<Uitkomst>> {
    let Some(bestand) = &meta.app_bestand else { return Ok(None) };
    let bron = map.join("bundel").join(bestand);
    if !bron.is_dir() {
        return Ok(None);
    }
    if h.programmas.join(bestand).exists() {
        return Ok(Some(stond_er_al(id, bestand.trim_end_matches(".app"))));
    }
    let doel_arch = if is_arm(&h.doel.arch) { "arm64" } else { "x86_64" };
    let mut u = Uitkomst::gelukt(id);
    if !meta.archs.is_empty() && !meta.archs.iter().any(|a| a == doel_arch) {
        if doel_arch == "arm64" && meta.archs.iter().any(|a| a == "x86_64") {
            u.regels.push(t("Draait via Rosetta (Intel-versie)", "Runs through Rosetta (Intel version)"));
        } else {
            u.status = Status::Mislukt;
            u.regels.push(t(
                "Deze app is gemaakt voor een ander soort Mac-processor.",
                "This app was made for a different kind of Mac processor.",
            ));
            u.handmatig.push(zoek_stap(meta));
            return Ok(Some(u));
        }
    }
    let doel = h.programmas.join(bestand);
    h.plaats(&bron, &doel)?;
    u.regels.push(t(&format!("{} overgezet", meta.naam), &format!("{} copied over", meta.naam)));
    Ok(Some(u))
}
