//! Cask-gegevens lezen: varianten per macOS-versie en processor, controlegetal,
//! pkg en voorwaarden. Met echte voorbeelden van formulae.brew.sh (28-11-2026).

use serde_json::Value;
use verhuis_kern::platform::apps::installeer_mac::{container_van, kies_variant, platformsleutel, Container};
use verhuis_kern::platform::apps::mac::{archs_uit_kop, groepen_uit_rechten, lees_mdls};

fn laad(naam: &str) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/a_data").join(format!("{naam}.json"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

#[test]
fn platformsleutels() {
    assert_eq!(platformsleutel("27.2", "aarch64"), "arm64_golden_gate");
    assert_eq!(platformsleutel("27.2", "x86_64"), "golden_gate");
    assert_eq!(platformsleutel("28.0", "aarch64"), "arm64_golden_gate");
    assert_eq!(platformsleutel("26.1", "aarch64"), "arm64_tahoe");
    assert_eq!(platformsleutel("15.7.1", "x86_64"), "sequoia");
}

#[test]
fn vscode_per_processor() {
    let v = laad("visual-studio-code");
    let arm = kies_variant(&v, "27.2", "aarch64").unwrap();
    assert!(arm.url.contains("darwin-arm64"), "{}", arm.url);
    let intel = kies_variant(&v, "27.2", "x86_64").unwrap();
    assert!(intel.url.ends_with("/darwin/stable"), "{}", intel.url);
    assert_ne!(arm.sha256, intel.sha256);
    assert_eq!(arm.apps, vec![("Visual Studio Code.app".to_string(), "Visual Studio Code.app".to_string())]);
    assert_eq!(arm.sha256.as_ref().map(|s| s.len()), Some(64));
}

#[test]
fn itsycal_per_macos_versie() {
    let v = laad("itsycal");
    assert_eq!(kies_variant(&v, "27.2", "aarch64").unwrap().versie, "0.29.0");
    assert_eq!(kies_variant(&v, "26.3", "aarch64").unwrap().versie, "0.15.15");
    assert!(kies_variant(&v, "10.15", "x86_64").is_err(), "catalina staat niet in supported_platforms");
}

#[test]
fn zoom_is_pkg_en_chrome_zonder_controlegetal() {
    let z = kies_variant(&laad("zoom"), "27.2", "aarch64").unwrap();
    assert_eq!(z.pkgs, vec!["zoomusInstallerFull.pkg"]);
    assert!(z.apps.is_empty());
    let c = kies_variant(&laad("google-chrome"), "27.2", "aarch64").unwrap();
    assert_eq!(c.sha256, None);
    let fout = kies_variant(&laad("google-chrome"), "12.7", "x86_64").unwrap_err();
    assert!(fout.nl.contains("macOS 13"), "{}", fout.nl);
}

#[test]
fn alleen_intel_draait_via_rosetta() {
    let mut v = laad("itsycal");
    v["depends_on"] = serde_json::json!({"arch": [{"type": "intel", "bits": 64}]});
    assert!(kies_variant(&v, "27.2", "aarch64").unwrap().rosetta);
    v["depends_on"] = serde_json::json!({"arch": [{"type": "arm", "bits": 64}]});
    assert!(kies_variant(&v, "27.2", "x86_64").is_err());
}

#[test]
fn kleine_lezers() {
    let mut fat = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 2];
    for cpu in [0x0100_0007u32, 0x0100_000C] {
        fat.extend(cpu.to_be_bytes());
        fat.extend([0u8; 16]);
    }
    assert_eq!(archs_uit_kop(&fat), vec!["x86_64", "arm64"]);
    assert_eq!(lees_mdls("kMDItemAppStoreAdamID = 409201541\nkMDItemLogicalSize    = 686227769\n"), (Some(409201541), Some(686227769)));
    assert_eq!(lees_mdls("kMDItemAppStoreAdamID = (null)\nkMDItemLogicalSize = (null)\n"), (None, None));
    let xml = b"Executable=/x\n<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>com.apple.security.application-groups</key><array><string>UBF8T346G9.Office</string></array></dict></plist>";
    assert_eq!(groepen_uit_rechten(xml), vec!["UBF8T346G9.Office"]);
    let d = tempfile::tempdir().unwrap();
    let zip = d.path().join("a");
    std::fs::write(&zip, b"PK\x03\x04....").unwrap();
    assert_eq!(container_van(&zip), Container::Zip);
}
