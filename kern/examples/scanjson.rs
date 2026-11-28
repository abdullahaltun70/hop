//! Echte scan als json zoals het scherm hem krijgt (alleen lezen). Bevat gegevens van
//! dit apparaat: schrijf hem naar een bestand buiten git (`app/.proef-echt.json`).
use verhuis_kern::{platform, uitvoer::Echt, werk};
fn main() {
    let omg = werk::omgeving(&werk::apparaat(&Echt));
    let s = werk::scan(&platform::verzamelaars(), &omg, &werk::Klus::stil());
    println!("{}", s.voor_scherm());
}
