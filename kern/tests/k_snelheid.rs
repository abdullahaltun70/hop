mod k_gemeen;

use k_gemeen::*;
use std::fs;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::werk::{self, DirectOntvangst, DirectOpties, Klus};

/// 2 GB direct over 127.0.0.1. Alleen op verzoek en in release:
/// `cargo test --release -p verhuis-kern --test k_snelheid -- --ignored --nocapture`.
/// Geheugen meten: draai het testprogramma onder `/usr/bin/time -l`.
#[test]
#[ignore]
fn twee_gb_direct() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("oud/Proef");
    fs::create_dir_all(bron.join("klein")).unwrap();
    // 60 bestanden van 32 MiB plus 4000 kleine van 16 KiB: ongeveer 2,08 GB.
    let mut blok = vec![0u8; 32 << 20];
    let mut x: u64 = 0x9E3779B97F4A7C15;
    for b in blok.chunks_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        b.copy_from_slice(&x.to_le_bytes()[..b.len()]);
    }
    for i in 0..60u32 {
        blok[..4].copy_from_slice(&i.to_le_bytes());
        fs::File::create(bron.join(format!("groot-{i}.bin"))).unwrap().write_all(&blok).unwrap();
    }
    for i in 0..4000u32 {
        let k = &mut blok[(i as usize * 16384) % (16 << 20)..][..16384];
        k[..4].copy_from_slice(&i.to_le_bytes());
        fs::write(bron.join("klein").join(format!("klein-{i}.bin")), &*k).unwrap();
    }
    let totaal: u64 = walkdir::WalkDir::new(&bron).into_iter().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();

    let omg = omgeving(&t.path().join("oud"));
    let v: Vec<Box<dyn Verzamelaar>> = vec![Box::new(NepVerzamelaar)];
    let scan = werk::scan(&v, &omg, &Klus::stil());
    let keuze = vec!["bestanden:proef".to_string()];
    let o = Arc::new(DirectOntvangst::start(&apparaat("Nieuw", t.path()), &t.path().join("ontvangen"), false).unwrap());
    let adres = format!("127.0.0.1:{}", o.poort());
    let code = o.code();
    let o2 = o.clone();
    let ontvanger = std::thread::spawn(move || o2.wacht(&Klus::stil(), &|_| {}));
    let begin = Instant::now();
    werk::verstuur_direct(&adres, &code, &scan, &keuze, &v, &omg, &Klus::stil(), &DirectOpties::default()).unwrap();
    let sessie = ontvanger.join().unwrap().unwrap();
    let s = begin.elapsed().as_secs_f64();
    let mbs = totaal as f64 / s / 1e6;
    println!("SNELHEID: {:.2} GB in {:.2} s = {:.0} MB/s", totaal as f64 / 1e9, s, mbs);
    let doel = t.path().join("ontvangen").join(sessie).join("onderdelen/bestanden_proef/inhoud");
    let ontvangen: u64 = walkdir::WalkDir::new(&doel).into_iter().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
    assert_eq!(ontvangen, totaal);
    assert_eq!(fs::read(doel.join("groot-59.bin")).unwrap(), fs::read(bron.join("groot-59.bin")).unwrap());
    assert!(mbs >= 200.0, "te traag: {mbs:.0} MB/s");
}
