//! Rondgangstests voor ontwikkelaars: ssh-rechten, git kruislings, CLI-paden, pakketlijsten.
//! Alle tokens hier zijn verzonnen; niets van deze Mac wordt gelezen.

mod s_hulp;

use s_hulp::*;
use std::fs;
use std::sync::Arc;
#[cfg(unix)]
use verhuis_kern::herstel::terugdraaien;
use verhuis_kern::model::{Dekking, Os, Status};
use verhuis_kern::platform::systeem::dev::DevVerzamelaar;
use verhuis_kern::platform::Verzamelaar;
use verhuis_kern::uitvoer::Opname;

#[cfg(unix)]
fn modus(p: &std::path::Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(p).unwrap().permissions().mode() & 0o777
}

#[cfg(unix)]
fn zet(p: &std::path::Path, m: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(p, fs::Permissions::from_mode(m)).unwrap();
}

fn ssh_bron(bron: &std::path::Path) {
    schrijf(&bron.join(".ssh/id_ed25519"), "NEP-PRIVE-SLEUTEL");
    schrijf(&bron.join(".ssh/id_ed25519.pub"), "ssh-ed25519 AAAA nep");
    schrijf(&bron.join(".ssh/config"), "Host *\n  UseKeychain yes\n  IdentityFile /Users/oud/.ssh/id_ed25519\n");
    #[cfg(unix)]
    {
        zet(&bron.join(".ssh/id_ed25519"), 0o600);
        zet(&bron.join(".ssh/id_ed25519.pub"), 0o644);
        zet(&bron.join(".ssh/config"), 0o600);
        zet(&bron.join(".ssh"), 0o700);
    }
}

#[cfg(unix)]
#[test]
fn ssh_rechten_blijven_ook_als_de_bundel_ze_kwijtraakt() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    ssh_bron(&bron);
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&DevVerzamelaar, &omg, "dev:ssh");
    assert_eq!(o.aantal, Some(3));
    assert!(matches!(o.naar_windows, Dekking::Deels(_)));
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));
    assert_eq!(inh.meta["rechten"]["p0/id_ed25519"], 0o600);
    // Doe alsof de bundel de rechten niet bewaarde.
    for f in ["p0/id_ed25519", "p0/id_ed25519.pub", "p0/config", "p0"] {
        zet(&map.join(f), 0o755);
    }
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Opname::default()));
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    let ssh = h.thuis.join(".ssh");
    assert_eq!(modus(&ssh), 0o700);
    assert_eq!(modus(&ssh.join("id_ed25519")), 0o600);
    assert_eq!(modus(&ssh.join("id_ed25519.pub")), 0o644);
    let cfg = fs::read_to_string(ssh.join("config")).unwrap();
    assert!(cfg.contains(&format!("IdentityFile {}/.ssh/id_ed25519", h.thuis.to_string_lossy())), "{cfg}");
    assert!(!cfg.contains("IgnoreUnknown"), "Mac naar Mac blijft UseKeychain gewoon staan");

    let fouten = terugdraaien(&t.path().join("terug"), &Opname::default()).unwrap();
    assert!(fouten.is_empty());
    assert!(!ssh.exists());
}

#[cfg(unix)]
#[test]
fn ssh_bestaande_map_krijgt_700_en_terug() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    ssh_bron(&bron);
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&DevVerzamelaar, &omg, "dev:ssh");
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), Arc::new(Opname::default()));
    fs::create_dir_all(h.thuis.join(".ssh")).unwrap();
    zet(&h.thuis.join(".ssh"), 0o755);
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(modus(&h.thuis.join(".ssh")), 0o700);
    let ssh = h.thuis.join(".ssh").to_string_lossy().into_owned();
    assert_eq!(tegen(&h), vec![format!("chmod 755 {ssh}")]);
}

#[cfg(unix)]
#[test]
fn ssh_van_windows_naar_mac_wordt_600() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join(".ssh/id_rsa"), "NEP");
    schrijf(&bron.join(".ssh/id_rsa.pub"), "ssh-rsa nep");
    let omg = omgeving(Os::Windows, &bron, Arc::new(Opname::default()));
    let o = zoek(&DevVerzamelaar, &omg, "dev:ssh");
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));
    let mut inh = inh;
    inh.meta["rechten"] = serde_json::json!({}); // Windows kent geen Unix-rechten
    let mut h = herstel(Os::Windows, Os::Mac, t.path(), Arc::new(Opname::default()));
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(modus(&h.thuis.join(".ssh/id_rsa")), 0o600);
    assert_eq!(modus(&h.thuis.join(".ssh/id_rsa.pub")), 0o644);
    assert_eq!(modus(&h.thuis.join(".ssh")), 0o700);
}

#[test]
fn ssh_mac_naar_windows() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    ssh_bron(&bron);
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&DevVerzamelaar, &omg, "dev:ssh");
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));
    let uit = Arc::new(Opname::default());
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), uit.clone());
    hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    let cfg = fs::read_to_string(h.thuis.join(".ssh/config")).unwrap();
    assert!(cfg.starts_with("IgnoreUnknown UseKeychain\n"), "{cfg}");
    let r = uit.regels();
    assert!(r.iter().any(|x| x.starts_with("icacls ") && x.ends_with("id_ed25519 /inheritance:r /grant:r nieuw:F")), "{r:?}");
    assert!(!r.iter().any(|x| x.contains("id_ed25519.pub")));
}

#[test]
fn git_en_gh_kruislings() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join(".gitconfig"), "[user]\n\tname = Proef\n[credential]\n\thelper = osxkeychain\n[core]\n\texcludesfile = /Users/oud/.gitignore_global\n");
    schrijf(&bron.join(".config/gh/hosts.yml"), "github.com:\n    user: proef\n");
    schrijf(&bron.join(".config/nvim/init.lua"), "-- nvim");
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let lijst = DevVerzamelaar.scan(&omg).unwrap();
    let gh = lijst.iter().find(|o| o.id == "dev:cli:gh").unwrap();
    assert_eq!(gh.meta["sleutelhanger"][0], "gh:github.com");
    let cfg = lijst.iter().find(|o| o.id == "dev:config").unwrap();
    assert_eq!(cfg.aantal, Some(1), "gh zit niet dubbel in .config");

    let mut h = herstel(Os::Mac, Os::Windows, t.path(), Arc::new(Opname::default()));
    for id in ["dev:git", "dev:cli:gh", "dev:config"] {
        let o = lijst.iter().find(|o| o.id == id).unwrap();
        let (inh, map) = inpak(&DevVerzamelaar, o, &omg, &t.path().join(format!("staging-{}", id.replace(':', "_"))));
        let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
        assert_ne!(u.status, Status::Mislukt, "{id}: {u:?}");
    }
    let git = fs::read_to_string(h.thuis.join(".gitconfig")).unwrap();
    assert!(git.contains("helper = manager") && !git.contains("osxkeychain"), "{git}");
    assert!(git.contains(&format!("excludesfile = {}", h.thuis.to_string_lossy().replace('/', "\\"))), "{git}");
    assert!(h.thuis.join("AppData/Roaming/GitHub CLI/hosts.yml").is_file());
    assert!(h.thuis.join(".config/nvim/init.lua").is_file());
    assert!(!h.thuis.join(".config/gh").exists());
}

#[test]
fn claude_code_zonder_rommel() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join(".claude/settings.json"), "{}");
    schrijf(&bron.join(".claude/debug/log.txt"), "weg");
    schrijf(&bron.join(".claude/shell-snapshots/a"), "weg");
    schrijf(&bron.join(".claude.json"), "{}");
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let o = zoek(&DevVerzamelaar, &omg, "dev:cli:claude");
    assert_eq!(o.aantal, Some(2));
    assert_eq!(o.meta["sleutelhanger"][0], "Claude Code-credentials");
    let (_, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));
    assert!(map.join("p0/settings.json").is_file());
    assert!(!map.join("p0/debug").exists());
    assert!(map.join("p1").is_file());
}

#[test]
fn npm_globaal_met_en_zonder_npm_op_het_doel() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join(".npmrc"), "//registry.npmjs.org/:_authToken=NEP\n");
    let uit = Arc::new(Opname::default());
    uit.antwoord("/bin/zsh -lc npm ls -g", r#"{"dependencies":{"typescript":{},"npm":{},"@vue/cli":{},"slecht;rm":{}}}"#);
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&DevVerzamelaar, &omg, "dev:npm");
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));
    assert_eq!(fs::read_to_string(map.join("npm.json")).unwrap(), r#"["@vue/cli","typescript"]"#);

    let doel = Arc::new(Opname::default());
    doel.antwoord("/bin/zsh -lc command -v npm", "/opt/homebrew/bin/npm\n");
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(doel.regels().contains(&"/bin/zsh -lc npm install -g @vue/cli typescript".to_string()));
    assert_eq!(tegen(&h), vec!["/bin/zsh -lc npm uninstall -g @vue/cli typescript".to_string()]);
    assert!(h.thuis.join(".npmrc").is_file());

    // Geen npm op het doel: een stap met de opdracht.
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging2"));
    let t2 = tempfile::tempdir().unwrap();
    let mut h2 = herstel(Os::Mac, Os::Windows, t2.path(), Arc::new(Opname::default()));
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h2).unwrap();
    assert_eq!(u.status, Status::Deels);
    assert!(u.handmatig[0].tekst.nl.contains("npm install -g @vue/cli typescript"));
}

#[test]
fn homebrew_alleen_formules_en_terugdraaien() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    fs::create_dir_all(&bron).unwrap();
    let uit = Arc::new(Opname::default());
    uit.antwoord("/bin/zsh -lc command -v brew", "/opt/homebrew/bin/brew\n");
    uit.antwoord("/bin/zsh -lc brew bundle dump", "tap \"oven-sh/bun\"\nbrew \"wget\"\nbrew \"jq\"\ncask \"slack\"\nmas \"Xcode\", id: 497799835\n");
    let omg = omgeving(Os::Mac, &bron, uit);
    let o = zoek(&DevVerzamelaar, &omg, "dev:homebrew");
    assert!(matches!(o.naar_windows, Dekking::Niet(_)));
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging"));

    let doel = Arc::new(Opname::default());
    doel.antwoord("/bin/zsh -lc command -v brew", "/opt/homebrew/bin/brew\n");
    let mut h = herstel(Os::Mac, Os::Mac, t.path(), doel.clone());
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    assert_eq!(u.status, Status::Gelukt, "{u:?}");
    assert!(fs::read_to_string(h.thuis.join(".Brewfile")).unwrap().contains("cask \"slack\""));
    let formules = fs::read_to_string(map.join("Brewfile.formules")).unwrap();
    assert_eq!(formules, "tap \"oven-sh/bun\"\nbrew \"wget\"\nbrew \"jq\"\n");
    assert!(doel.regels().iter().any(|r| r.starts_with("/bin/zsh -lc brew bundle install --no-upgrade --file=")));

    // Zonder Homebrew: een stap.
    let (inh, map) = inpak(&DevVerzamelaar, &o, &omg, &t.path().join("staging2"));
    let t2 = tempfile::tempdir().unwrap();
    let zonder = Arc::new(Opname::default());
    antwoord_code(&zonder, "/bin/zsh -lc command -v brew", 1, "");
    let mut h2 = herstel(Os::Mac, Os::Mac, t2.path(), zonder);
    let u = hersteller(&inh.code).neerzetten(&inh, &map, &mut h2).unwrap();
    assert_eq!(u.status, Status::Deels);
    assert_eq!(u.handmatig[0].open.as_deref(), Some("https://brew.sh/"));
}

#[test]
fn cargo_en_pipx_lijsten() {
    let t = tempfile::tempdir().unwrap();
    let bron = t.path().join("bron");
    schrijf(&bron.join(".cargo/.crates2.json"), r#"{"installs":{"ripgrep 14.1.0 (registry+https://github.com/rust-lang/crates.io-index)":{},"cargo-edit 0.12.0 (registry+x)":{}}}"#);
    schrijf(&bron.join(".cargo/credentials.toml"), "[registry]\ntoken = \"NEP\"\n");
    fs::create_dir_all(bron.join(".local/pipx/venvs/black")).unwrap();
    let omg = omgeving(Os::Mac, &bron, Arc::new(Opname::default()));
    let c = zoek(&DevVerzamelaar, &omg, "dev:cargo");
    assert!(c.uitleg.as_ref().unwrap().nl.contains("2 pakketten"));
    let p = zoek(&DevVerzamelaar, &omg, "dev:pipx");
    let doel = Arc::new(Opname::default());
    doel.antwoord("cmd /d /c where", "C:\\x.exe\r\n");
    let mut h = herstel(Os::Mac, Os::Windows, t.path(), doel.clone());
    for o in [&c, &p] {
        let (inh, map) = inpak(&DevVerzamelaar, o, &omg, &t.path().join(format!("s-{}", o.id.replace(':', "_"))));
        hersteller(&inh.code).neerzetten(&inh, &map, &mut h).unwrap();
    }
    let r = doel.regels();
    assert!(r.contains(&"cmd /d /c cargo install cargo-edit".to_string()), "{r:?}");
    assert!(r.contains(&"cmd /d /c cargo install ripgrep".to_string()));
    assert!(r.contains(&"cmd /d /c pipx install black".to_string()));
    assert!(h.thuis.join(".cargo/credentials.toml").is_file());
}
