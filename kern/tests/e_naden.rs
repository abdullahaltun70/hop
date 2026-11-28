//! Naadfouten die de eindproef (`.github/workflows/e2e.yml`) op verse runners vond.
//! Elke test hoort bij een reparatie; zie `verslag/e2e.md`.

mod b_gemeen;

use std::fs;
use std::sync::Arc;
use verhuis_kern::model::Os;
use verhuis_kern::platform::apps::installeer_mac::{container_van, Container};
use verhuis_kern::platform::browsers::safari::SafariVerzamelaar;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::uitvoer::Opname;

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

/// Op een Mac waar Safari nooit gebruikt is, bestaat `~/Library/Safari` wel maar staat er
/// niets in. Safari stond dan in het overzicht en mislukte bij het inpakken met
/// "geef Hop Volledige schijftoegang", terwijl er gewoon niets mee te nemen was.
#[test]
fn safari_zonder_gegevens_staat_niet_in_het_overzicht() {
    let t = tempfile::tempdir().unwrap();
    fs::create_dir_all(t.path().join("Library/Safari")).unwrap();
    fs::create_dir_all(t.path().join("Library/Containers/com.apple.Safari/Data/Library")).unwrap();
    let omg = b_gemeen::omgeving(Os::Mac, t.path(), Arc::new(Opname::default()));
    assert!(SafariVerzamelaar.scan(&omg).unwrap().is_empty());
    // Met één bestand wel.
    fs::write(t.path().join("Library/Safari/History.db"), b"x").unwrap();
    assert_eq!(SafariVerzamelaar.scan(&omg).unwrap().len(), 1);
}
