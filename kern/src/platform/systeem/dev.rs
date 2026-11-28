//! Voor ontwikkelaars: shell, ssh, gpg, git, ~/.config, pakketbeheer (Homebrew, npm,
//! pipx, cargo) en ingelogde CLI's. Alleen wat er is wordt getoond.
//!
//! Elk onderdeel is een lijst paden relatief aan de thuismap, met de plek op de Mac en op
//! Windows. Ontbreekt een kant, dan gaat dat pad niet naar dat OS. Tokens die een CLI in de
//! Mac-sleutelhanger zet staan in `sleutelhanger` (dienstnaam); die leest stroom B.

use super::gemeen::{aantal, deels, grootte_tekst, grootte_van, herschrijf_thuis, inhoud, niet, onder, onderdeel, samen, sh_tekst, shell_opdracht, veilige_naam};
use super::gemeen::{plaats as g_plaats, schrijf as g_schrijf, voeg_samen as g_voeg_samen};
use crate::herstel::Herstel;
use crate::model::{Dekking, Onderdeel, OnderdeelInhoud, Os, Soort, Stap, Status, Tekst, Uitkomst};
use crate::pak::{standaard_filter, Inpakker};
use crate::platform::{Hersteller, Omgeving, Verzamelaar};
use crate::uitvoer::Uitvoerder;
use anyhow::Result;
use serde_json::json;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Rechten {
    /// Zoals ze waren.
    Gewoon,
    /// Alleen voor jou: mappen 700, bestanden 600 (publieke sleutels 644).
    Geheim,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pakketten {
    Geen,
    Npm,
    Pipx,
    Cargo,
    Homebrew,
}

pub struct DevDef {
    pub id: &'static str,
    pub naam: &'static str,
    /// (pad op de Mac, pad op Windows), relatief aan de thuismap.
    pub paden: &'static [(Option<&'static str>, Option<&'static str>)],
    /// Namen die nergens in deze mappen meegaan (caches, sockets, logboeken).
    pub uitsluiten: &'static [&'static str],
    /// Diensten in de Mac-sleutelhanger waar deze CLI zijn token bewaart (voor stroom B).
    pub sleutelhanger: &'static [&'static str],
    pub rechten: Rechten,
    pub pakketten: Pakketten,
    /// Wat er naar het andere OS gaat.
    pub kruis: Option<(&'static str, &'static str)>,
}

const fn d(id: &'static str, naam: &'static str, paden: &'static [(Option<&'static str>, Option<&'static str>)]) -> DevDef {
    DevDef { id, naam, paden, uitsluiten: &[], sleutelhanger: &[], rechten: Rechten::Gewoon, pakketten: Pakketten::Geen, kruis: None }
}

const fn z(p: &'static str) -> (Option<&'static str>, Option<&'static str>) {
    (Some(p), Some(p))
}

pub const DEV: &[DevDef] = &[
    DevDef {
        uitsluiten: &["cache", ".zcompdump", "log"],
        kruis: Some(("Op Windows alleen bruikbaar in Git Bash of WSL.", "On Windows only useful in Git Bash or WSL.")),
        ..d(
            "dev:shell",
            "Terminal en shell",
            &[
                z(".zshrc"), z(".zprofile"), z(".zshenv"), z(".zlogin"), z(".zlogout"), z(".zsh_history"), z(".bashrc"), z(".bash_profile"),
                z(".bash_login"), z(".bash_aliases"), z(".bash_history"), z(".profile"), z(".aliases"), z(".inputrc"), z(".p10k.zsh"),
                z(".oh-my-zsh"), z(".zsh"), z(".tmux.conf"), z(".vimrc"), z(".vim"), z(".editorconfig"), z(".hushlogin"), z(".wgetrc"),
                z(".curlrc"), z(".screenrc"), z(".nanorc"),
            ],
        )
    },
    DevDef {
        uitsluiten: &["agent", "S.gpg-agent"],
        rechten: Rechten::Geheim,
        kruis: Some(("Sleutels en config gaan mee; Mac-opties als UseKeychain worden op Windows genegeerd.", "Keys and config come along; Mac options like UseKeychain are ignored on Windows.")),
        ..d("dev:ssh", "SSH-sleutels", &[z(".ssh")])
    },
    DevDef {
        uitsluiten: &["S.gpg-agent", "S.gpg-agent.browser", "S.gpg-agent.extra", "S.gpg-agent.ssh", "S.scdaemon", "S.dirmngr", ".#lk", "public-keys.d/pubring.db.lock"],
        rechten: Rechten::Geheim,
        kruis: Some(("Sleutels gaan mee; het programma voor de wachtwoordvraag stel je zelf in.", "Keys come along; set up the passphrase program yourself.")),
        ..d("dev:gpg", "GPG-sleutels", &[(Some(".gnupg"), Some("AppData/Roaming/gnupg"))])
    },
    DevDef {
        rechten: Rechten::Gewoon,
        kruis: Some(("De wachtwoordhulp wordt vertaald naar die van het nieuwe systeem.", "The credential helper is translated to the one of the new system.")),
        ..d("dev:git", "Git", &[z(".gitconfig"), z(".gitignore_global"), z(".gitignore"), z(".gitmessage"), z(".git-credentials"), z(".config/git")])
    },
    DevDef {
        // Wat een eigen onderdeel heeft (gh, gcloud, git) en instellingen van programma's (stroom A) niet dubbel.
        uitsluiten: &[],
        kruis: Some(("Programma's die ~/.config lezen vinden hun instellingen; andere zoeken op Windows elders.", "Tools that read ~/.config find their settings; others look elsewhere on Windows.")),
        ..d("dev:config", "Map .config", &[z(".config")])
    },
    DevDef { pakketten: Pakketten::Npm, ..d("dev:npm", "npm", &[z(".npmrc"), z(".yarnrc"), z(".yarnrc.yml")]) },
    DevDef {
        pakketten: Pakketten::Pipx,
        ..d("dev:pipx", "Python (pip en pipx)", &[(Some("Library/Application Support/pip"), Some("AppData/Roaming/pip")), z(".pypirc")])
    },
    DevDef { pakketten: Pakketten::Cargo, rechten: Rechten::Gewoon, ..d("dev:cargo", "Rust (cargo)", &[z(".cargo/config.toml"), z(".cargo/config"), z(".cargo/credentials.toml"), z(".cargo/credentials")]) },
    DevDef { pakketten: Pakketten::Homebrew, ..d("dev:homebrew", "Homebrew", &[]) },
    // Ingelogde CLI's.
    DevDef { sleutelhanger: &["gh:github.com"], ..d("dev:cli:gh", "GitHub CLI (gh)", &[(Some(".config/gh"), Some("AppData/Roaming/GitHub CLI"))]) },
    DevDef { uitsluiten: &["cli/cache"], rechten: Rechten::Geheim, ..d("dev:cli:aws", "AWS CLI", &[z(".aws")]) },
    DevDef { uitsluiten: &["logs", "virtenv"], ..d("dev:cli:gcloud", "Google Cloud CLI", &[(Some(".config/gcloud"), Some("AppData/Roaming/gcloud"))]) },
    DevDef {
        uitsluiten: &["logs", "commands", "telemetry", "cliextensions", "msal_token_cache.bin"],
        kruis: Some(("Op Windows is de inlog versleuteld aan dat apparaat; daar log je opnieuw in.", "On Windows the sign-in is tied to that device; sign in again there.")),
        ..d("dev:cli:azure", "Azure CLI", &[z(".azure")])
    },
    DevDef { sleutelhanger: &["Docker Credentials"], ..d("dev:cli:docker", "Docker", &[z(".docker/config.json"), z(".docker/contexts")]) },
    DevDef {
        uitsluiten: &["cache", "http-cache"],
        rechten: Rechten::Geheim,
        kruis: Some(("Werkt als de hulpprogramma's uit je config ook op het nieuwe systeem staan.", "Works if the helper tools from your config are on the new system too.")),
        ..d("dev:cli:kubectl", "Kubernetes (kubectl)", &[z(".kube")])
    },
    DevDef {
        uitsluiten: &["logs"],
        ..d("dev:cli:wrangler", "Cloudflare (wrangler)", &[(Some("Library/Preferences/.wrangler"), Some("AppData/Roaming/xdg.config/.wrangler")), z(".wrangler/config")])
    },
    DevDef { ..d("dev:cli:vercel", "Vercel CLI", &[(Some("Library/Application Support/com.vercel.cli"), Some("AppData/Roaming/xdg.data/com.vercel.cli"))]) },
    DevDef { ..d("dev:cli:railway", "Railway CLI", &[z(".railway")]) },
    DevDef { sleutelhanger: &["Supabase CLI"], ..d("dev:cli:supabase", "Supabase CLI", &[z(".supabase")]) },
    DevDef {
        uitsluiten: &["debug", "shell-snapshots", "statsig", "ide", "local", "telemetry", "downloads", "file-history", "plugins/cache", "plugins/marketplaces", "backups"],
        sleutelhanger: &["Claude Code-credentials"],
        ..d("dev:cli:claude", "Claude Code", &[z(".claude"), z(".claude.json")])
    },
    DevDef { rechten: Rechten::Geheim, ..d("dev:cli:netrc", "Inloggegevens .netrc", &[(Some(".netrc"), Some("_netrc"))]) },
    DevDef { uitsluiten: &["plugin-cache", "plugins"], ..d("dev:cli:terraform", "Terraform", &[(Some(".terraform.d"), Some("AppData/Roaming/terraform.d"))]) },
    DevDef { uitsluiten: &["bin"], ..d("dev:cli:fly", "Fly.io (flyctl)", &[z(".fly/config.yml")]) },
    DevDef { ..d("dev:cli:pulumi", "Pulumi", &[z(".pulumi/credentials.json"), z(".pulumi/workspaces")]) },
    DevDef { uitsluiten: &["log", "tmp"], ..d("dev:cli:codex", "Codex CLI", &[z(".codex")]) },
    DevDef { uitsluiten: &["tmp"], ..d("dev:cli:gemini", "Gemini CLI", &[z(".gemini")]) },
];

pub fn def(id: &str) -> Option<&'static DevDef> {
    DEV.iter().find(|x| x.id == id)
}

/// Uitsluitingen voor ~/.config: wat al een eigen onderdeel heeft, en mappen van
/// programma's met een eigen installatie (die horen bij stroom A of komen vanzelf terug).
const CONFIG_EIGEN: &[&str] = &["gh", "gcloud", "git", "raycast", "zed"];

fn kant(p: &(Option<&'static str>, Option<&'static str>), os: Os) -> Option<&'static str> {
    match os {
        Os::Mac => p.0,
        Os::Windows => p.1,
    }
}

/// Moet dit relatieve pad (binnen een meegenomen map) weg?
fn weg(def: &DevDef, rel: &Path) -> bool {
    let s = rel.to_string_lossy().replace('\\', "/");
    if def.id == "dev:config" && rel.components().count() >= 1 {
        if let Some(Component::Normal(eerste)) = rel.components().next() {
            if CONFIG_EIGEN.iter().any(|c| eerste == std::ffi::OsStr::new(c)) {
                return true;
            }
        }
    }
    // Claude Code: gespreksverslagen (vaak meer dan een gigabyte) en caches van plug-ins niet;
    // instellingen, geheugen, skills en eigen plug-ins wel.
    if def.id == "dev:cli:claude" && s.starts_with("projects/") && s.ends_with(".jsonl") {
        return true;
    }
    def.uitsluiten.iter().any(|u| {
        if u.contains('/') {
            s == *u || s.starts_with(&format!("{u}/"))
        } else {
            rel.components().any(|c| matches!(c, Component::Normal(n) if n == std::ffi::OsStr::new(u) || n.to_string_lossy().starts_with(".#lk")))
        }
    })
}

/// Onderdeel-filter: standaard wegwerpmappen, eigen uitsluitingen, geen sockets.
fn filter(def: &DevDef, rel: &Path, m: &fs::Metadata) -> bool {
    if !standaard_filter(rel, m) || weg(def, rel) {
        return false;
    }
    m.is_dir() || m.is_file() || m.file_type().is_symlink()
}

// ── pakketlijsten ──

fn shell(u: &dyn Uitvoerder, os: Os, regel: &str) -> Option<String> {
    let (p, a) = shell_opdracht(os, regel);
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    match u.draai(&p, &a, None) {
        Ok(r) if r.ok() => Some(r.tekst()),
        _ => None,
    }
}

fn heeft(u: &dyn Uitvoerder, os: Os, prog: &str) -> bool {
    let regel = match os {
        Os::Mac => format!("command -v {prog}"),
        Os::Windows => format!("where {prog}"),
    };
    shell(u, os, &regel).is_some_and(|t| !t.trim().is_empty())
}

pub fn pipx_mappen(thuis: &Path, os: Os) -> Vec<PathBuf> {
    match os {
        Os::Mac => vec![thuis.join(".local/pipx/venvs"), thuis.join(".local/share/pipx/venvs"), thuis.join("Library/Application Support/pipx/venvs")],
        Os::Windows => vec![thuis.join("pipx").join("venvs"), onder(thuis, "AppData/Local/pipx/pipx/venvs"), onder(thuis, ".local/pipx/venvs")],
    }
}

fn pipx_lijst(thuis: &Path, os: Os) -> Vec<String> {
    let mut s = BTreeSet::new();
    for m in pipx_mappen(thuis, os) {
        if let Ok(rd) = fs::read_dir(m) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    s.insert(e.file_name().to_string_lossy().into_owned());
                }
            }
        }
    }
    s.into_iter().filter(|n| veilige_naam(n)).collect()
}

fn cargo_lijst(thuis: &Path) -> Vec<String> {
    let Ok(data) = fs::read(thuis.join(".cargo").join(".crates2.json")) else { return vec![] };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&data) else { return vec![] };
    let mut s = BTreeSet::new();
    if let Some(o) = v.get("installs").and_then(|x| x.as_object()) {
        for k in o.keys() {
            if let Some(n) = k.split(' ').next() {
                s.insert(n.to_string());
            }
        }
    }
    s.into_iter().filter(|n| veilige_naam(n)).collect()
}

fn npm_lijst(u: &dyn Uitvoerder, os: Os) -> Vec<String> {
    let Some(t) = shell(u, os, "npm ls -g --depth=0 --json") else { return vec![] };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { return vec![] };
    v.get("dependencies")
        .and_then(|d| d.as_object())
        .map(|o| o.keys().filter(|k| !matches!(k.as_str(), "npm" | "corepack") && veilige_naam(k)).cloned().collect())
        .unwrap_or_default()
}

pub struct DevVerzamelaar;

impl Verzamelaar for DevVerzamelaar {
    fn naam(&self) -> &'static str {
        "ontwikkelaar"
    }

    fn scan(&self, omg: &Omgeving) -> Result<Vec<Onderdeel>> {
        let os = omg.apparaat.os;
        let mut uit = vec![];
        for def in DEV {
            let mut grootte = 0;
            let mut n = 0;
            let mut paden = 0;
            for p in def.paden {
                let Some(rel) = kant(p, os) else { continue };
                let pad = onder(&omg.thuis, rel);
                if pad.symlink_metadata().is_err() {
                    continue;
                }
                let (b, a) = grootte_van(&pad, &|r| weg(def, r));
                grootte += b;
                n += a;
                paden += 1;
            }
            let pakketten: Option<usize> = match def.pakketten {
                Pakketten::Pipx => Some(pipx_lijst(&omg.thuis, os).len()),
                Pakketten::Cargo => Some(cargo_lijst(&omg.thuis).len()),
                Pakketten::Npm => None, // de lijst komt bij het inpakken (vraagt npm zelf)
                Pakketten::Homebrew => (os == Os::Mac && heeft(omg.uitvoerder.as_ref(), os, "brew")).then_some(0),
                Pakketten::Geen => None,
            };
            let heeft_pakketten = pakketten.is_some_and(|x| x > 0) || (def.pakketten == Pakketten::Homebrew && pakketten.is_some());
            let npm_cache = def.pakketten == Pakketten::Npm && omg.thuis.join(".npm").is_dir();
            if paden == 0 && !heeft_pakketten && !npm_cache {
                continue;
            }
            let mut o = onderdeel(def.id, Soort::Ontwikkelaar, Tekst::new(def.naam, def.naam));
            o.grootte = grootte;
            o.aantal = (n > 0).then_some(n);
            let mut u = if n > 0 { Some(samen(aantal(n, ("bestand", "bestanden"), ("file", "files")), grootte_tekst(grootte))) } else { None };
            if let Some(k) = pakketten.filter(|k| *k > 0) {
                let t = aantal(k as u64, ("pakket", "pakketten"), ("package", "packages"));
                u = Some(match u {
                    Some(x) => samen(x, t),
                    None => t,
                });
            }
            if def.pakketten == Pakketten::Npm && u.is_none() {
                u = Some(Tekst::new("Globale pakketten", "Global packages"));
            }
            if def.pakketten == Pakketten::Homebrew {
                u = Some(Tekst::new("Lijst met formules; op de nieuwe Mac opnieuw geïnstalleerd", "List of formulae; reinstalled on the new Mac"));
                o.naar_windows = niet("Homebrew bestaat niet op Windows; je programma's komen via de catalogus.", "Homebrew does not exist on Windows; your apps come through the catalogue.");
            } else {
                let ander = match def.kruis {
                    Some((nl, en)) => deels(nl, en),
                    None => {
                        let mist = def.paden.iter().any(|p| kant(p, os).is_some() && kant(p, if os == Os::Mac { Os::Windows } else { Os::Mac }).is_none());
                        if mist {
                            deels("Niet alles heeft een vaste plek op het andere systeem.", "Not everything has a known place on the other system.")
                        } else {
                            Dekking::Volledig
                        }
                    }
                };
                match os {
                    Os::Mac => o.naar_windows = ander,
                    Os::Windows => o.naar_mac = ander,
                }
            }
            o.uitleg = u;
            if !def.sleutelhanger.is_empty() && os == Os::Mac {
                o.meta = json!({ "sleutelhanger": def.sleutelhanger });
            }
            uit.push(o);
        }
        Ok(uit)
    }

    fn inpakken(&self, o: &Onderdeel, pak: &mut dyn Inpakker, omg: &Omgeving) -> Result<OnderdeelInhoud> {
        let os = omg.apparaat.os;
        let def = def(&o.id).ok_or_else(|| anyhow::anyhow!("onbekend onderdeel {}", o.id))?;
        let mut paden = vec![];
        let mut rechten = serde_json::Map::new();
        let mut grootte = 0;
        for (i, p) in def.paden.iter().enumerate() {
            let Some(rel) = kant(p, os) else { continue };
            let bron = onder(&omg.thuis, rel);
            let Ok(m) = bron.symlink_metadata() else { continue };
            let doel = format!("p{i}");
            if m.is_dir() {
                grootte += pak.map(&doel, &bron, &|r, m| filter(def, r, m))?;
            } else if m.is_file() {
                pak.bestand(&doel, &bron)?;
                grootte += m.len();
            } else {
                continue;
            }
            paden.push(json!({ "i": i, "map": m.is_dir() }));
            if def.rechten == Rechten::Geheim {
                lees_rechten(&bron, &doel, def, &mut rechten);
            }
        }
        match def.pakketten {
            Pakketten::Npm => pak.gegevens("npm.json", &serde_json::to_vec(&npm_lijst(omg.uitvoerder.as_ref(), os))?)?,
            Pakketten::Pipx => pak.gegevens("pipx.json", &serde_json::to_vec(&pipx_lijst(&omg.thuis, os))?)?,
            Pakketten::Cargo => pak.gegevens("cargo.json", &serde_json::to_vec(&cargo_lijst(&omg.thuis))?)?,
            Pakketten::Homebrew => {
                if let Some(t) = shell(omg.uitvoerder.as_ref(), os, "brew bundle dump --file=- --force") {
                    pak.gegevens("Brewfile", t.as_bytes())?;
                }
            }
            Pakketten::Geen => {}
        }
        Ok(inhoud(o, "dev.bestanden", grootte, json!({ "paden": paden, "rechten": rechten, "sleutelhanger": def.sleutelhanger })))
    }
}

#[allow(unused_variables)]
fn lees_rechten(bron: &Path, doel: &str, def: &DevDef, uit: &mut serde_json::Map<String, serde_json::Value>) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for e in walkdir::WalkDir::new(bron).follow_links(false).into_iter().flatten() {
            let rel = e.path().strip_prefix(bron).unwrap_or(Path::new(""));
            if weg(def, rel) {
                continue;
            }
            if let Ok(m) = e.path().symlink_metadata() {
                if m.file_type().is_symlink() {
                    continue;
                }
                let sleutel = if rel.as_os_str().is_empty() { doel.to_string() } else { format!("{doel}/{}", rel.to_string_lossy()) };
                uit.insert(sleutel, json!(m.permissions().mode() & 0o7777));
            }
        }
    }
}

// ── neerzetten ──

/// Pas teksten in de ontvangen kopie aan voor het doel (thuismap, Mac- en Windows-opties).
fn pas_aan(pad: &Path, h: &Herstel, id: &str) {
    let bestanden: Vec<PathBuf> = if pad.is_dir() {
        walkdir::WalkDir::new(pad).follow_links(false).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect()
    } else {
        vec![pad.to_path_buf()]
    };
    let kruis = h.bron.os != h.doel.os;
    for f in bestanden {
        let Ok(m) = f.metadata() else { continue };
        if m.len() > 1_000_000 {
            continue;
        }
        let Ok(oud) = fs::read_to_string(&f) else { continue };
        let mut t = herschrijf_thuis(&oud, &h.bron.thuis, h.bron.os, &h.thuis, h.doel.os);
        let naam = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if kruis {
            match (id, naam.as_str()) {
                ("dev:git", _) => {
                    t = match h.doel.os {
                        Os::Windows => t.replace("helper = osxkeychain", "helper = manager"),
                        Os::Mac => t
                            .replace("helper = manager-core", "helper = osxkeychain")
                            .replace("helper = manager", "helper = osxkeychain")
                            .replace("helper = wincred", "helper = osxkeychain"),
                    };
                }
                ("dev:ssh", "config") if h.doel.os == Os::Windows && t.contains("UseKeychain") && !t.contains("IgnoreUnknown") => {
                    t = format!("IgnoreUnknown UseKeychain\n{t}");
                }
                ("dev:cli:docker", "config.json") => {
                    t = match h.doel.os {
                        Os::Windows => t.replace("\"osxkeychain\"", "\"wincred\""),
                        Os::Mac => t.replace("\"wincred\"", "\"osxkeychain\""),
                    };
                }
                ("dev:gpg", "gpg-agent.conf") => {
                    t = t.lines().map(|l| if l.trim_start().starts_with("pinentry-program") { format!("# {l}") } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
                }
                _ => {}
            }
        }
        if t != oud {
            let _ = fs::write(&f, t);
        }
    }
}

fn is_publiek(naam: &str) -> bool {
    naam.ends_with(".pub") || naam.starts_with("known_hosts") || naam == "config" || naam == "authorized_keys"
}

/// Zet rechten op het doel. Mac: uit de bundel (Mac-bron) of 700/600 (Windows-bron).
/// Windows: alleen jij mag de geheime bestanden lezen (icacls), anders weigert OpenSSH ze.
#[allow(unused_variables)]
fn zet_rechten(doel: &Path, sleutel: &str, rechten: &serde_json::Map<String, serde_json::Value>, bestond: bool, h: &mut Herstel) {
    match h.doel.os {
        Os::Mac => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let it: Vec<PathBuf> = walkdir::WalkDir::new(doel).follow_links(false).into_iter().flatten().map(|e| e.into_path()).collect();
                for p in it {
                    let Ok(m) = p.symlink_metadata() else { continue };
                    if m.file_type().is_symlink() {
                        continue;
                    }
                    let rel = p.strip_prefix(doel).unwrap_or(Path::new(""));
                    let k = if rel.as_os_str().is_empty() { sleutel.to_string() } else { format!("{sleutel}/{}", rel.to_string_lossy()) };
                    let naam = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    let modus = rechten.get(&k).and_then(|v| v.as_u64()).map(|x| x as u32).unwrap_or(if m.is_dir() {
                        0o700
                    } else if is_publiek(&naam) {
                        0o644
                    } else {
                        0o600
                    });
                    let oud = m.permissions().mode() & 0o7777;
                    if oud == modus {
                        continue;
                    }
                    if rel.as_os_str().is_empty() && bestond {
                        let o = format!("{oud:o}");
                        let ps = p.to_string_lossy().into_owned();
                        h.bij_terugdraaien("chmod", &[&o, &ps]);
                    }
                    let _ = fs::set_permissions(&p, fs::Permissions::from_mode(modus));
                }
            }
        }
        Os::Windows => {
            let gebruiker = h.doel.gebruiker.clone();
            let bestanden: Vec<PathBuf> = walkdir::WalkDir::new(doel).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect();
            for f in bestanden {
                let naam = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
                if is_publiek(&naam) {
                    continue;
                }
                let fs_ = super::gemeen::pad_tekst(&f, Os::Windows);
                let g = format!("{gebruiker}:F");
                let _ = h.uitvoerder.draai("icacls", &[&fs_, "/inheritance:r", "/grant:r", &g], None);
            }
        }
    }
}

fn lijst(map: &Path, naam: &str) -> Vec<String> {
    fs::read(map.join(naam)).ok().and_then(|d| serde_json::from_slice::<Vec<String>>(&d).ok()).unwrap_or_default().into_iter().filter(|n| veilige_naam(n)).collect()
}

fn installeer(h: &mut Herstel, u: &mut Uitkomst, prog: &str, namen: &[String], per_stuk: bool) {
    if namen.is_empty() {
        return;
    }
    let os = h.doel.os;
    let (inst, weg) = match prog {
        "npm" => ("npm install -g", "npm uninstall -g"),
        "pipx" => ("pipx install", "pipx uninstall"),
        _ => ("cargo install", "cargo uninstall"),
    };
    if !heeft(h.uitvoerder.as_ref(), os, prog) {
        u.status = Status::Deels;
        u.handmatig.push(Stap {
            tekst: Tekst::new(
                format!("Installeer {prog} en daarna je pakketten: {inst} {}", namen.join(" ")),
                format!("Install {prog} and then your packages: {inst} {}", namen.join(" ")),
            ),
            open: Some(match prog {
                "npm" => "https://nodejs.org/".into(),
                "pipx" => "https://pipx.pypa.io/".into(),
                _ => "https://rustup.rs/".into(),
            }),
            knop: Some(Tekst::new(format!("{prog} downloaden"), format!("Download {prog}"))),
        });
        return;
    }
    let groepen: Vec<Vec<String>> = if per_stuk { namen.iter().map(|n| vec![n.clone()]).collect() } else { vec![namen.to_vec()] };
    let (mut gelukt, mut mis) = (vec![], vec![]);
    for g in groepen {
        let regel = format!("{inst} {}", g.join(" "));
        if shell(h.uitvoerder.as_ref(), os, &regel).is_some() {
            let (p, a) = shell_opdracht(os, &format!("{weg} {}", g.join(" ")));
            let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
            h.bij_terugdraaien(&p, &a);
            gelukt.extend(g);
        } else {
            mis.extend(g);
        }
    }
    if !gelukt.is_empty() {
        u.regels.push(Tekst::new(format!("{prog}: {} geïnstalleerd", gelukt.join(", ")), format!("{prog}: installed {}", gelukt.join(", "))));
    }
    if !mis.is_empty() {
        u.status = Status::Deels;
        u.regels.push(Tekst::new(format!("{prog}: lukte niet: {}", mis.join(", ")), format!("{prog}: failed: {}", mis.join(", "))));
    }
}

fn homebrew(h: &mut Herstel, u: &mut Uitkomst, map: &Path) -> Result<()> {
    let Ok(bf) = fs::read_to_string(map.join("Brewfile")) else { return Ok(()) };
    if h.doel.os != Os::Mac {
        u.status = Status::Overgeslagen;
        u.regels.push(Tekst::new("Homebrew bestaat niet op Windows; je programma's komen via de catalogus.", "Homebrew does not exist on Windows; your apps come through the catalogue."));
        return Ok(());
    }
    let globaal = h.thuis.join(".Brewfile");
    g_schrijf(h, &globaal, bf.as_bytes())?;
    // Alleen kranen en formules: programma's (cask, App Store, VS Code) zet stroom A neer.
    let formules: String = bf.lines().filter(|l| l.starts_with("tap ") || l.starts_with("brew ")).map(|l| format!("{l}\n")).collect();
    let aantal_f = formules.lines().filter(|l| l.starts_with("brew ")).count();
    let os = h.doel.os;
    if !heeft(h.uitvoerder.as_ref(), os, "brew") {
        u.status = Status::Deels;
        u.handmatig.push(Stap {
            tekst: Tekst::new(
                "Installeer Homebrew en zet daarna je formules terug met: brew bundle --global",
                "Install Homebrew, then restore your formulae with: brew bundle --global",
            ),
            open: Some("https://brew.sh/".into()),
            knop: Some(Tekst::new("Homebrew installeren", "Install Homebrew")),
        });
        return Ok(());
    }
    let bestand = map.join("Brewfile.formules");
    fs::write(&bestand, formules)?;
    let voor: BTreeSet<String> = shell(h.uitvoerder.as_ref(), os, "brew list --formula -1").unwrap_or_default().lines().map(String::from).collect();
    let ok = shell(h.uitvoerder.as_ref(), os, &format!("brew bundle install --no-upgrade --file={}", sh_tekst(&bestand.to_string_lossy()))).is_some();
    let na: BTreeSet<String> = shell(h.uitvoerder.as_ref(), os, "brew list --formula -1").unwrap_or_default().lines().map(String::from).collect();
    let nieuw: Vec<String> = na.difference(&voor).filter(|n| veilige_naam(n)).cloned().collect();
    if !nieuw.is_empty() {
        let (p, a) = shell_opdracht(os, &format!("brew uninstall {}", nieuw.join(" ")));
        let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
        h.bij_terugdraaien(&p, &a);
    }
    if ok {
        u.regels.push(aantal(aantal_f as u64, ("formule van Homebrew staat klaar", "formules van Homebrew staan klaar"), ("Homebrew formula ready", "Homebrew formulae ready")));
    } else {
        u.status = Status::Deels;
        u.regels.push(Tekst::new("Niet alle formules lukten; probeer: brew bundle --global", "Not all formulae worked; try: brew bundle --global"));
    }
    Ok(())
}

pub struct DevHersteller;

impl Hersteller for DevHersteller {
    fn codes(&self) -> &'static [&'static str] {
        &["dev.bestanden"]
    }

    fn neerzetten(&self, inh: &OnderdeelInhoud, map: &Path, h: &mut Herstel) -> Result<Uitkomst> {
        let mut u = Uitkomst::gelukt(&inh.id);
        let Some(def) = def(&inh.id) else {
            anyhow::bail!("onbekend onderdeel {}", inh.id);
        };
        let rechten = inh.meta.get("rechten").and_then(|v| v.as_object()).cloned().unwrap_or_default();
        let (mut gezet, mut niet_hier) = (0u64, vec![]);
        for p in inh.meta.get("paden").and_then(|v| v.as_array()).cloned().unwrap_or_default() {
            let Some(i) = p.get("i").and_then(|v| v.as_u64()).map(|i| i as usize) else { continue };
            let Some(paar) = def.paden.get(i) else { continue };
            let sleutel = format!("p{i}");
            let bron = map.join(&sleutel);
            if bron.symlink_metadata().is_err() {
                continue;
            }
            let Some(rel) = kant(paar, h.doel.os) else {
                niet_hier.push(kant(paar, h.bron.os).unwrap_or_default().to_string());
                continue;
            };
            let doel = onder(&h.thuis, rel);
            let bestond = doel.exists();
            pas_aan(&bron, h, def.id);
            if bron.is_dir() {
                let (g, z) = g_voeg_samen(h, &bron, &doel)?;
                gezet += g + z;
            } else {
                g_plaats(h, &bron, &doel)?;
                gezet += 1;
            }
            if def.rechten == Rechten::Geheim || (h.doel.os == Os::Mac && !rechten.is_empty()) {
                zet_rechten(&doel, &sleutel, &rechten, bestond, h);
            }
        }
        if gezet > 0 {
            u.regels.push(aantal(gezet, ("bestand neergezet", "bestanden neergezet"), ("file copied", "files copied")));
        }
        if !niet_hier.is_empty() {
            u.status = Status::Deels;
            u.regels.push(Tekst::new(
                format!("Heeft geen vaste plek op dit systeem: {}", niet_hier.join(", ")),
                format!("Has no known place on this system: {}", niet_hier.join(", ")),
            ));
        }
        match def.pakketten {
            Pakketten::Npm => installeer(h, &mut u, "npm", &lijst(map, "npm.json"), false),
            Pakketten::Pipx => installeer(h, &mut u, "pipx", &lijst(map, "pipx.json"), true),
            Pakketten::Cargo => installeer(h, &mut u, "cargo", &lijst(map, "cargo.json"), true),
            Pakketten::Homebrew => homebrew(h, &mut u, map)?,
            Pakketten::Geen => {}
        }
        if !def.sleutelhanger.is_empty() && h.bron.os == Os::Mac {
            u.regels.push(Tekst::new(
                "De inlog uit de sleutelhanger komt mee met de sleutels; anders log je één keer opnieuw in",
                "The sign-in from the keychain comes with the keys; otherwise sign in once more",
            ));
        }
        if u.regels.is_empty() {
            u.regels.push(Tekst::new("Niets te doen", "Nothing to do"));
        }
        Ok(u)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uitsluiten() {
        let d = def("dev:config").unwrap();
        assert!(weg(d, Path::new("gh/hosts.yml")));
        assert!(!weg(d, Path::new("nvim/init.lua")));
        let a = def("dev:cli:aws").unwrap();
        assert!(weg(a, Path::new("cli/cache/x.json")));
        assert!(!weg(a, Path::new("credentials")));
    }

    #[test]
    fn ids_zijn_geldig() {
        for d in DEV {
            assert!(d.id.chars().all(|c| c.is_ascii_alphanumeric() || ":._-".contains(c)), "{}", d.id);
        }
    }
}
