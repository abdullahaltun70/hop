//! Stroom C: laden en opzoeken moeten snel zijn. Eigen testbestand, zodat de eerste
//! aanroep hier echt het uitpakken en indexeren meet.
//!
//! De grens van 200 ms geldt voor een release-bouw:
//! `cargo test --release -p verhuis-kern --test c_laadtijd -- --nocapture`

use std::time::Instant;
use verhuis_kern::catalogus::{zoek_mac, zoek_windows};

#[test]
fn laden_onder_200_ms_en_opzoeken_in_microseconden() {
    let t = Instant::now();
    let eerste = zoek_mac(Some("com.tinyspeck.slackmacgap"), "Slack.app");
    let laden = t.elapsed();
    assert!(eerste.is_some());

    let n = 10_000u32;
    let t = Instant::now();
    for _ in 0..n {
        std::hint::black_box(zoek_mac(Some("com.google.Chrome"), "Google Chrome.app"));
        std::hint::black_box(zoek_windows(None, "Mozilla Firefox (x64 nl)"));
    }
    let per = t.elapsed() / (2 * n);
    println!("laden {laden:?}, opzoeken {per:?} per keer");
    if !cfg!(debug_assertions) {
        assert!(laden.as_millis() < 200, "laden duurde {laden:?}");
        assert!(per.as_micros() < 50, "opzoeken duurde {per:?}");
    }
}
