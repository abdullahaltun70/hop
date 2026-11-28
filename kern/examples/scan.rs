//! Echte scan van dit apparaat, alleen lezen: `cargo run -p verhuis-kern --example scan`.
use verhuis_kern::{platform, uitvoer::Echt, werk};
fn main() {
    let a = werk::apparaat(&Echt);
    println!("{} {} {} {}", a.naam, a.os_versie, a.arch, a.thuis.display());
    let omg = werk::omgeving(&a);
    let t = std::time::Instant::now();
    let s = werk::scan(&platform::verzamelaars(), &omg, &werk::Klus::stil());
    println!("{} onderdelen in {:?}", s.onderdelen.len(), t.elapsed());
    for (n, r) in &s.mislukt { println!("MISLUKT {n}: {}", r.nl); }
    let mut per: std::collections::BTreeMap<String, (u32, u64)> = Default::default();
    for o in &s.onderdelen { let e = per.entry(format!("{:?}", o.soort)).or_default(); e.0 += 1; e.1 += o.grootte; }
    for (k, (n, g)) in per { println!("{k}: {n} onderdelen, {} MB", g / 1_000_000); }
    for o in s.onderdelen.iter().filter(|o| !o.id.starts_with("app:") && !o.id.starts_with("appdata:")) {
        println!("  {} | {} | aan={} | {} MB | vraagt {:?}", o.id, o.naam.nl, o.standaard_aan, o.grootte / 1_000_000, o.vraagt);
    }
}
