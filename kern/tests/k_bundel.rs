use std::fs;
use std::path::{Path, PathBuf};
use verhuis_kern::bundel::*;
use verhuis_kern::model::*;
use verhuis_kern::pak::Inpakker;
#[cfg(unix)]
use verhuis_kern::pak::standaard_filter;

fn apparaat() -> Apparaat {
    Apparaat {
        os: Os::Mac,
        os_versie: "27.2".into(),
        arch: "aarch64".into(),
        naam: "proef".into(),
        gebruiker: "proef".into(),
        thuis: PathBuf::from("/Users/proef"),
        verhuis_versie: "1.0.0".into(),
    }
}

fn onderdeel(id: &str) -> Onderdeel {
    Onderdeel {
        id: id.into(),
        soort: Soort::Bestanden,
        naam: Tekst::new(id, id),
        uitleg: None,
        grootte: 10,
        aantal: None,
        standaard_aan: true,
        hoort_bij: None,
        naar_mac: Dekking::Volledig,
        naar_windows: Dekking::Volledig,
        icoon: None,
        vraagt: vec![],
        sluit_eerst: vec![],
        meta: serde_json::json!({"geheim": "niet in plan"}),
    }
}

fn manifest(ids: &[&str]) -> Manifest {
    Manifest {
        versie: BUNDEL_VERSIE,
        bron: apparaat(),
        gemaakt: "2026-11-28T12:00:00Z".into(),
        onderdelen: ids
            .iter()
            .map(|id| OnderdeelInhoud {
                id: id.to_string(),
                soort: Soort::Bestanden,
                naam: Tekst::new(*id, *id),
                code: "proef".into(),
                map: onderdeel_map(id),
                hoort_bij: None,
                grootte: 1,
                meta: serde_json::Value::Null,
            })
            .collect(),
        mislukt: vec![],
    }
}

#[cfg(unix)]
fn modus(p: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::symlink_metadata(p).unwrap().permissions().mode() & 0o777
}

#[test]
#[cfg(unix)]
fn rondgang_met_rechten_tijden_en_koppelingen() {
    use std::os::unix::fs::PermissionsExt;
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(bron.join("sub/diep")).unwrap();
    fs::create_dir_all(bron.join("Cache")).unwrap();
    fs::write(bron.join("Cache/weg.bin"), "cache").unwrap();
    fs::write(bron.join("id_rsa"), "sleutel").unwrap();
    fs::set_permissions(bron.join("id_rsa"), fs::Permissions::from_mode(0o600)).unwrap();
    fs::write(bron.join("sub/script.sh"), "#!/bin/sh").unwrap();
    fs::set_permissions(bron.join("sub/script.sh"), fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(bron.join("sub/diep/lang ").to_path_buf().with_file_name("een naam met spaties en é.txt"), "x").unwrap();
    let lange = "a".repeat(150);
    fs::write(bron.join("sub").join(&lange), "lang").unwrap();
    std::os::unix::fs::symlink("sub/script.sh", bron.join("koppeling")).unwrap();
    let oud = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    fs::File::options().write(true).open(bron.join("id_rsa")).unwrap().set_modified(oud).unwrap();
    let los = t.path().join("los.txt");
    fs::write(&los, "los bestand").unwrap();

    let plan = Plan::new(apparaat(), &[onderdeel("dev:ssh"), onderdeel("bestanden:los")]);
    assert!(plan.onderdelen[0].meta.is_null(), "meta hoort niet in het plan");
    let mut b = BundelSchrijver::new(Vec::new(), &plan).unwrap();
    b.begin_onderdeel("dev:ssh");
    let n = b.map("ssh", &bron, &standaard_filter).unwrap();
    assert!(n > 0);
    b.gegevens("extra/geheim.json", b"{}").unwrap();
    b.begin_onderdeel("bestanden:los");
    b.bestand("los.txt", &los).unwrap();
    let data = b.afsluiten(&manifest(&["dev:ssh", "bestanden:los"])).unwrap();

    let doel = t.path().join("ontvangen");
    let u = pak_uit(&data[..], &doel, &UitpakOpties::default()).unwrap();
    assert_eq!(u.plan.onderdelen.len(), 2);
    assert_eq!(u.manifest.onderdelen.len(), 2);
    assert!(u.overgeslagen.is_empty(), "{:?}", u.overgeslagen);
    let ssh = doel.join("onderdelen/dev_ssh/ssh");
    assert_eq!(fs::read_to_string(ssh.join("id_rsa")).unwrap(), "sleutel");
    assert_eq!(modus(&ssh.join("id_rsa")), 0o600);
    assert_eq!(modus(&ssh.join("sub/script.sh")), 0o755);
    assert_eq!(fs::metadata(ssh.join("id_rsa")).unwrap().modified().unwrap(), oud);
    assert_eq!(fs::read_link(ssh.join("koppeling")).unwrap(), Path::new("sub/script.sh"));
    assert_eq!(fs::read_to_string(ssh.join("sub").join(&lange)).unwrap(), "lang");
    assert!(ssh.join("sub/diep/een naam met spaties en é.txt").exists());
    assert!(!ssh.join("Cache").exists(), "filter moet caches weglaten");
    assert_eq!(fs::read(doel.join("onderdelen/dev_ssh/extra/geheim.json")).unwrap(), b"{}");
    assert_eq!(fs::read_to_string(doel.join("onderdelen/bestanden_los/los.txt")).unwrap(), "los bestand");
    assert!(lees_plan(&doel).is_ok() && lees_manifest(&doel).is_ok());

    // Hervatten: alles staat er al, dus een tweede ronde slaat de bestanden over.
    let compleet = compleet_in(&doel);
    assert!(compleet.iter().any(|c| c.pad == "onderdelen/dev_ssh/ssh/id_rsa" && c.grootte == 7));
    let mut b = BundelSchrijver::new(Vec::new(), &plan).unwrap().met_overslaan(&compleet);
    b.begin_onderdeel("dev:ssh");
    b.map("ssh", &bron, &standaard_filter).unwrap();
    b.begin_onderdeel("bestanden:los");
    b.bestand("los.txt", &los).unwrap();
    assert_eq!(b.geschreven(), 0);
    assert!(b.overgeslagen() > 0);
    let data = b.afsluiten(&manifest(&["dev:ssh", "bestanden:los"])).unwrap();
    pak_uit(&data[..], &doel, &UitpakOpties::default()).unwrap();
    assert_eq!(fs::read_to_string(ssh.join("id_rsa")).unwrap(), "sleutel");
}

#[test]
fn zonder_manifest_is_niet_compleet() {
    let t = tempfile::tempdir().unwrap();
    let plan = Plan::new(apparaat(), &[onderdeel("a")]);
    let b = BundelSchrijver::new(Vec::new(), &plan).unwrap();
    // Afgebroken: geen manifest, wel een geldige tar-eindmarkering.
    let mut w = b;
    w.begin_onderdeel("a");
    w.gegevens("x", b"1").unwrap();
    drop(w);
    let mut tar = tar::Builder::new(Vec::new());
    let mut h = tar::Header::new_gnu();
    h.set_size(2);
    h.set_cksum();
    tar.append_data(&mut h, "plan.json", &b"{}"[..]).unwrap();
    let data = tar.into_inner().unwrap();
    assert!(pak_uit(&data[..], t.path(), &UitpakOpties::default()).is_err());
}

// ── Aanvallen ──

#[allow(dead_code)]
enum Ruw<'a> {
    Bestand(&'a str, &'a [u8]),
    Koppeling(&'a str, &'a str),
    Hard(&'a str, &'a str),
    Map(&'a str),
}

/// Een tar met zelfgemaakte koppen, zonder de controles van de tar-crate.
fn ruwe_tar(delen: &[Ruw]) -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for d in delen {
        let mut h = tar::Header::new_old();
        let (naam, soort, link, data): (&str, tar::EntryType, &str, &[u8]) = match d {
            Ruw::Bestand(n, data) => (n, tar::EntryType::Regular, "", data),
            Ruw::Koppeling(n, l) => (n, tar::EntryType::Symlink, l, b""),
            Ruw::Hard(n, l) => (n, tar::EntryType::Link, l, b""),
            Ruw::Map(n) => (n, tar::EntryType::Directory, "", b""),
        };
        {
            let o = h.as_old_mut();
            o.name[..naam.len()].copy_from_slice(naam.as_bytes());
            o.linkname[..link.len()].copy_from_slice(link.as_bytes());
        }
        h.set_entry_type(soort);
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_mtime(1_600_000_000);
        h.set_cksum();
        b.append(&h, data).unwrap();
    }
    b.into_inner().unwrap()
}

fn plan_json() -> Vec<u8> {
    serde_json::to_vec(&Plan::new(apparaat(), &[])).unwrap()
}

fn manifest_json() -> Vec<u8> {
    serde_json::to_vec(&manifest(&[])).unwrap()
}

/// Pakt uit in `t/wortel` en geeft het resultaat. `t/buiten` is de plek die nooit geraakt mag worden.
fn probeer(t: &Path, delen: &[Ruw]) -> anyhow::Result<Uitgepakt> {
    let plan = plan_json();
    let man = manifest_json();
    let mut alles = vec![Ruw::Bestand("plan.json", &plan)];
    for d in delen {
        alles.push(match d {
            Ruw::Bestand(a, b) => Ruw::Bestand(a, b),
            Ruw::Koppeling(a, b) => Ruw::Koppeling(a, b),
            Ruw::Hard(a, b) => Ruw::Hard(a, b),
            Ruw::Map(a) => Ruw::Map(a),
        });
    }
    alles.push(Ruw::Bestand("manifest.json", &man));
    let data = ruwe_tar(&alles);
    fs::create_dir_all(t.join("wortel")).unwrap();
    pak_uit(&data[..], &t.join("wortel"), &UitpakOpties::default())
}

fn niets_buiten(t: &Path) {
    let buiten: Vec<_> = fs::read_dir(t).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(buiten.iter().all(|n| n == "wortel"), "er staat iets buiten de wortel: {buiten:?}");
}

#[test]
fn aanval_punt_punt() {
    let t = tempfile::tempdir().unwrap();
    assert!(probeer(t.path(), &[Ruw::Bestand("../buiten.txt", b"x")]).is_err());
    assert!(probeer(t.path(), &[Ruw::Bestand("onderdelen/a/../../../buiten.txt", b"x")]).is_err());
    assert!(probeer(t.path(), &[Ruw::Map("onderdelen/../../buitenmap")]).is_err());
    niets_buiten(t.path());
}

#[test]
fn aanval_absoluut_pad() {
    let t = tempfile::tempdir().unwrap();
    let abs = format!("{}/buiten.txt", t.path().display());
    assert!(abs.len() < 100);
    assert!(probeer(t.path(), &[Ruw::Bestand(&abs, b"x")]).is_err());
    niets_buiten(t.path());
}

#[test]
fn aanval_pad_buiten_onderdelen() {
    let t = tempfile::tempdir().unwrap();
    assert!(probeer(t.path(), &[Ruw::Bestand("anders/x.txt", b"x")]).is_err());
    assert!(probeer(t.path(), &[Ruw::Bestand("los.txt", b"x")]).is_err());
}

#[test]
#[cfg(unix)]
fn aanval_koppeling_naar_buiten() {
    let t = tempfile::tempdir().unwrap();
    let u = probeer(
        t.path(),
        &[
            Ruw::Koppeling("onderdelen/a/omhoog", "../../../buiten"),
            Ruw::Koppeling("onderdelen/a/abs", "/etc"),
        ],
    )
    .unwrap();
    assert_eq!(u.overgeslagen.len(), 2, "{:?}", u.overgeslagen);
    assert!(t.path().join("wortel/onderdelen/a/omhoog").symlink_metadata().is_err());
    assert!(t.path().join("wortel/onderdelen/a/abs").symlink_metadata().is_err());
    niets_buiten(t.path());
}

#[test]
#[cfg(unix)]
fn aanval_schrijven_via_koppeling() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("buiten")).unwrap();
    // Koppeling binnen de map, daarna een bestand erdoorheen: geweigerd.
    let r = probeer(
        t.path(),
        &[Ruw::Koppeling("onderdelen/a/l", "../b"), Ruw::Map("onderdelen/b"), Ruw::Bestand("onderdelen/a/l/x.txt", b"x")],
    );
    assert!(r.is_err());
    // Een vooraf geplante koppeling met de tijdelijke naam wordt niet gevolgd.
    let t2 = tempfile::tempdir().unwrap();
    let u = probeer(
        t2.path(),
        &[
            Ruw::Koppeling("onderdelen/a/x.txt.verhuisdeel", "y.txt"),
            Ruw::Bestand("onderdelen/a/y.txt", b"blijf"),
            Ruw::Bestand("onderdelen/a/x.txt", b"nieuw"),
        ],
    )
    .unwrap();
    assert!(u.overgeslagen.is_empty());
    assert_eq!(fs::read_to_string(t2.path().join("wortel/onderdelen/a/y.txt")).unwrap(), "blijf");
    assert_eq!(fs::read_to_string(t2.path().join("wortel/onderdelen/a/x.txt")).unwrap(), "nieuw");
}

#[test]
#[cfg(unix)]
fn aanval_koppelingketen() {
    // "punt" wijst naar "." en "ontsnap" naar "punt/../../..": op papier binnen, echt erbuiten.
    let t = tempfile::tempdir().unwrap();
    let u = probeer(
        t.path(),
        &[Ruw::Koppeling("onderdelen/a/punt", "."), Ruw::Koppeling("onderdelen/a/ontsnap", "punt/../../..")],
    )
    .unwrap();
    assert!(u.overgeslagen.iter().any(|s| s.ends_with("ontsnap")), "{:?}", u.overgeslagen);
    assert!(t.path().join("wortel/onderdelen/a/ontsnap").symlink_metadata().is_err());
    // Map-kop op een koppeling: geweigerd.
    let t2 = tempfile::tempdir().unwrap();
    assert!(probeer(t2.path(), &[Ruw::Koppeling("onderdelen/a/k", "."), Ruw::Map("onderdelen/a/k")]).is_err());
}

#[test]
fn aanval_harde_koppeling() {
    let t = tempfile::tempdir().unwrap();
    fs::write(t.path().join("geheim.txt"), "geheim").unwrap();
    let u = probeer(
        t.path(),
        &[
            Ruw::Hard("onderdelen/a/h1", "../geheim.txt"),
            Ruw::Hard("onderdelen/a/h2", "/etc/passwd"),
            Ruw::Bestand("onderdelen/a/echt.txt", b"echt"),
            Ruw::Hard("onderdelen/a/h3", "onderdelen/a/echt.txt"),
        ],
    )
    .unwrap();
    assert_eq!(u.overgeslagen.len(), 2, "{:?}", u.overgeslagen);
    let w = t.path().join("wortel/onderdelen/a");
    assert!(!w.join("h1").exists() && !w.join("h2").exists());
    assert_eq!(fs::read_to_string(w.join("h3")).unwrap(), "echt");
}

#[test]
fn halve_bestanden_tellen_niet_als_compleet() {
    let t = tempfile::tempdir().unwrap();
    let m = t.path().join("onderdelen/a");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("heel.txt"), "1234").unwrap();
    fs::write(m.join("half.txt.verhuisdeel"), "12").unwrap();
    let c = compleet_in(t.path());
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].pad, "onderdelen/a/heel.txt");
    assert!(!m.join("half.txt.verhuisdeel").exists());
}
