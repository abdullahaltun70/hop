//! Rondgangstests van persoonlijke mappen, met nagemaakte thuismappen. Cloudbestanden
//! herkennen we met een eigen `Wolk` (de echte vlag kun je als gebruiker niet zetten); die
//! houdt bij naar welke paden gevraagd is, zodat we zien dat er niet in een cloudmap gekeken wordt.

mod s_hulp;

use s_hulp::*;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status};
use verhuis_kern::platform::systeem::bestanden::BestandenVerzamelaar;
use verhuis_kern::platform::systeem::wolk::Wolk;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::uitvoer::Opname;

#[derive(Default)]
struct NepWolk {
    gevraagd: Mutex<Vec<PathBuf>>,
}

impl Wolk for NepWolk {
    fn alleen_in_wolk(&self, pad: &Path, _meta: &Metadata) -> bool {
        self.gevraagd.lock().unwrap().push(pad.to_path_buf());
        pad.file_name().is_some_and(|n| n.to_string_lossy().contains("WOLK"))
    }
}

fn verzamelaar() -> (BestandenVerzamelaar, Arc<NepWolk>) {
    let w = Arc::new(NepWolk::default());
    (BestandenVerzamelaar::met_wolk(w.clone()), w)
}

#[test]
fn documenten_mac_naar_mac_zonder_cloudbestanden() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join("Documents/brief.txt"), "brief");
    schrijf(&bron.join("Documents/werk/plan.md"), "plan");
    schrijf(&bron.join("Documents/.DS_Store"), "ruis");
    schrijf(&bron.join("Documents/foto WOLK.heic"), "zou gedownload worden");
    schrijf(&bron.join("Documents/map WOLK/binnen.txt"), "nooit bekijken");
    schrijf(&bron.join("Library/Preferences/x.plist"), "nooit");
    schrijf(&bron.join(".verborgen/x"), "nooit");
    schrijf(&bron.join("Library/Mobile Documents/com~apple~CloudDocs/a.txt"), "icloud");
    let (v, wolk) = verzamelaar();
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let lijst = v.scan(&omg).unwrap();
    let ids: Vec<&str> = lijst.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, vec!["bestanden:Documents", "bestanden:icloud-drive"], "geen Library, geen verborgen mappen");
    let o = &lijst[0];
    assert_eq!(o.naam.nl, "Documenten");
    assert_eq!(o.aantal, Some(2));
    assert!(o.uitleg.as_ref().unwrap().nl.contains("2 alleen in iCloud"), "{:?}", o.uitleg);
    assert!(matches!(lijst[1].naar_mac, Dekking::Niet(_)));
    assert!(!wolk.gevraagd.lock().unwrap().iter().any(|p| p.ends_with("binnen.txt")), "in een cloudmap wordt niet gekeken");

    wolk.gevraagd.lock().unwrap().clear();
    let (inh, map) = inpak(&v, o, &omg, &t.path().join("staging"));
    assert_eq!(inh.code, "bestanden.map");
    assert_eq!(inh.meta["wolk"], 2);
    assert!(map.join("inhoud/werk/plan.md").is_file());
    assert!(!map.join("inhoud/foto WOLK.heic").exists());
    assert!(!map.join("inhoud/map WOLK").exists());
    assert!(!map.join("inhoud/.DS_Store").exists());
    assert!(!wolk.gevraagd.lock().unwrap().iter().any(|p| p.ends_with("binnen.txt")));

    // Doel heeft al een brief.txt met andere inhoud: die gaat naar de terugzetmap.
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Opname::default()));
    schrijf(&h.thuis.join("Documents/brief.txt"), "nieuwe mac");
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt);
    assert_eq!(u.regels[0].nl, "2 bestanden neergezet");
    assert!(u.regels.iter().any(|r| r.nl.contains("alleen in iCloud")));
    assert_eq!(fs::read_to_string(h.thuis.join("Documents/brief.txt")).unwrap(), "brief");
    let fouten = terugdraaien(&t.path().join("terug"), &Opname::default()).unwrap();
    assert!(fouten.is_empty());
    assert_eq!(fs::read_to_string(h.thuis.join("Documents/brief.txt")).unwrap(), "nieuwe mac");
    assert!(!h.thuis.join("Documents/werk").exists());
}

// Namen met ":" of "CON" kunnen op Windows niet eens bestaan; de bron is hier een Mac.
#[cfg(unix)]
#[test]
fn films_naar_videos_met_veilige_namen() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join("Movies/vakantie: deel 1.mov"), "film");
    schrijf(&bron.join("Movies/CON.txt"), "x");
    let (v, _) = verzamelaar();
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&v, &omg, "bestanden:Movies");
    let (inh, map) = inpak(&v, &o, &omg, &t.path().join("staging"));
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Opname::default()));
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert!(h.thuis.join("Videos/vakantie_ deel 1.mov").is_file());
    assert!(h.thuis.join("Videos/_CON.txt").is_file());
    assert!(!h.thuis.join("Movies").exists());
    assert!(u.regels.iter().any(|r| r.nl.contains("2 namen aangepast")), "{:?}", u.regels);
}

#[test]
fn windows_naar_windows_zonder_onedrive_en_appdata() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join("Documents/a.docx"), "a");
    schrijf(&bron.join("Videos/b.mp4"), "b");
    schrijf(&bron.join("AppData/Roaming/x"), "nooit");
    schrijf(&bron.join("OneDrive/c.txt"), "cloud");
    schrijf(&bron.join("Dropbox/d.txt"), "d");
    schrijf(&bron.join("Links/e.lnk"), "e");
    let (v, wolk) = verzamelaar();
    let omg = omgeving(Os::Windows, &bron, Arc::new(Opname::default()));
    let lijst = v.scan(&omg).unwrap();
    let ids: Vec<&str> = lijst.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, vec!["bestanden:Documents", "bestanden:Dropbox", "bestanden:Videos", "bestanden:OneDrive"]);
    let od = lijst.iter().find(|o| o.id == "bestanden:OneDrive").unwrap();
    assert!(!od.standaard_aan && matches!(od.naar_windows, Dekking::Niet(_)));
    assert!(!lijst.iter().find(|o| o.id == "bestanden:Dropbox").unwrap().standaard_aan);
    assert!(!wolk.gevraagd.lock().unwrap().iter().any(|p| p.starts_with(bron.join("OneDrive"))), "OneDrive wordt niet eens geteld");

    let o = lijst.iter().find(|o| o.id == "bestanden:Videos").unwrap();
    let (inh, map) = inpak(&v, o, &omg, &t.path().join("staging"));
    let mut h = herstel(Os::Windows, Os::Windows, t.path(), Arc::new(Opname::default()));
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert!(h.thuis.join("Videos/b.mp4").is_file());

    // Naar een Mac wordt Video's Films.
    let (inh, map) = inpak(&v, o, &omg, &t.path().join("staging2"));
    let t2 = tempfile::tempdir().unwrap();
    let mut hm = herstel(Os::Windows, Os::Mac, t2.path(), Arc::new(Opname::default()));
    hersteller(&inh.code).neerzetten(&inh, &map, &mut hm).unwrap();
    assert!(hm.thuis.join("Movies/b.mp4").is_file());

    // OneDrive zelf: overgeslagen met uitleg.
    let (inh, map) = inpak(&v, od, &omg, &t.path().join("staging3"));
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Overgeslagen);
    assert!(u.regels[0].nl.contains("cloud"));
}

#[test]
fn fotobibliotheek_naast_bestaande_en_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    let lib = bron.join("Pictures/Photos Library.photoslibrary");
    schrijf(&lib.join("database/Photos.sqlite"), "db");
    schrijf(&lib.join("originals/A/IMG_1.heic"), "foto");
    schrijf(&bron.join("Pictures/los.jpg"), "los");
    let (v, _) = verzamelaar();
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let lijst = v.scan(&omg).unwrap();
    let pics = lijst.iter().find(|o| o.id == "bestanden:Pictures").unwrap();
    assert_eq!(pics.aantal, Some(1), "de bibliotheek telt niet mee bij Afbeeldingen");
    let fb = lijst.iter().find(|o| o.id == "bestanden:fotobibliotheek").unwrap();
    assert!(matches!(fb.naar_windows, Dekking::Deels(_)));
    assert_eq!(fb.sluit_eerst, vec!["Photos".to_string()]);

    let (inh, map) = inpak(&v, pics, &omg, &t.path().join("s1"));
    assert!(!map.join("inhoud/Photos Library.photoslibrary").exists());
    assert!(map.join("inhoud/los.jpg").is_file());

    let (inh_f, map_f) = inpak(&v, fb, &omg, &t.path().join("s2"));
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Opname::default()));
    schrijf(&h.thuis.join("Pictures/Photos Library.photoslibrary/database/Photos.sqlite"), "nieuwe mac");
    let u = hersteller(&inh_f.code).neerzetten(&inh_f, &map_f, &mut h).unwrap();
    assert_eq!(fs::read_to_string(h.thuis.join("Pictures/Photos Library.photoslibrary/database/Photos.sqlite")).unwrap(), "nieuwe mac", "nooit samenvoegen");
    assert!(h.thuis.join("Pictures/Photos Library (van Oude computer).photoslibrary/originals/A/IMG_1.heic").is_file());
    assert_eq!(u.handmatig.len(), 1);
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();

    let (inh_f, map_f) = inpak(&v, fb, &omg, &t.path().join("s3"));
    let t2 = tempfile::tempdir().unwrap();
    let mut hw = herstel(Os::Mac, Os::Windows, t2.path(), Arc::new(Opname::default()));
    let u = hersteller(&inh_f.code).neerzetten(&inh_f, &map_f, &mut hw).unwrap();
    assert_eq!(u.status, Status::Deels);
    assert!(hw.thuis.join("Pictures/Apple Foto's/A/IMG_1.heic").is_file());
    assert!(!hw.thuis.join("Pictures/Apple Foto's/database").exists());
}
