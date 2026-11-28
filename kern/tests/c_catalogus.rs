//! Stroom C: de meegebakken app-catalogus.

use verhuis_kern::catalogus::{normaliseer_naam, op_sleutel, stand, zoek_mac, zoek_windows, CatalogusApp};

const HANDMATIG: &str = include_str!("../../catalogus/handmatig.json");

fn handmatig() -> Vec<serde_json::Value> {
    let v: serde_json::Value = serde_json::from_str(HANDMATIG).expect("handmatig.json is geldige JSON");
    v["apps"].as_array().expect("apps").clone()
}

fn sleutel_van(h: &serde_json::Value) -> String {
    if let Some(s) = h["sleutel"].as_str() {
        return s.to_string();
    }
    if let Some(c) = h["cask"].as_str() {
        return c.to_string();
    }
    match h["winget"].as_str() {
        Some(w) => format!("winget:{w}"),
        None => format!("msstore:{}", h["msstore"].as_str().expect("winget of msstore")),
    }
}

fn sleutel(a: Option<&CatalogusApp>) -> Option<&str> {
    a.map(|a| a.sleutel.as_str())
}

#[test]
fn top_50_in_beide_richtingen() {
    let lijst = handmatig();
    assert!(lijst.len() >= 300, "handmatige lijst heeft {} apps", lijst.len());
    let mut fouten = Vec::new();
    for h in lijst.iter().take(50) {
        let s = sleutel_van(h);
        let Some(app) = op_sleutel(&s) else {
            fouten.push(format!("{s}: niet op sleutel"));
            continue;
        };
        let (Some(mac), Some(win)) = (&app.mac, &app.windows) else {
            fouten.push(format!("{s}: niet op beide systemen"));
            continue;
        };
        // Mac: bundel-id, bestandsnaam, en het pad zoals het in /Applications staat.
        match mac.bundel_ids.first() {
            Some(b) => {
                if sleutel(zoek_mac(Some(b), "onbekend.app")) != Some(&s) {
                    fouten.push(format!("{s}: niet op bundel-id {b}"));
                }
            }
            None => fouten.push(format!("{s}: geen bundel-id")),
        }
        match mac.apps.first() {
            Some(f) => {
                if sleutel(zoek_mac(None, f)) != Some(&s) {
                    fouten.push(format!("{s}: niet op bestand {f}"));
                }
                if sleutel(zoek_mac(Some("nl.aaltun.verhuis.proef.onbekend"), &format!("/Applications/{f}"))) != Some(&s) {
                    fouten.push(format!("{s}: niet op pad /Applications/{f}"));
                }
            }
            None => fouten.push(format!("{s}: geen app-bestand")),
        }
        // Windows: winget-id (of Store-id), weergavenaam, en de weergavenaam met versie en
        // architectuur erachter zoals "Apps en onderdelen" die vaak toont.
        let id = win.winget.as_deref().or(win.msstore.as_deref()).expect("winget of msstore");
        if sleutel(zoek_windows(Some(id), "")) != Some(&s) {
            fouten.push(format!("{s}: niet op winget-id {id}"));
        }
        if sleutel(zoek_windows(Some(&id.to_uppercase()), "")) != Some(&s) {
            fouten.push(format!("{s}: winget-id niet hoofdletterongevoelig"));
        }
        match win.namen.first() {
            Some(n) => {
                if sleutel(zoek_windows(None, n)) != Some(&s) {
                    fouten.push(format!("{s}: niet op weergavenaam {n:?}"));
                }
                let ruw = format!("{n} 12.4.1 (x64)");
                if sleutel(zoek_windows(None, &ruw)) != Some(&s) {
                    fouten.push(format!("{s}: niet op ruwe weergavenaam {ruw:?}"));
                }
            }
            None => fouten.push(format!("{s}: geen weergavenaam")),
        }
        // Kruislings: de andere kant bestaat en wijst naar een echte bron.
        assert!(mac.cask.is_some() || mac.mas.is_some(), "{s}: geen Mac-bron");
    }
    assert!(fouten.is_empty(), "{} fouten:\n{}", fouten.len(), fouten.join("\n"));
}

#[test]
fn hele_handmatige_lijst_staat_erin() {
    let mut fouten = Vec::new();
    for h in handmatig() {
        let s = sleutel_van(&h);
        let Some(app) = op_sleutel(&s) else {
            fouten.push(format!("{s}: ontbreekt"));
            continue;
        };
        if let Some(c) = h["cask"].as_str() {
            if app.mac.as_ref().and_then(|m| m.cask.as_deref()) != Some(c) {
                fouten.push(format!("{s}: cask klopt niet"));
            }
        }
        if let Some(w) = h["winget"].as_str() {
            if app.windows.as_ref().and_then(|m| m.winget.as_deref()) != Some(w) {
                fouten.push(format!("{s}: winget klopt niet"));
            }
            // De regel die het winget-id deelt (ws) mag niet winnen op Windows.
            let terug = zoek_windows(Some(w), "");
            if h["ws"].as_bool() != Some(true) && sleutel(terug) != Some(&s) {
                fouten.push(format!("{s}: winget {w} wijst naar {:?}", sleutel(terug)));
            }
        }
        if let Some(st) = h["msstore"].as_str() {
            if sleutel(zoek_windows(Some(st), "")) != Some(&s) {
                fouten.push(format!("{s}: msstore {st} niet gevonden"));
            }
        }
        if let Some(m) = h["mas"].as_u64() {
            if app.mac.as_ref().and_then(|x| x.mas) != Some(m) {
                fouten.push(format!("{s}: mas klopt niet"));
            }
        }
    }
    assert!(fouten.is_empty(), "{} fouten:\n{}", fouten.len(), fouten.join("\n"));
}

#[test]
fn lastige_windows_namen() {
    let gevallen = [
        ("Mozilla Firefox (x64 nl)", "firefox"),
        ("Mozilla Firefox (x64 en-US)", "firefox"),
        ("Mozilla Firefox 146.0.1 (x64 nl)", "firefox"),
        ("Zoom Workplace", "zoom"),
        ("Zoom Workplace (64-bit)", "zoom"),
        ("7-Zip 24.08 (x64)", "winget:7zip.7zip"),
        ("7-Zip 25.01 (x64 edition)", "winget:7zip.7zip"),
        ("Microsoft Visual Studio Code (User)", "visual-studio-code"),
        ("Microsoft Visual Studio Code", "visual-studio-code"),
        ("Python 3.12.4 (64-bit)", "winget:Python.Python.3.14"),
        ("Notepad++ (64-bit x64)", "winget:Notepad++.Notepad++"),
        ("Microsoft 365 Apps for enterprise - en-us", "microsoft-office"),
        ("Microsoft 365 Apps for business - nl-nl", "microsoft-office"),
        ("Google Chrome", "google-chrome"),
        ("VLC media player", "vlc"),
        ("Steam", "steam"),
        ("Spotify", "spotify"),
        ("Discord", "discord"),
        ("Docker Desktop", "docker-desktop"),
        ("WhatsApp", "whatsapp"),
        ("Git", "winget:Git.Git"),
        ("PowerShell 7-x64", "winget:Microsoft.PowerShell"),
        ("R for Windows 4.6.2", "r-app"),
        ("Unity Hub 3.22.6", "unity-hub"),
        ("Inno Setup version 6.7.1", "winget:JRSoftware.InnoSetup"),
    ];
    let mut fouten = Vec::new();
    for (naam, verwacht) in gevallen {
        let kreeg = sleutel(zoek_windows(None, naam));
        if kreeg != Some(verwacht) {
            fouten.push(format!("{naam:?} -> {kreeg:?} (verwacht {verwacht}; genormaliseerd {:?})", normaliseer_naam(naam)));
        }
    }
    assert!(fouten.is_empty(), "{}", fouten.join("\n"));
}

#[test]
fn lastige_mac_gevallen() {
    let gevallen: [(Option<&str>, &str, &str); 8] = [
        (Some("com.tinyspeck.slackmacgap"), "Slack.app", "slack"),
        (None, "/Applications/Google Chrome.app", "google-chrome"),
        (None, "Firefox.app", "firefox"),
        (Some("org.mozilla.firefox"), "Firefox.app", "firefox"),
        (Some("com.microsoft.Word"), "Microsoft Word.app", "microsoft-word"),
        (Some("com.apple.iWork.Pages"), "Pages.app", "pages"),
        (Some("net.whatsapp.WhatsApp"), "WhatsApp.app", "whatsapp"),
        // Bundel-id onbekend, dan telt de bestandsnaam.
        (Some("nl.aaltun.verhuis.proef.x"), "Visual Studio Code.app", "visual-studio-code"),
    ];
    let mut fouten = Vec::new();
    for (b, f, verwacht) in gevallen {
        let kreeg = sleutel(zoek_mac(b, f));
        if kreeg != Some(verwacht) {
            fouten.push(format!("{b:?} {f:?} -> {kreeg:?} (verwacht {verwacht})"));
        }
    }
    assert!(fouten.is_empty(), "{}", fouten.join("\n"));
}

#[test]
fn kruislings() {
    // Slack op de Mac wordt Slack op Windows, en andersom.
    let slack = zoek_mac(Some("com.tinyspeck.slackmacgap"), "Slack.app").expect("slack");
    assert_eq!(slack.windows.as_ref().and_then(|w| w.winget.as_deref()), Some("SlackTechnologies.Slack"));
    let terug = zoek_windows(Some("SlackTechnologies.Slack"), "Slack").expect("slack op windows");
    assert_eq!(terug.mac.as_ref().and_then(|m| m.cask.as_deref()), Some("slack"));
    // Word op de Mac wordt Office op Windows; Office op Windows wordt de Office-suite op de Mac.
    let word = op_sleutel("microsoft-word").expect("word");
    assert_eq!(word.windows.as_ref().and_then(|w| w.winget.as_deref()), Some("Microsoft.Office"));
    assert_eq!(sleutel(zoek_windows(Some("Microsoft.Office"), "")), Some("microsoft-office"));
    // WhatsApp staat op Windows alleen in de Microsoft Store.
    let wa = op_sleutel("whatsapp").expect("whatsapp");
    let w = wa.windows.as_ref().expect("windows-kant");
    assert_eq!((w.winget.as_deref(), w.msstore.as_deref()), (None, Some("9NKSQGP7F2NH")));
    // Pages alleen uit de Mac App Store.
    let pages = op_sleutel("pages").expect("pages");
    assert!(pages.mac.as_ref().is_some_and(|m| m.cask.is_none() && m.mas.is_some()));
    assert!(pages.windows.is_none());
}

#[test]
fn onbekend_geeft_none() {
    assert!(zoek_mac(Some("nl.aaltun.verhuis.proef.bestaatniet"), "Bestaat Echt Niet 123.app").is_none());
    assert!(zoek_mac(None, "").is_none());
    assert!(zoek_mac(None, "   ").is_none());
    assert!(zoek_windows(Some("Niemand.BestaatNiet"), "Een App Die Niet Bestaat 9.9").is_none());
    assert!(zoek_windows(None, "").is_none());
    assert!(zoek_windows(None, "(x64)").is_none());
    assert!(op_sleutel("bestaat-niet-echt").is_none());
    assert!(op_sleutel("").is_none());
}

#[test]
fn aantallen_en_formaat() {
    let s = stand();
    assert!(s.apps > 20_000, "{s:?}");
    assert!(s.gekoppeld > 900, "{s:?}");
    assert_eq!(s.datum.len(), 10, "{s:?}");
    let gz = include_bytes!("../data/catalogus.json.gz");
    assert!(gz.len() < 4 * 1024 * 1024, "catalogus is {} bytes", gz.len());
    // Elke Mac-bron met een cask heeft een token zonder spaties; elke Windows-bron een id.
    let chrome = op_sleutel("google-chrome").expect("chrome");
    let m = chrome.mac.as_ref().expect("mac");
    assert!(m.apps.contains(&"Google Chrome.app".to_string()), "{m:?}");
    assert!(m.bundel_ids.contains(&"com.google.Chrome".to_string()), "{m:?}");
}

/// Handmatige proef met een echte lijst, bijvoorbeeld de apps van een Mac of de
/// weergavenamen uit "Apps en onderdelen" van een Windows-runner. Elke regel:
/// `mac<TAB>bundel-id<TAB>bestand` of `win<TAB>winget-id<TAB>weergavenaam`.
/// `HOP_CATALOGUS_PROEF=lijst.tsv cargo test -p verhuis-kern --test c_catalogus -- --ignored --nocapture`
#[test]
#[ignore]
fn proef_met_echte_lijst() {
    let Ok(pad) = std::env::var("HOP_CATALOGUS_PROEF") else { return };
    let tekst = std::fs::read_to_string(pad).expect("lijst");
    let (mut gevonden, mut totaal) = (0, 0);
    for regel in tekst.lines() {
        let d: Vec<&str> = regel.split('\t').collect();
        if d.len() < 3 {
            continue;
        }
        let id = (!d[1].is_empty()).then_some(d[1]);
        let a = if d[0] == "mac" { zoek_mac(id, d[2]) } else { zoek_windows(id, d[2]) };
        totaal += 1;
        if a.is_some() {
            gevonden += 1;
        }
        let bron = a.map(|a| {
            let m = a.mac.as_ref().map(|m| format!("cask={:?} mas={:?}", m.cask, m.mas)).unwrap_or_default();
            let w = a.windows.as_ref().map(|w| format!("winget={:?} store={:?}", w.winget, w.msstore)).unwrap_or_default();
            format!("{} | {m} | {w}", a.sleutel)
        });
        println!("{:<4} {:<45} {:<40} -> {}", d[0], d[1], d[2], bron.unwrap_or_else(|| "-".into()));
    }
    println!("{gevonden} van {totaal} gevonden");
}
