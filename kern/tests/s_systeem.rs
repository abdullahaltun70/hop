//! Rondgangstests van de systeeminstellingen: scannen, inpakken, neerzetten en terugdraaien,
//! Mac naar Mac, Windows naar Windows en kruislings. Niets raakt het echte systeem: alle
//! opdrachten gaan naar een `Opname`.

mod s_hulp;

use s_hulp::*;
use std::fs;
use std::sync::Arc;
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status};
use verhuis_kern::platform::systeem::instellingen::SysteemVerzamelaar;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::uitvoer::Opname;

fn tegel(url: &str) -> String {
    format!("<dict><key>tile-data</key><dict><key>file-data</key><dict><key>_CFURLString</key><string>{url}</string><key>_CFURLStringType</key><integer>15</integer></dict><key>book</key><data>AAAA</data></dict><key>tile-type</key><string>file-tile</string></dict>")
}

fn dock_plist() -> String {
    plist(&format!(
        "<dict><key>persistent-apps</key><array>{}{}{}</array><key>persistent-others</key><array>{}</array><key>tilesize</key><integer>48</integer><key>recent-apps</key><array/></dict>",
        tegel("file:///Applications/Slack.app/"),
        tegel("file:///Applications/Spook%20App.app/"),
        tegel("file:///System/Applications/Mail.app/"),
        tegel("file:///Users/oud/Downloads/"),
    ))
}

// De Dock wordt alleen op een Mac neergezet; het verwachte pad is een Mac-pad.
#[cfg(unix)]
#[test]
fn dock_mac_naar_mac_herschrijft_en_draait_terug() {
    let t = tempfile::tempdir().unwrap();
    let bron_thuis = t.path().join("bron");
    fs::create_dir_all(&bron_thuis).unwrap();
    let bron_uit = Arc::new(Opname::default());
    bron_uit.antwoord("defaults export com.apple.dock -", &dock_plist());
    let omg = omgeving(Os::Mac, &bron_thuis, bron_uit.clone());

    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:dock");
    assert_eq!(o.uitleg.as_ref().unwrap().nl, "3 programma's · 3 instellingen");
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    assert_eq!(inh.code, "systeem.mac");

    // Doel: Slack staat er, "Spook App" niet; de Dock had al tilesize 30 en show-recents.
    let doel_uit = Arc::new(Opname::default());
    doel_uit.antwoord("defaults export com.apple.dock -", &plist("<dict><key>tilesize</key><integer>30</integer><key>show-recents</key><false/></dict>"));
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel_uit.clone());
    fs::create_dir_all(t.path().join("apps/Slack.app")).unwrap();
    fs::create_dir_all(h.thuis.join("Downloads")).unwrap();
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(u.regels.iter().any(|r| r.nl.contains("Spook App")), "{:?}", u.regels);

    let regels = doel_uit.regels();
    let apps = regels.iter().find(|r| r.starts_with("defaults write com.apple.dock persistent-apps")).expect("persistent-apps geschreven");
    let slack = format!("file://{}/Slack.app/", t.path().join("apps").to_string_lossy().replace(' ', "%20"));
    assert!(apps.contains(&slack), "{apps}");
    assert!(apps.contains("file:///System/Applications/Mail.app/"));
    assert!(!apps.contains("Spook"));
    assert!(!apps.contains("<key>book</key>"), "oude bladwijzer moet weg");
    let others = regels.iter().find(|r| r.starts_with("defaults write com.apple.dock persistent-others")).unwrap();
    assert!(others.contains(&format!("{}/Downloads/", h.thuis.to_string_lossy())), "{others}");
    assert!(regels.contains(&"defaults write com.apple.dock tilesize <integer>48</integer>".to_string()));
    assert!(regels.contains(&"defaults delete com.apple.dock show-recents".to_string()), "ontbreekt op de bron, dus weg op het doel");
    assert!(!regels.iter().any(|r| r.contains("recent-apps")));
    assert_eq!(h.na_opdrachten(), vec![vec!["killall".to_string(), "Dock".to_string()]]);

    let teg = tegen(&h);
    assert!(teg.contains(&"defaults write com.apple.dock tilesize <integer>30</integer>".to_string()), "{teg:?}");
    assert!(teg.contains(&"defaults delete com.apple.dock persistent-apps".to_string()));
    assert!(teg.contains(&"defaults write com.apple.dock show-recents <false/>".to_string()));

    let terug_uit = Opname::default();
    let fouten = terugdraaien(&t.path().join("terug"), &terug_uit).unwrap();
    assert!(fouten.is_empty());
    assert!(terug_uit.regels().contains(&"defaults write com.apple.dock tilesize <integer>30</integer>".to_string()));
}

#[test]
fn finder_herschrijft_thuismap() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord("defaults export com.apple.finder -", &plist("<dict><key>NewWindowTargetPath</key><string>file:///Users/oud/Documents/</string><key>ShowPathbar</key><true/></dict>"));
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:finder");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    let verwacht = format!("defaults write com.apple.finder NewWindowTargetPath <string>file://{}/Documents/</string>", h.thuis.to_string_lossy());
    assert!(doel.regels().contains(&verwacht), "{:?}", doel.regels());
    assert!(h.na_opdrachten().contains(&vec!["killall".to_string(), "Finder".to_string()]));
}

#[test]
fn trackpad_gebruikt_currenthost() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord("defaults -currentHost export NSGlobalDomain -", &plist("<dict><key>com.apple.mouse.tapBehavior</key><integer>1</integer></dict>"));
    uit.antwoord("defaults export com.apple.AppleMultitouchTrackpad -", &plist("<dict><key>Clicking</key><true/></dict>"));
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:trackpad");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    let r = doel.regels();
    assert!(r.contains(&"defaults -currentHost write NSGlobalDomain com.apple.mouse.tapBehavior <integer>1</integer>".to_string()), "{r:?}");
    assert!(r.contains(&"defaults write com.apple.AppleMultitouchTrackpad Clicking <true/>".to_string()));
    assert!(tegen(&h).contains(&"defaults -currentHost delete NSGlobalDomain com.apple.mouse.tapBehavior".to_string()));
}

type Waarden<'a> = &'a [(&'a str, &'a str, &'a str)];

fn win_json(sleutels: &[(&str, Waarden)]) -> String {
    let mut o = serde_json::Map::new();
    for (k, w) in sleutels {
        let v: Vec<serde_json::Value> = w.iter().map(|(n, t, v)| serde_json::json!({"n": n, "t": t, "v": v})).collect();
        o.insert(k.to_string(), serde_json::Value::Array(v));
    }
    serde_json::Value::Object(o).to_string()
}

const ADV: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";

#[test]
fn taakbalk_windows_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord("powershell", &win_json(&[(ADV, &[("TaskbarAl", "DWord", "0"), ("HideFileExt", "DWord", "0"), ("Iets", "DWord", "5")])]));
    let omg = omgeving(Os::Windows, &bron, uit);
    let lijst = SysteemVerzamelaar.scan(&omg).unwrap();
    let ids: Vec<&str> = lijst.iter().map(|o| o.id.as_str()).collect();
    assert!(ids.contains(&"systeem:taakbalk") && ids.contains(&"systeem:verkenner"), "{ids:?}");
    let o = lijst.iter().find(|o| o.id == "systeem:taakbalk").unwrap();
    assert!(matches!(o.naar_mac, Dekking::Niet(_)));
    let (inh, map) = inpak(&SysteemVerzamelaar, o, &omg, &t.path().join("staging"));
    assert_eq!(inh.code, "systeem.win");

    // Doel had TaskbarAl = 1 (midden).
    let doel = Arc::new(Opname::default());
    doel.antwoord("powershell", &win_json(&[(ADV, &[("TaskbarAl", "DWord", "1")])]));
    let mut h = herstel(Os::Windows, Os::Windows, t.path(), doel.clone());
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt);
    let r = doel.regels();
    assert!(r.contains(&format!("reg add {ADV} /v TaskbarAl /t REG_DWORD /d 0 /f")), "{r:?}");
    assert!(!r.iter().any(|x| x.contains("HideFileExt")), "hoort bij verkenner, niet bij taakbalk");
    assert!(!r.iter().any(|x| x.contains("Iets")));
    assert_eq!(tegen(&h), vec![format!("reg add {ADV} /v TaskbarAl /t REG_DWORD /d 1 /f")]);
    assert_eq!(h.na_opdrachten().len(), 1);
}

#[test]
fn uiterlijk_mac_naar_windows_en_terug() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord(
        "defaults export NSGlobalDomain -",
        &plist("<dict><key>AppleInterfaceStyle</key><string>Dark</string><key>KeyRepeat</key><integer>2</integer><key>InitialKeyRepeat</key><integer>15</integer><key>AppleICUForce24HourTime</key><true/><key>com.apple.swipescrolldirection</key><false/></dict>"),
    );
    let omg = omgeving(Os::Mac, &bron, uit);
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), doel.clone());
    let p = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    for (id, verwacht) in [
        ("systeem:uiterlijk", format!("reg add {p} /v AppsUseLightTheme /t REG_DWORD /d 0 /f")),
        ("systeem:toetsenbord", r"reg add HKCU\Control Panel\Keyboard /v KeyboardSpeed /t REG_SZ /d 31 /f".to_string()),
        ("systeem:regio", r"reg add HKCU\Control Panel\International /v sShortTime /t REG_SZ /d HH:mm /f".to_string()),
        ("systeem:trackpad", r"reg add HKCU\Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad /v ScrollDirection /t REG_DWORD /d 4294967295 /f".to_string()),
    ] {
        let o = zoek(&SysteemVerzamelaar, &omg, id);
        assert!(matches!(o.naar_windows, Dekking::Deels(_)), "{id}");
        let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
        let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
        assert_ne!(u.status, Status::Mislukt, "{id}: {u:?}");
        assert!(doel.regels().contains(&verwacht), "{id}: {:?}", doel.regels());
    }
    assert!(tegen(&h).contains(&format!("reg delete {p} /v AppsUseLightTheme /f")));

    // Dock gaat niet naar Windows.
    let bron_uit = Arc::new(Opname::default());
    bron_uit.antwoord("defaults export com.apple.dock -", &dock_plist());
    let omg2 = omgeving(Os::Mac, &bron, bron_uit);
    let o = zoek(&SysteemVerzamelaar, &omg2, "systeem:dock");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg2, &t.path().join("staging2"));
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Overgeslagen);
}

#[test]
fn windows_naar_mac_kruis() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord(
        "powershell",
        &win_json(&[
            (r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", &[("AppsUseLightTheme", "DWord", "0")]),
            (r"HKCU\Control Panel\Keyboard", &[("KeyboardSpeed", "String", "31"), ("KeyboardDelay", "String", "0")]),
            (r"HKCU\Control Panel\International", &[("sShortTime", "String", "HH:mm"), ("iTime", "String", "1")]),
            (r"HKCU\Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad", &[("ScrollDirection", "DWord", "0")]),
        ]),
    );
    let omg = omgeving(Os::Windows, &bron, uit);
    let doel = Arc::new(Opname::default());
    doel.antwoord("defaults export NSGlobalDomain -", &plist("<dict><key>AppleICUForce12HourTime</key><true/></dict>"));
    let mut h = herstel(Os::Windows, Os::Mac, t.path(), doel.clone());
    for id in ["systeem:uiterlijk", "systeem:toetsenbord", "systeem:regio", "systeem:muis"] {
        let o = zoek(&SysteemVerzamelaar, &omg, id);
        let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
        let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
        assert_eq!(u.status, Status::Gelukt, "{id}: {u:?}");
    }
    let r = doel.regels();
    for v in [
        "defaults write NSGlobalDomain AppleInterfaceStyle <string>Dark</string>",
        "defaults write NSGlobalDomain KeyRepeat <integer>2</integer>",
        "defaults write NSGlobalDomain InitialKeyRepeat <integer>17</integer>",
        "defaults write NSGlobalDomain AppleICUForce24HourTime <true/>",
        "defaults delete NSGlobalDomain AppleICUForce12HourTime",
        "defaults write NSGlobalDomain com.apple.swipescrolldirection <true/>",
    ] {
        assert!(r.contains(&v.to_string()), "{v} ontbreekt in {r:?}");
    }
    assert!(tegen(&h).contains(&"defaults write NSGlobalDomain AppleICUForce12HourTime <true/>".to_string()));
}

fn index_plist(url: &str, provider: &str) -> String {
    let files = if url.is_empty() { "<array/>".to_string() } else { format!("<array><dict><key>relative</key><string>{url}</string></dict></array>") };
    plist(&format!(
        "<dict><key>AllSpacesAndDisplays</key><dict><key>Linked</key><dict><key>Content</key><dict><key>Choices</key><array><dict><key>Provider</key><string>{provider}</string><key>Files</key>{files}<key>Configuration</key><data>AAAA</data></dict></array></dict></dict><key>Type</key><string>linked</string></dict><key>Displays</key><dict/></dict>"
    ))
}

#[test]
fn achtergrond_mac_naar_mac_en_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    let foto = bron.join("Pictures/Zee en strand.jpg");
    schrijf(&foto, "jpg");
    let url = format!("file://{}", foto.to_string_lossy().replace(' ', "%20"));
    schrijf(&bron.join("Library/Application Support/com.apple.wallpaper/Store/Index.plist"), &index_plist(&url, "com.apple.wallpaper.choice.image"));
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:achtergrond");
    assert_eq!(o.uitleg.as_ref().unwrap().nl, "Zee en strand.jpg");
    assert_eq!(o.naar_windows, Dekking::Volledig);
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));

    // Naar een Mac: afbeelding in Afbeeldingen/Achtergronden, zetten via AppKit.
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    schrijf(&h.thuis.join("Library/Application Support/com.apple.wallpaper/Store/Index.plist"), "oud");
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    let neer = h.thuis.join("Pictures/Achtergronden/Zee en strand.jpg");
    assert!(neer.is_file());
    let r = doel.regels();
    assert!(r.iter().any(|x| x.starts_with("osascript -l JavaScript -e ObjC.import('AppKit')") && x.contains("Zee en strand.jpg")), "{r:?}");
    let fouten = terugdraaien(&t.path().join("terug"), doel.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert!(!neer.exists());
    assert_eq!(fs::read_to_string(h.thuis.join("Library/Application Support/com.apple.wallpaper/Store/Index.plist")).unwrap(), "oud");
    assert_eq!(doel.regels().last().unwrap(), "killall WallpaperAgent");

    // Naar Windows: afbeelding plus stijl "vullen" plus SystemParametersInfo.
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging-w"));
    let t2 = tempfile::tempdir().unwrap();
    let wd = Arc::new(Opname::default());
    let mut hw = herstel(Os::Mac, Os::Windows, t2.path(), wd.clone());
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut hw).unwrap();
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(hw.thuis.join("Pictures/Achtergronden/Zee en strand.jpg").is_file());
    let r = wd.regels();
    assert!(r.contains(&r"reg add HKCU\Control Panel\Desktop /v WallpaperStyle /t REG_SZ /d 10 /f".to_string()), "{r:?}");
    assert!(r.last().unwrap().starts_with("powershell -NoProfile"));
}

#[test]
fn standaardachtergrond_van_macos() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join("Library/Application Support/com.apple.wallpaper/Store/Index.plist"), &index_plist("", "com.apple.wallpaper.choice.aerials"));
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:achtergrond");
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel);
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt);
    let nieuw = fs::read_to_string(h.thuis.join("Library/Application Support/com.apple.wallpaper/Store/Index.plist")).unwrap();
    assert!(nieuw.contains("aerials") && !nieuw.contains("<key>Displays</key>"), "{nieuw}");
    assert!(h.na_opdrachten().contains(&vec!["killall".to_string(), "WallpaperAgent".to_string()]));
}

#[test]
fn lettertypen_mac_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join("Library/Fonts/Inter.ttf"), "ttf");
    schrijf(&bron.join("Library/Fonts/Oud.dfont"), "dfont");
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:lettertypen");
    assert_eq!(o.aantal, Some(2));
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let wd = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), wd.clone());
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Deels, "dfont past niet");
    let neer = h.thuis.join("AppData/Local/Microsoft/Windows/Fonts/Inter.ttf");
    assert!(neer.is_file());
    assert!(!h.thuis.join("AppData/Local/Microsoft/Windows/Fonts/Oud.dfont").exists());
    let r = wd.regels();
    assert!(r.iter().any(|x| x.starts_with(r"reg add HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts /v Inter (TrueType) /t REG_SZ")), "{r:?}");
    assert!(tegen(&h).iter().any(|x| x == r"reg delete HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts /v Inter (TrueType) /f"));
}

#[test]
fn lettertypen_windows_naar_windows_houdt_naam() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join("AppData/Local/Microsoft/Windows/Fonts/inter.ttf"), "ttf");
    let uit = Arc::new(Opname::default());
    uit.antwoord("powershell", &win_json(&[(r"HKCU\Software\Microsoft\Windows NT\CurrentVersion\Fonts", &[("Inter Regular (TrueType)", "String", r"C:\Users\oud\AppData\Local\Microsoft\Windows\Fonts\inter.ttf")])]));
    let omg = omgeving(Os::Windows, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:lettertypen");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let wd = Arc::new(Opname::default());
    let mut h = herstel(Os::Windows, Os::Windows, t.path(), wd.clone());
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert!(wd.regels().iter().any(|x| x.contains("/v Inter Regular (TrueType)")), "{:?}", wd.regels());
}

#[test]
fn tekstvervanging_als_sleepbestand() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join("Library/KeyboardServices/TextReplacements.db"), "");
    let uit = Arc::new(Opname::default());
    // Zo geeft sqlite3 het met hex(): werkt ook op macOS 11.
    uit.antwoord("sqlite3 -readonly", "6F6D77|496B206B6F6D20657261616E21\n616472|537472616174203120262032\n");
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:tekstvervanging");
    assert_eq!(o.aantal, Some(2));
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Opname::default()));
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Deels);
    assert_eq!(u.handmatig.len(), 1);
    let p = fs::read_to_string(h.thuis.join("Desktop/Tekstvervanging.plist")).unwrap();
    assert!(p.contains("<key>shortcut</key>") && p.contains("<string>omw</string>") && p.contains("Straat 1 &amp; 2"), "{p}");

    assert!(u.handmatig[0].open.as_deref().unwrap().ends_with("com.apple.Keyboard-Settings.extension"));

    // Oudere Mac (macOS 12): knop naar Systeemvoorkeuren.
    let mut h12 = herstel(Os::Mac, Os::Mac, tempfile::tempdir().unwrap().path(), Arc::new(Opname::default()));
    h12.doel.os_versie = "12.7.6".into();
    let (inh2, map2) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging2"));
    let u = hersteller(&inh2.code).neerzetten(&inh2, &map2, &mut h12).unwrap();
    assert_eq!(u.handmatig[0].open.as_deref(), Some("x-apple.systempreferences:com.apple.preference.keyboard?Text"));

    let mut hw = herstel(Os::Mac, Os::Windows, tempfile::tempdir().unwrap().path(), Arc::new(Opname::default()));
    assert_eq!(hersteller(&inh.code).neerzetten(&inh, &map, &mut hw).unwrap().status, Status::Overgeslagen);
}

#[test]
fn achtergrond_van_macos_11_tot_13() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    let foto = bron.join("Pictures/berg.png");
    schrijf(&foto, "png");
    schrijf(&bron.join("Library/Application Support/Dock/desktoppicture.db"), "");
    let uit = Arc::new(Opname::default());
    // De database geeft getallen en paden door elkaar; ~/ is de thuismap.
    uit.antwoord("sqlite3 -readonly", &format!("{}\n{}\n", "31", "~/Pictures/berg.png".bytes().map(|b| format!("{b:02X}")).collect::<String>()));
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:achtergrond");
    assert_eq!(o.uitleg.as_ref().unwrap().nl, "berg.png");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    h.doel.os_versie = "13.6".into();
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt);
    assert_eq!(tegen(&h), vec!["killall Dock".to_string()], "op macOS 13 is er geen WallpaperAgent");
}

#[test]
fn oudere_doelen_krijgen_alleen_wat_ze_kennen() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord("defaults export NSGlobalDomain -", &plist("<dict><key>AppleIconAppearanceTheme</key><string>RegularDark</string><key>AppleAccentColor</key><integer>4</integer></dict>"));
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:uiterlijk");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    h.doel.os_versie = "11.7.10".into();
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert!(!doel.regels().iter().any(|r| r.contains("AppleIconAppearanceTheme")), "{:?}", doel.regels());
    assert!(doel.regels().iter().any(|r| r.contains("AppleAccentColor")));
    assert!(u.regels.iter().any(|r| r.nl.contains("nog niet kent: AppleIconAppearanceTheme")), "{:?}", u.regels);

    // Windows 11 naar Windows 10: uitlijning van de taakbalk bestaat daar niet.
    let wuit = Arc::new(Opname::default());
    wuit.antwoord("powershell", &win_json(&[(ADV, &[("TaskbarAl", "DWord", "0"), ("TaskbarGlomLevel", "DWord", "1")])]));
    let womg = omgeving(Os::Windows, &bron, wuit);
    let o = zoek(&SysteemVerzamelaar, &womg, "systeem:taakbalk");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &womg, &t.path().join("staging-w"));
    let wd = Arc::new(Opname::default());
    let t2 = tempfile::tempdir().unwrap();
    let mut hw = herstel(Os::Windows, Os::Windows, t2.path(), wd.clone());
    hw.doel.os_versie = "10.0.19045".into();
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut hw).unwrap();
    assert!(!wd.regels().iter().any(|r| r.contains("TaskbarAl")));
    assert!(wd.regels().iter().any(|r| r.contains("TaskbarGlomLevel")));
    assert!(u.regels.iter().any(|r| r.nl.contains("TaskbarAl")));
}

#[test]
fn inlogonderdelen_mac_naar_mac() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord("osascript -e tell application \"System Events\" to set l", "/Applications/Rectangle.app\n/Applications/Weg.app\n");
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:inlogonderdelen");
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let doel = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    fs::create_dir_all(t.path().join("apps/Rectangle.app")).unwrap();
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Deels);
    assert!(u.regels.iter().any(|r| r.nl.contains("Weg")));
    assert!(doel.regels().iter().any(|r| r.contains("make login item") && r.contains("Rectangle.app")));
    assert_eq!(tegen(&h), vec!["osascript -e tell application \"System Events\" to delete login item \"Rectangle\"".to_string()]);
}

#[test]
fn standaardbrowser_kruis() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord(
        "defaults export com.apple.LaunchServices/com.apple.launchservices.secure -",
        &plist("<dict><key>LSHandlers</key><array><dict><key>LSHandlerURLScheme</key><string>https</string><key>LSHandlerRoleAll</key><string>com.google.chrome</string></dict></array></dict>"),
    );
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&SysteemVerzamelaar, &omg, "systeem:standaardbrowser");
    assert!(o.naam.nl.contains("Google Chrome"));
    let (inh, map) = inpak(&SysteemVerzamelaar, &o, &omg, &t.path().join("staging"));
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Opname::default()));
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.handmatig[0].open.as_deref(), Some("ms-settings:defaultapps"));

    let doel = Arc::new(Opname::default());
    doel.antwoord("osascript -l JavaScript", "ok\n");
    let mut hm = herstel(Os::Mac, Os::Mac, tempfile::tempdir().unwrap().path(), doel.clone());
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut hm).unwrap();
    assert!(doel.regels()[0].contains("com.google.chrome"));
    assert!(u.regels[0].nl.contains("vroeg"), "{u:?}");
}
