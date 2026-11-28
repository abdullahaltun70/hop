//! Rondgangen voor Windows-bronnen (met vastgelegde register- en winget-uitvoer)
//! en voor kruislings overdraagbare instellingen (VS Code, Obsidian, JetBrains, Zed).

mod a_hulp;

use a_hulp::*;
use std::fs;
use std::sync::Arc;
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status};
use verhuis_kern::platform::apps::gegevens::GegevensHersteller;
use verhuis_kern::platform::apps::kruis::{self, KruisHersteller};
use verhuis_kern::platform::apps::windows;
use verhuis_kern::platform::apps::{AppHersteller, AppMeta, AppsVerzamelaar};
use verhuis_kern::platform::Verzamelaar;

const REGISTER: &str = r#"[
 {"PSChildName":"7-Zip","DisplayName":"7-Zip 23.01 (x64)","DisplayVersion":"23.01","Publisher":"Igor Pavlov","InstallLocation":"C:\\Program Files\\7-Zip\\","DisplayIcon":"C:\\Program Files\\7-Zip\\7zFM.exe"},
 {"PSChildName":"Notepad++","DisplayName":"Notepad++ (64-bit x64)","DisplayVersion":"8.6.2","Publisher":"Notepad++ Team","InstallLocation":"C:\\Program Files\\Notepad++","DisplayIcon":"C:\\Program Files\\Notepad++\\notepad++.exe"},
 {"PSChildName":"{A}","DisplayName":"Microsoft Visual C++ 2015-2022 Redistributable (x64) - 14.38.33135","Publisher":"Microsoft Corporation"},
 {"PSChildName":"KB5034441","DisplayName":"Update voor Windows (KB5034441)","ParentKeyName":"OperatingSystem"},
 {"PSChildName":"{B}","DisplayName":"Verborgen onderdeel","SystemComponent":1},
 {"PSChildName":"slack","DisplayName":"Slack","DisplayVersion":"4.41.105","Publisher":"Slack Technologies Inc.","InstallLocation":"C:\\Users\\proef\\AppData\\Local\\slack","DisplayIcon":"C:\\Users\\proef\\AppData\\Local\\slack\\slack.exe"},
 {"PSChildName":"{C}","DisplayName":"Microsoft Visual Studio Code (User)","DisplayVersion":"1.95.0","Publisher":"Microsoft Corporation","InstallLocation":"C:\\Users\\proef\\AppData\\Local\\Programs\\Microsoft VS Code\\"},
 {"PSChildName":"{D}","DisplayName":"Eigen Programma","DisplayVersion":"2.0","Publisher":"Voorbeeld BV","URLInfoAbout":"https://voorbeeld.nl"}
]"#;

fn winget_lijst() -> String {
    let r = |a: &str, b: &str, c: &str, d: &str, e: &str| format!("{a:<38}{b:<29}{c:<13}{d:<10}{e}\n");
    // Zoals op de runner: draaier, een regel vol spaties, dan de kop.
    let mut s = format!("\r   - \r{}\r\r   \\ \r{}\r", " ".repeat(120), " ".repeat(120));
    s += &r("Naam", "Id", "Versie", "Beschikb.", "Bron");
    s += &"-".repeat(98);
    s += "\n";
    s += &r("7-Zip 23.01 (x64)", "7zip.7zip", "23.01", "", "winget");
    s += &r("Notepad++ (64-bit x64)", "Notepad++.Notepad++", "8.6.2", "8.6.4", "winget");
    s += &r("Microsoft Visual C++ 2015-2022 Redis…", "Microsoft.VCRedist.2015+.x64", "14.38", "", "winget");
    s += &r("Slack", "SlackTechnologies.Slack", "4.41.105", "", "winget");
    s += &r("Microsoft Visual Studio Code (User)", "Microsoft.VisualStudioCode", "1.95.0", "", "winget");
    s += &r("WhatsApp", "9NKSQGP7F2NH", "2.24", "", "msstore");
    s += &r("Paint", "MSIX\\Microsoft.Paint_11.2…", "11.2", "", "");
    s
}

const EXPORT: &str = r#"{"Sources":[{"Packages":[{"PackageIdentifier":"7zip.7zip"},{"PackageIdentifier":"Notepad++.Notepad++"},{"PackageIdentifier":"SlackTechnologies.Slack"},{"PackageIdentifier":"Microsoft.VisualStudioCode"}],"SourceDetails":{"Name":"winget"}},{"Packages":[{"PackageIdentifier":"9NKSQGP7F2NH"}],"SourceDetails":{"Name":"msstore"}}]}"#;

fn windows_bron(nep: &Nep) {
    nep.antwoord("powershell -NoProfile -NonInteractive -Command", REGISTER);
    nep.antwoord("winget --version", "v1.9.25200\n");
    nep.antwoord("winget list --accept-source-agreements", &winget_lijst());
    *nep.winget_export.lock().unwrap() = Some(EXPORT.into());
}

#[test]
fn winget_lijst_lezen() {
    let r = windows::lees_winget_list(&winget_lijst());
    assert_eq!(r.len(), 7);
    assert_eq!(r[1].id, "Notepad++.Notepad++");
    assert_eq!(r[1].versie, "8.6.2");
    assert_eq!(r[1].bron, "winget");
    assert_eq!(r[5].bron, "msstore");
    assert_eq!(r[6].bron, "");
    assert_eq!(windows::kale_naam("Notepad++ (64-bit x64)"), "Notepad++");
    assert_eq!(windows::kale_naam("7-Zip 23.01 (x64)"), "7-Zip");
    assert_eq!(windows::kale_naam("Microsoft Visual Studio Code (User)"), "Microsoft Visual Studio Code");
    assert_eq!(windows::kale_naam("ImageMagick 7.1.2-25 Q16-HDRI (64-bit)"), "ImageMagick");
    assert_eq!(windows::kale_naam("MongoDB 7.0.48 2008R2Plus SSL (64 bit)"), "MongoDB");
    assert_eq!(windows::kale_naam("Miniconda3 py314_26.9.4-1 (Python 3.14.…"), "Miniconda3");
    assert_eq!(windows::kale_naam("PostgreSQL 17"), "PostgreSQL");
    assert_eq!(windows::kale_naam("Microsoft 365 Apps for business"), "Microsoft 365 Apps for business");
    assert_eq!(windows::kale_naam("Mozilla Firefox (x64 en-US)"), "Mozilla Firefox");
    assert_eq!(windows::kale_naam("Inno Setup version 6.4.3"), "Inno Setup");
    for weg in ["Mozilla Maintenance Service", "Microsoft Windows Application Compatibility Fix Database", "Microsoft.UI.Xaml.2.8", "App Installer"] {
        let i = windows::RegItem { naam: Some(weg.into()), ..Default::default() };
        assert!(!windows::tonen(&i), "{weg}");
    }
}

#[test]
fn windows_app_via_winget() {
    let p = Proef::new();
    let thuis = p.pad("bron/thuis");
    schrijf(&thuis.join("AppData/Roaming/Notepad++/config.xml"), "<config/>");
    schrijf(&thuis.join("AppData/Roaming/Notepad++/backup/oud.txt"), "x");
    schrijf(&thuis.join("AppData/Roaming/Slack/storage/root-state.json"), "{}");
    schrijf(&thuis.join("AppData/Roaming/Slack/Cache/Cache_Data/f_0001"), "weg");
    schrijf(&thuis.join("AppData/Local/slack/app-4.41.105/slack.exe"), "programma, gaat niet mee");
    let nep = Arc::new(Nep::default());
    windows_bron(&nep);
    let d = diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Windows, &thuis, &p.pad("leeg"), nep.clone(), true);
    let lijst = v.scan(&omg).unwrap();
    let ids: Vec<&str> = lijst.iter().map(|o| o.id.as_str()).collect();
    assert!(!ids.iter().any(|i| i.contains("vcredist") || i.contains("kb5034441") || i.contains("verborgen")), "{ids:?}");
    let np = vind(&lijst, "app:notepad-.notepad");
    let meta = AppMeta::van(&np.meta);
    assert_eq!(meta.winget.as_deref(), Some("Notepad++.Notepad++"));
    assert_eq!(meta.naam, "Notepad++");
    assert_eq!(np.naar_windows, Dekking::Volledig);
    assert!(matches!(np.naar_mac, Dekking::Niet(_)));
    let wa = lijst.iter().find(|o| AppMeta::van(&o.meta).msstore.as_deref() == Some("9NKSQGP7F2NH")).expect("Store-app uit winget");
    assert_eq!(wa.naam.nl, "WhatsApp");
    let eigen = lijst.iter().find(|o| o.naam.nl == "Eigen Programma").unwrap();
    assert!(matches!(eigen.naar_windows, Dekking::Deels(_)));

    // App-gegevens: Notepad++ en Slack (zonder de programmamap in Local en zonder caches).
    let ad = vind(&lijst, "appdata:notepad-.notepad");
    assert_eq!(ad.hoort_bij.as_deref(), Some("app:notepad-.notepad"));
    let slack = vind(&lijst, "appdata:slacktechnologies.slack");
    let sm: serde_json::Value = slack.meta.clone();
    assert_eq!(sm["mappen"], serde_json::json!(["AppData/Roaming/Slack"]));

    let bundel = p.pad("bundel");
    let inh_app = inpakken(&v, np, &omg, &bundel);
    let inh_data = inpakken(&v, ad, &omg, &bundel);
    let inh_slack = inpakken(&v, slack, &omg, &bundel);
    assert!(!bundel.join(&inh_slack.map).join("AppData/Roaming/Slack/Cache").exists());

    // Neerzetten op een nieuwe pc (Opname-achtig: winget antwoordt).
    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let uit = Arc::new(Nep::default());
    uit.antwoord("winget --version", "v1.9.25200\n");
    uit.code("winget list --id", -1978335212);
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, uit.clone());
    let u = zet_neer(&AppHersteller::new(d.clone()), &inh_app, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(uit.regels().contains(
        &"winget install --id Notepad++.Notepad++ -e --source winget --silent --accept-package-agreements --accept-source-agreements --disable-interactivity"
            .to_string()
    ));
    let u = zet_neer(&GegevensHersteller, &inh_data, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(doel_thuis.join("AppData/Roaming/Notepad++/config.xml").is_file());
    let fouten = terugdraaien(&p.pad("terug"), uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert!(uit.heeft("winget uninstall --id Notepad++.Notepad++ -e --silent --source winget --accept-source-agreements --disable-interactivity"));
    assert!(!doel_thuis.join("AppData/Roaming/Notepad++").exists());

    // Stond er al.
    let uit2 = Arc::new(Nep::default());
    uit2.antwoord("winget --version", "v1.9.25200\n");
    uit2.antwoord("winget list --id", "Notepad++  Notepad++.Notepad++  8.6.2\n");
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, uit2.clone());
    let u = zet_neer(&AppHersteller::new(d.clone()), &inh_app, &bundel, &mut h);
    assert_eq!(u.status, Status::Overgeslagen);
    assert!(!uit2.heeft("winget install"));

    // Geen winget op het doel: stap met de downloadpagina.
    let uit3 = Arc::new(Nep::default());
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, uit3);
    let u = zet_neer(&AppHersteller::new(d), &inh_app, &bundel, &mut h);
    assert_eq!(u.status, Status::Deels);
    assert!(!u.handmatig.is_empty());
}

fn vscode_catalogus() -> Arc<NepCatalogus> {
    NepCatalogus::met(vec![cat_app(
        "visual-studio-code",
        "Microsoft Visual Studio Code",
        Some("visual-studio-code"),
        None,
        &["com.microsoft.VSCode"],
        &["Visual Studio Code.app"],
        Some("Microsoft.VisualStudioCode"),
    )])
}

const KEYS_MAC: &str = r#"// mijn sneltoetsen
[
  { "key": "cmd+shift+k", "command": "editor.action.deleteLines", "when": "editorTextFocus" },
  { "key": "cmd+k cmd+s", "command": "workbench.action.openGlobalKeybindings" }
]"#;

fn vscode_gebruiker(thuis: &std::path::Path, user: &str) {
    schrijf(&thuis.join(user).join("settings.json"), "{ \"editor.fontSize\": 15 // groot\n}");
    schrijf(&thuis.join(user).join("snippets/rust.json"), "{}");
    schrijf(&thuis.join(user).join("workspaceStorage/abc/state.vscdb"), "hoort niet mee");
    schrijf(
        &thuis.join(".vscode/extensions/extensions.json"),
        r#"[{"identifier":{"id":"ms-python.python"},"version":"2024.1.0"},{"identifier":{"id":"rust-lang.rust-analyzer"},"version":"0.3"}]"#,
    );
}

#[test]
fn vscode_mac_naar_windows() {
    let p = Proef::new();
    let (thuis, progs) = (p.pad("bron/thuis"), p.pad("bron/Applications"));
    maak_app(&progs, "Visual Studio Code.app", "com.microsoft.VSCode", "1.95", "arm64", false);
    vscode_gebruiker(&thuis, "Library/Application Support/Code/User");
    schrijf(&thuis.join("Library/Application Support/Code/User/keybindings.json"), KEYS_MAC);
    schrijf(&thuis.join("Library/Preferences/com.microsoft.VSCode.plist"), "x");
    let nep = Arc::new(Nep::default());
    nep.antwoord("mdls", "kMDItemAppStoreAdamID = (null)\nkMDItemLogicalSize = 1\n");
    let d = diensten(vscode_catalogus(), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Mac, &thuis, &progs, nep, true);
    let lijst = v.scan(&omg).unwrap();
    let app = vind(&lijst, "app:visual-studio-code");
    assert_eq!(app.naar_windows, Dekking::Volledig);
    let o = vind(&lijst, "appdata:vscode");
    assert_eq!(o.hoort_bij.as_deref(), Some("app:visual-studio-code"));
    assert!(matches!(o.naar_windows, Dekking::Deels(_)));
    assert_eq!(o.sluit_eerst, vec!["Code"]);
    assert!(lijst.iter().all(|x| x.id != "appdata:com.microsoft.VSCode"), "geen dubbel appdata-onderdeel");

    let bundel = p.pad("bundel");
    let inh_app = inpakken(&v, app, &omg, &bundel);
    let inh = inpakken(&v, o, &omg, &bundel);
    assert_eq!(inh.code, "appdata.vscode");
    assert!(!bundel.join(&inh.map).join("User/workspaceStorage").exists());

    let doel_thuis = p.pad("doel/thuis");
    let cli = doel_thuis.join("AppData/Local/Programs/Microsoft VS Code/bin/code.cmd");
    schrijf(&cli, "@echo off");
    let uit = Arc::new(Nep::default());
    uit.antwoord("winget --version", "v1.9\n");
    uit.code("winget list --id", 1);
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, uit.clone());
    let u = zet_neer(&AppHersteller::new(d), &inh_app, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(uit.heeft("winget install --id Microsoft.VisualStudioCode -e"));
    let u = zet_neer(&KruisHersteller::new(diensten(vscode_catalogus(), Arc::new(NepNet::default()))), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    let user = doel_thuis.join("AppData/Roaming/Code/User");
    let keys = fs::read_to_string(user.join("keybindings.json")).unwrap();
    assert!(keys.contains("\"ctrl+shift+k\"") && keys.contains("\"ctrl+k ctrl+s\"") && keys.contains("// mijn sneltoetsen"), "{keys}");
    assert!(keys.contains("\"editorTextFocus\""));
    assert!(fs::read_to_string(user.join("settings.json")).unwrap().contains("fontSize"));
    assert!(user.join("snippets/rust.json").is_file());
    let cli_s = cli.display().to_string();
    assert!(uit.heeft(&format!("{cli_s} --install-extension ms-python.python --force")));
    assert!(uit.heeft(&format!("{cli_s} --install-extension rust-lang.rust-analyzer --force")));

    let fouten = terugdraaien(&p.pad("terug"), uit.as_ref()).unwrap();
    assert!(fouten.is_empty(), "{fouten:?}");
    assert!(!doel_thuis.join("AppData/Roaming/Code").exists());
}

#[test]
fn vscode_windows_naar_mac() {
    let p = Proef::new();
    let thuis = p.pad("bron/thuis");
    vscode_gebruiker(&thuis, "AppData/Roaming/Code/User");
    schrijf(&thuis.join("AppData/Roaming/Code/User/keybindings.json"), r#"[{"key":"ctrl+alt+n","command":"code-runner.run"}]"#);
    let nep = Arc::new(Nep::default());
    windows_bron(&nep);
    let d = diensten(vscode_catalogus(), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Windows, &thuis, &p.pad("leeg"), nep, true);
    let lijst = v.scan(&omg).unwrap();
    let app = vind(&lijst, "app:visual-studio-code");
    assert_eq!(app.naar_mac, Dekking::Volledig);
    let o = vind(&lijst, "appdata:vscode");
    assert_eq!(o.hoort_bij.as_deref(), Some("app:visual-studio-code"));
    assert!(lijst.iter().all(|x| !(x.id.starts_with("appdata:") && x.id.contains("visualstudiocode"))), "geen dubbel appdata-onderdeel");
    let bundel = p.pad("bundel");
    let inh = inpakken(&v, o, &omg, &bundel);

    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let uit = Arc::new(Nep::default());
    let mut h = herstel(apparaat(Os::Mac, &doel_thuis, "aarch64"), omg.apparaat.clone(), &p, uit.clone());
    let u = zet_neer(&KruisHersteller::new(d), &inh, &bundel, &mut h);
    let user = doel_thuis.join("Library/Application Support/Code/User");
    assert_eq!(fs::read_to_string(user.join("keybindings.json")).unwrap(), r#"[{"key":"cmd+alt+n","command":"code-runner.run"}]"#);
    // VS Code staat (nog) niet op het doel: extensies als stap.
    assert_eq!(u.status, Status::Deels);
    assert!(u.handmatig[0].tekst.nl.contains("ms-python.python"));
}

#[test]
fn obsidian_mac_naar_windows() {
    let p = Proef::new();
    let thuis = p.pad("bron/thuis");
    let th = thuis.display().to_string().replace('\\', "/");
    schrijf(&thuis.join("Notities/.obsidian/app.json"), "{}");
    schrijf(&thuis.join("Notities/Welkom.md"), "# Hoi");
    schrijf(&thuis.join("Documents/Werk/.obsidian/app.json"), "{}");
    schrijf(
        &thuis.join("Library/Application Support/obsidian/obsidian.json"),
        &format!(
            r#"{{"vaults":{{"a1":{{"path":"{th}/Notities","ts":1,"open":true}},"b2":{{"path":"{th}/Documents/Werk","ts":2}},"c3":{{"path":"/Volumes/USB/Kluis","ts":3}}}}}}"#
        ),
    );
    let d = diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Mac, &thuis, &p.pad("leeg"), Arc::new(Nep::default()), true);
    let lijst = v.scan(&omg).unwrap();
    let o = vind(&lijst, "appdata:obsidian");
    let bundel = p.pad("bundel");
    let inh = inpakken(&v, o, &omg, &bundel);
    assert!(bundel.join(&inh.map).join("kluizen/0/Welkom.md").is_file(), "losse kluis gaat zelf mee");
    assert!(!bundel.join(&inh.map).join("kluizen/1").exists(), "Documents gaat mee met de bestanden");

    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, Arc::new(Nep::default()));
    let u = zet_neer(&KruisHersteller::new(d), &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Deels, "kluis op USB komt niet mee");
    let json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(doel_thuis.join("AppData/Roaming/obsidian/obsidian.json")).unwrap()).unwrap();
    let dt = doel_thuis.display().to_string().replace('/', "\\");
    assert_eq!(json["vaults"]["a1"]["path"], format!("{dt}\\Notities"));
    assert_eq!(json["vaults"]["b2"]["path"], format!("{dt}\\Documents\\Werk"));
    assert!(json["vaults"].get("c3").is_none());
    assert!(doel_thuis.join("Notities/Welkom.md").is_file());
}

#[test]
fn jetbrains_en_zed() {
    let p = Proef::new();
    let thuis = p.pad("bron/thuis");
    let jb = thuis.join("Library/Application Support/JetBrains");
    schrijf(&jb.join("PyCharm2024.3/options/editor.xml"), "<oud/>");
    schrijf(&jb.join("PyCharm2025.2/options/editor.xml"), "<nieuw/>");
    schrijf(&jb.join("PyCharm2025.2/options/jdk.table.xml"), "/Users/proef/.pyenv");
    schrijf(&jb.join("PyCharm2025.2/plugins/iets/lib/a.jar"), "jar");
    schrijf(&jb.join("PyCharm2025.2/keymaps/Mijn.xml"), "<keymap/>");
    schrijf(&jb.join("consentOptions/accepted"), "x");
    schrijf(&thuis.join(".config/zed/keymap.json"), r#"[{"context":"Editor","bindings":{"cmd-shift-d":"editor::DuplicateLine","ctrl-g":"go"}}]"#);
    schrijf(&thuis.join(".config/zed/settings.json"), "{}");
    let d = diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()));
    let v = AppsVerzamelaar::new(d.clone());
    let omg = omgeving(Os::Mac, &thuis, &p.pad("leeg"), Arc::new(Nep::default()), true);
    let lijst = v.scan(&omg).unwrap();
    let o = vind(&lijst, "appdata:jetbrains.PyCharm");
    assert_eq!(o.meta["product"], "PyCharm2025.2", "nieuwste versie");
    assert!(lijst.iter().all(|x| !x.id.contains("consentOptions")));
    let bundel = p.pad("bundel");
    let inh = inpakken(&v, o, &omg, &bundel);
    let zed = inpakken(&v, vind(&lijst, "appdata:zed"), &omg, &bundel);

    let doel_thuis = p.pad("doel/thuis");
    fs::create_dir_all(&doel_thuis).unwrap();
    let mut h = herstel(apparaat(Os::Windows, &doel_thuis, "x86_64"), omg.apparaat.clone(), &p, Arc::new(Nep::default()));
    let hs = KruisHersteller::new(d);
    let u = zet_neer(&hs, &inh, &bundel, &mut h);
    assert_eq!(u.status, Status::Deels);
    let doel = doel_thuis.join("AppData/Roaming/JetBrains/PyCharm2025.2");
    assert!(doel.join("keymaps/Mijn.xml").is_file());
    assert!(!doel.join("plugins").exists() && !doel.join("options/jdk.table.xml").exists());
    let u = zet_neer(&hs, &zed, &bundel, &mut h);
    assert_eq!(u.status, Status::Gelukt);
    let km = fs::read_to_string(doel_thuis.join("AppData/Roaming/Zed/keymap.json")).unwrap();
    assert!(km.contains("\"ctrl-shift-d\"") && km.contains("\"Editor\"") && km.contains("\"editor::DuplicateLine\""), "{km}");
}

#[test]
fn toetsen_omzetten() {
    let s = r#"{"key":"ctrl+cmd+p","command":"x.y","when":"a && b"}"#;
    assert_eq!(kruis::zet_toetsen_om(s, '+', Os::Windows), r#"{"key":"ctrl+ctrl+p","command":"x.y","when":"a && b"}"#);
    assert_eq!(kruis::zet_toetsen_om(r#"["ctrl+\\"]"#, '+', Os::Mac), r#"["cmd+\\"]"#);
    assert_eq!(kruis::jetbrains_naam("IntelliJIdea2025.2"), Some(("IntelliJIdea".into(), (2025, 2))));
    assert_eq!(kruis::jetbrains_naam("consentOptions"), None);
}

/// Windows 10 met een oude winget die `--disable-interactivity` niet kent.
#[test]
fn oude_winget_zonder_disable_interactivity() {
    let p = Proef::new();
    let thuis = p.pad("bron/thuis");
    fs::create_dir_all(&thuis).unwrap();
    let nep = Arc::new(Nep::default());
    nep.antwoord("powershell -NoProfile -NonInteractive -Command", REGISTER);
    nep.antwoord("winget --version", "v1.2.10271\n");
    nep.code("winget list --accept-source-agreements --disable-interactivity", windows::WINGET_ONBEKENDE_OPTIE);
    nep.antwoord("winget list --accept-source-agreements", &winget_lijst());
    let d = diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()));
    let lijst = AppsVerzamelaar::new(d).scan(&omgeving(Os::Windows, &thuis, &p.pad("leeg"), nep.clone(), true)).unwrap();
    let np = vind(&lijst, "app:notepad-.notepad");
    assert_eq!(AppMeta::van(&np.meta).winget.as_deref(), Some("Notepad++.Notepad++"));
    assert!(nep.regels().contains(&"winget list --accept-source-agreements".to_string()));
}

/// Windows 10 zonder winget: alleen het register, en Hop zelf hoort er niet bij.
#[test]
fn windows_zonder_winget() {
    let p = Proef::new();
    let thuis = p.pad("bron/thuis");
    fs::create_dir_all(&thuis).unwrap();
    let nep = Arc::new(Nep::default());
    let reg = REGISTER.replacen("[", r#"[{"PSChildName":"Hop","DisplayName":"Hop","DisplayVersion":"1.0.0","Publisher":"aaltun"},"#, 1);
    nep.antwoord("powershell -NoProfile -NonInteractive -Command", &reg);
    let d = diensten(NepCatalogus::met(vec![]), Arc::new(NepNet::default()));
    let lijst = AppsVerzamelaar::new(d).scan(&omgeving(Os::Windows, &thuis, &p.pad("leeg"), nep.clone(), true)).unwrap();
    assert!(!nep.heeft("winget list"));
    assert!(lijst.iter().all(|o| o.naam.nl != "Hop"));
    let np = lijst.iter().find(|o| o.naam.nl == "Notepad++").unwrap();
    assert!(AppMeta::van(&np.meta).winget.is_none());
    assert!(matches!(np.naar_windows, Dekking::Deels(_)), "zonder winget-id: zelf installeren met link");
}
