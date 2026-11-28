//! Tijd per verzamelaar bij een echte scan (alleen lezen).
use verhuis_kern::{platform, uitvoer::Echt, werk};
fn main() {
    let omg = werk::omgeving(&werk::apparaat(&Echt));
    for v in platform::verzamelaars() {
        let t = std::time::Instant::now();
        let n = v.scan(&omg).map(|l| l.len()).unwrap_or(0);
        println!("{:<12} {:>4} onderdelen {:?}", v.naam(), n, t.elapsed());
    }
}
