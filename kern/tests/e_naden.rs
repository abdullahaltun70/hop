//! Naadfouten die de eindproef (`.github/workflows/e2e.yml`) op verse runners vond.
//! Elke test hoort bij een reparatie; zie `verslag/e2e.md`.

use std::fs;
use verhuis_kern::platform::apps::installeer_mac::{container_van, Container};

/// Een schijfkopie met bzip2-blokken (UDBZ, zoals KeePassXC 2.8.0) begint met "BZh".
/// Dat werd als tar herkend; `tar` weigerde hem en de installatie mislukte.
#[test]
fn schijfkopie_met_bzip2_is_een_dmg() {
    let t = tempfile::tempdir().unwrap();
    let p = t.path().join("KeePassXC-2.8.0-1-arm64.dmg");
    let mut d = b"BZh11AY&SY".to_vec();
    d.resize(4096, 7);
    let mut koly = b"koly".to_vec();
    koly.resize(512, 0);
    d.extend(koly);
    fs::write(&p, &d).unwrap();
    assert_eq!(container_van(&p), Container::Dmg);
    // Ook zonder .dmg in de naam (adressen zeggen vaak niets).
    let q = t.path().join("download");
    fs::write(&q, &d).unwrap();
    assert_eq!(container_van(&q), Container::Dmg);
    // Een echt tar.bz2-bestand blijft tar.
    let r = t.path().join("iets.tar.bz2");
    fs::write(&r, b"BZh91AY&SY rest van de stroom").unwrap();
    assert_eq!(container_van(&r), Container::Tar);
}
