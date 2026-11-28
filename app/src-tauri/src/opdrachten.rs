//! De opdrachten uit SPEC.md sectie 6, gekoppeld aan `verhuis_kern::werk`.
//!
//! Het zware werk draait in `spawn_blocking`: de kern is synchroon en meldt voortgang
//! via een `Klus`. Eén klus tegelijk; `annuleer` zet zijn stopvlag.
//!
//! Seintjes naar het scherm (`app.emit`): `voortgang`, `fout`, `ontvanger`,
//! `ontvanger_weg`, `verzonden`, `verbonden`, `ontvangen`, `nieuwe_code`.

use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tauri_plugin_dialog::DialogExt;
use verhuis_kern::crypto::InternetCode;
use verhuis_kern::model::{Apparaat, Onderdeel, Tekst, Voortgang};
use verhuis_kern::platform;
use verhuis_kern::route::{direct, internet::Relay};
use verhuis_kern::uitvoer::Echt;
use verhuis_kern::werk::{self, Klus};

type Antwoord<T> = Result<T, Tekst>;

/// Wat de app tussen opdrachten onthoudt.
#[derive(Default)]
struct Staat {
    scan: Option<werk::Scan>,
    /// Stopvlag van de lopende klus (versturen, ontvangen, neerzetten, scannen).
    stop: Option<Arc<AtomicBool>>,
    /// Stopvlag van het zoeken naar ontvangers.
    zoek_stop: Option<Arc<AtomicBool>>,
    /// Een ontvangst die op het oude apparaat wacht (houdt de poort open).
    wacht: Option<Arc<werk::DirectOntvangst>>,
}

fn staat() -> &'static Mutex<Staat> {
    static S: OnceLock<Mutex<Staat>> = OnceLock::new();
    S.get_or_init(|| Mutex::new(Staat::default()))
}

fn dit_apparaat() -> Apparaat {
    static A: OnceLock<Apparaat> = OnceLock::new();
    A.get_or_init(|| werk::apparaat(&Echt)).clone()
}

/// Is de systeemtaal Nederlands? Voor de beheerdersvraag en het verslag.
fn nl() -> bool {
    sys_locale::get_locale().map(|l| l.to_lowercase().starts_with("nl")).unwrap_or(false)
}

fn fout(e: anyhow::Error) -> Tekst {
    werk::als_tekst(&e)
}

fn intern(e: impl std::fmt::Display) -> Tekst {
    Tekst::new(format!("Er ging iets mis: {e}"), format!("Something went wrong: {e}"))
}

/// Een nieuwe klus met seintjes `voortgang` naar het scherm. Stopt een vorige niet:
/// het scherm start pas een nieuwe als de vorige klaar of gestopt is.
fn nieuwe_klus(app: &AppHandle) -> Klus {
    let a = app.clone();
    let klus = Klus::new(Arc::new(move |v: Voortgang| {
        let _ = a.emit("voortgang", v);
    }));
    staat().lock().unwrap().stop = Some(klus.stop.clone());
    klus
}

async fn op_achtergrond<T: Send + 'static>(f: impl FnOnce() -> Antwoord<T> + Send + 'static) -> Antwoord<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(intern)?
}

fn huidige_scan() -> Antwoord<werk::Scan> {
    staat().lock().unwrap().scan.clone().ok_or_else(|| {
        Tekst::new("Scan eerst wat er op dit apparaat staat.", "Scan this device first.")
    })
}

#[derive(Serialize)]
pub struct Toegang {
    pub volledige_schijftoegang: Option<bool>,
}

#[derive(Serialize)]
pub struct Internetcode {
    pub code: String,
    pub qr_svg: String,
}

#[derive(Serialize)]
pub struct Wachtcode {
    pub code: String,
    pub naam: String,
    pub adres: String,
}

#[derive(Serialize)]
pub struct Sessie {
    pub sessie: String,
}

#[derive(Serialize)]
pub struct Ontvangst {
    pub bron: Apparaat,
    pub onderdelen: Vec<Onderdeel>,
    pub sluit_eerst: Vec<String>,
    pub beheerder: bool,
}

#[derive(Serialize)]
pub struct Terug {
    pub fouten: Vec<String>,
}

#[tauri::command]
pub async fn apparaat() -> Antwoord<Apparaat> {
    op_achtergrond(|| Ok(dit_apparaat())).await
}

#[tauri::command]
pub async fn toegang() -> Antwoord<Toegang> {
    op_achtergrond(|| Ok(Toegang { volledige_schijftoegang: werk::volledige_schijftoegang(&dit_apparaat().thuis) })).await
}

#[tauri::command]
pub async fn open_toegang() -> Antwoord<()> {
    op_achtergrond(|| werk::open_toegang(&Echt).map_err(fout)).await
}

/// Start de app opnieuw, na het aanzetten van Volledige schijftoegang.
#[tauri::command]
pub fn herstart(app: AppHandle) {
    app.restart();
}

#[tauri::command]
pub async fn scan(app: AppHandle) -> Antwoord<serde_json::Value> {
    let klus = nieuwe_klus(&app);
    op_achtergrond(move || {
        let omg = werk::omgeving(&dit_apparaat());
        let s = werk::scan(&platform::verzamelaars(), &omg, &klus);
        let uit = s.voor_scherm();
        staat().lock().unwrap().scan = Some(s);
        Ok(uit)
    })
    .await
}

#[tauri::command]
pub async fn draaiende_apps(namen: Vec<String>) -> Antwoord<Vec<String>> {
    op_achtergrond(move || Ok(werk::draaiende_apps(&namen, &Echt))).await
}

#[tauri::command]
pub async fn sluit_apps(namen: Vec<String>) -> Antwoord<Vec<String>> {
    op_achtergrond(move || Ok(werk::sluit_apps(&namen, &Echt, Duration::from_secs(20)))).await
}

#[tauri::command]
pub async fn zoek_ontvangers(app: AppHandle) -> Antwoord<()> {
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut s = staat().lock().unwrap();
        if let Some(oud) = s.zoek_stop.take() {
            oud.store(true, Ordering::Relaxed);
        }
        s.zoek_stop = Some(stop.clone());
    }
    let zoeker = direct::Zoeker::start().map_err(fout)?;
    std::thread::spawn(move || {
        zoeker.zoek(&stop, &|b| match b {
            direct::Zoekbericht::Gevonden(g) => {
                let _ = app.emit("ontvanger", g);
            }
            direct::Zoekbericht::Weg(id) => {
                let _ = app.emit("ontvanger_weg", serde_json::json!({ "id": id }));
            }
        });
    });
    Ok(())
}

#[tauri::command]
pub async fn stop_zoeken() -> Antwoord<()> {
    if let Some(s) = staat().lock().unwrap().zoek_stop.take() {
        s.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// `ontvanger` is een id uit het seintje `ontvanger`, of "adres:poort".
#[tauri::command]
pub async fn verstuur_direct(app: AppHandle, ontvanger: String, code: String, keuze: Vec<String>) -> Antwoord<()> {
    let scan = huidige_scan()?;
    let klus = nieuwe_klus(&app);
    op_achtergrond(move || {
        let omg = werk::omgeving(&scan.apparaat);
        werk::verstuur_direct(
            &ontvanger,
            &code,
            &scan,
            &keuze,
            &platform::verzamelaars(),
            &omg,
            &klus,
            &werk::DirectOpties::default(),
        )
        .map_err(fout)
    })
    .await
}

#[tauri::command]
pub async fn verstuur_internet(app: AppHandle, keuze: Vec<String>) -> Antwoord<Internetcode> {
    let scan = huidige_scan()?;
    let relay = Relay::standaard().map_err(fout)?;
    let code = InternetCode::nieuw();
    let weergave = code.weergave();
    let antwoord = Internetcode { qr_svg: werk::qr_svg(&weergave), code: weergave };
    let klus = nieuwe_klus(&app);
    std::thread::spawn(move || {
        let omg = werk::omgeving(&scan.apparaat);
        match werk::verstuur_internet(&code, &relay, &scan, &keuze, &platform::verzamelaars(), &omg, &klus) {
            Ok(()) => {
                let _ = app.emit("verzonden", ());
            }
            Err(e) => {
                if !klus.gestopt() {
                    let _ = app.emit("fout", fout(e));
                }
            }
        }
    });
    Ok(antwoord)
}

#[tauri::command]
pub async fn verstuur_bestand(app: AppHandle, keuze: Vec<String>, pad: String, wachtwoord: String) -> Antwoord<()> {
    let scan = huidige_scan()?;
    let klus = nieuwe_klus(&app);
    op_achtergrond(move || {
        let omg = werk::omgeving(&scan.apparaat);
        werk::verstuur_bestand(&PathBuf::from(pad), &wachtwoord, &scan, &keuze, &platform::verzamelaars(), &omg, &klus)
            .map_err(fout)
    })
    .await
}

/// Vraagt waar het Hop-bestand moet komen. `None` als de gebruiker afbreekt.
#[tauri::command]
pub async fn kies_opslaan(app: AppHandle, naam: String) -> Antwoord<Option<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog()
        .file()
        .set_file_name(&naam)
        .add_filter("Hop", &["hop"])
        .save_file(move |p| {
            let _ = tx.send(p.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned()));
        });
    op_achtergrond(move || Ok(rx.recv().unwrap_or(None))).await
}

/// Vraagt welk Hop-bestand open moet. `None` als de gebruiker afbreekt.
#[tauri::command]
pub async fn kies_openen(app: AppHandle) -> Antwoord<Option<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog().file().add_filter("Hop", &["hop"]).pick_file(move |p| {
        let _ = tx.send(p.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned()));
    });
    op_achtergrond(move || Ok(rx.recv().unwrap_or(None))).await
}

#[tauri::command]
pub async fn ontvang_direct(app: AppHandle) -> Antwoord<Wachtcode> {
    // Een vorige wachtende ontvangst sluiten (nieuwe poort, nieuwe code).
    if let Some(stop) = staat().lock().unwrap().stop.take() {
        stop.store(true, Ordering::Relaxed);
    }
    let o = op_achtergrond(|| werk::DirectOntvangst::start(&dit_apparaat(), &werk::ontvangen_map(), true).map_err(fout))
        .await?;
    let o = Arc::new(o);
    let antwoord = Wachtcode { code: o.code(), naam: o.naam(), adres: o.adres() };
    let klus = nieuwe_klus(&app);
    staat().lock().unwrap().wacht = Some(o.clone());
    std::thread::spawn(move || {
        let a = app.clone();
        let uit = o.wacht(&klus, &move |g| match g {
            direct::Gebeurtenis::Verbonden { van } => {
                let _ = a.emit("verbonden", serde_json::json!({ "van": van }));
            }
            direct::Gebeurtenis::NieuweCode { code } => {
                let _ = a.emit("nieuwe_code", serde_json::json!({ "code": code }));
            }
            _ => {}
        });
        match uit {
            Ok(sessie) => {
                let _ = app.emit("ontvangen", serde_json::json!({ "sessie": sessie }));
            }
            Err(e) => {
                if !klus.gestopt() {
                    let _ = app.emit("fout", fout(e));
                }
            }
        }
        staat().lock().unwrap().wacht = None;
    });
    Ok(antwoord)
}

#[tauri::command]
pub async fn ontvang_internet(app: AppHandle, code: String) -> Antwoord<Sessie> {
    let klus = nieuwe_klus(&app);
    op_achtergrond(move || {
        let relay = Relay::standaard().map_err(fout)?;
        werk::ontvang_internet(&code, &relay, &werk::ontvangen_map(), &klus).map(|sessie| Sessie { sessie }).map_err(fout)
    })
    .await
}

#[tauri::command]
pub async fn ontvang_bestand(app: AppHandle, pad: String, wachtwoord: String) -> Antwoord<Sessie> {
    let klus = nieuwe_klus(&app);
    op_achtergrond(move || {
        werk::ontvang_bestand(&PathBuf::from(pad), &wachtwoord, &werk::ontvangen_map(), &klus)
            .map(|sessie| Sessie { sessie })
            .map_err(fout)
    })
    .await
}

#[tauri::command]
pub async fn ontvangst(sessie: String) -> Antwoord<Ontvangst> {
    op_achtergrond(move || {
        let map = werk::sessie_map(&sessie).map_err(fout)?;
        let o = werk::ontvangst(&map, &platform::herstellers()).map_err(fout)?;
        Ok(Ontvangst { bron: o.bron, onderdelen: o.onderdelen, sluit_eerst: o.sluit_eerst, beheerder: o.beheerder })
    })
    .await
}

#[tauri::command]
pub async fn neerzetten(app: AppHandle, sessie: String, keuze: Vec<String>) -> Antwoord<werk::Verslag> {
    let klus = nieuwe_klus(&app);
    op_achtergrond(move || {
        let doel = werk::Doel::echt(dit_apparaat(), &sessie, nl()).map_err(fout)?;
        werk::neerzetten(&sessie, &keuze, &platform::herstellers(), &doel, &klus).map_err(fout)
    })
    .await
}

#[tauri::command]
pub async fn terugdraaien(sessie: String) -> Antwoord<Terug> {
    op_achtergrond(move || {
        // Eerst dezelfde programma's dicht als bij het neerzetten: een browser die
        // daarna afsluit, schrijft anders zijn bestanden opnieuw over het origineel.
        if let Ok(map) = werk::sessie_map(&sessie) {
            if let Ok(o) = werk::ontvangst(&map, &platform::herstellers()) {
                let open = werk::sluit_apps(&o.sluit_eerst, &Echt, Duration::from_secs(20));
                if !open.is_empty() {
                    return Err(Tekst::new(
                        format!("Sluit eerst {} en probeer het dan opnieuw.", open.join(", ")),
                        format!("Close {} first, then try again.", open.join(", ")),
                    ));
                }
            }
        }
        werk::terugdraaien(&sessie, &Echt).map(|fouten| Terug { fouten }).map_err(fout)
    })
    .await
}

/// Bewaart het verslag als html en geeft het pad terug.
#[tauri::command]
pub async fn bewaar_verslag(sessie: String) -> Antwoord<String> {
    op_achtergrond(move || {
        werk::bewaar_verslag(&sessie, None, nl()).map(|p| p.to_string_lossy().into_owned()).map_err(fout)
    })
    .await
}

#[tauri::command]
pub async fn annuleer() -> Antwoord<()> {
    let mut s = staat().lock().unwrap();
    if let Some(stop) = s.stop.take() {
        stop.store(true, Ordering::Relaxed);
    }
    s.wacht = None;
    Ok(())
}

/// Opent een adres of bestand met het systeem.
#[tauri::command]
pub async fn open(adres: String) -> Antwoord<()> {
    op_achtergrond(move || werk::open_adres(&adres, &Echt).map_err(fout)).await
}

// ── Versie en zelf bijwerken ──

#[derive(Serialize)]
pub struct VersieInfo {
    pub versie: String,
}

#[derive(Serialize)]
pub struct UpdateInfo {
    pub versie: String,
    pub datum: Option<String>,
    /// Wat er nieuw is, uit de notities in latest.json (een json-lijst van `Tekst`).
    pub punten: Vec<Tekst>,
}

fn wachtende_update() -> &'static Mutex<Option<tauri_plugin_updater::Update>> {
    static U: OnceLock<Mutex<Option<tauri_plugin_updater::Update>>> = OnceLock::new();
    U.get_or_init(|| Mutex::new(None))
}

/// De updater, met een ander adres voor latest.json als `HOP_UPDATE_ADRES` gezet is
/// (alleen voor proeven; gebruikers hebben altijd https://hop.aaltun.nl/latest.json).
fn maak_updater(app: &AppHandle) -> anyhow::Result<tauri_plugin_updater::Updater> {
    use tauri_plugin_updater::UpdaterExt;
    let mut b = app.updater_builder();
    if let Ok(adres) = std::env::var("HOP_UPDATE_ADRES") {
        b = b.endpoints(vec![adres.parse()?])?;
    }
    Ok(b.build()?)
}

/// Proefstand voor de runner: zoek meteen een update, installeer hem en start opnieuw.
/// Schrijft wat er gebeurt naar `HOP_PROEF_LOG`. Alleen als `HOP_PROEF_BIJWERKEN=1`.
pub fn proef_bijwerken(app: AppHandle) {
    if std::env::var("HOP_PROEF_BIJWERKEN").ok().as_deref() != Some("1") {
        return;
    }
    let log = |r: &str| {
        if let Ok(p) = std::env::var("HOP_PROEF_LOG") {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                let _ = writeln!(f, "{r}");
            }
        }
    };
    log(&format!("gestart {}", app.package_info().version));
    tauri::async_runtime::spawn(async move {
        match zoek_update(app.clone()).await {
            Ok(Some(u)) => {
                log(&format!("gevonden {}", u.versie));
                if let Err(e) = installeer_update(app).await {
                    log(&format!("fout {}", e.nl));
                }
            }
            Ok(None) => log("geen update"),
            Err(e) => log(&format!("fout {}", e.nl)),
        }
    });
}

#[tauri::command]
pub async fn versie_info(app: AppHandle) -> Antwoord<VersieInfo> {
    Ok(VersieInfo { versie: app.package_info().version.to_string() })
}

/// Kijkt op hop.aaltun.nl of er een nieuwere versie is. `None` als dit de nieuwste is
/// of als er geen internet is (dat is geen fout voor de gebruiker).
#[tauri::command]
pub async fn zoek_update(app: AppHandle) -> Antwoord<Option<UpdateInfo>> {
    let Ok(updater) = maak_updater(&app) else { return Ok(None) };
    let Ok(Some(u)) = updater.check().await else { return Ok(None) };
    let punten: Vec<Tekst> = u
        .body
        .as_deref()
        .and_then(|b| serde_json::from_str(b).ok())
        .unwrap_or_else(|| u.body.clone().map(|b| vec![Tekst::new(b.clone(), b)]).unwrap_or_default());
    let info = UpdateInfo {
        versie: u.version.clone(),
        datum: u.date.map(|d| d.date().to_string()),
        punten,
    };
    *wachtende_update().lock().unwrap() = Some(u);
    Ok(Some(info))
}

/// Downloadt en installeert de gevonden versie (handtekening wordt gecontroleerd met
/// de publieke sleutel in tauri.conf.json) en start Hop daarna opnieuw.
#[tauri::command]
pub async fn installeer_update(app: AppHandle) -> Antwoord<()> {
    let u = wachtende_update().lock().unwrap().take().ok_or_else(|| {
        Tekst::new("Er staat geen nieuwe versie klaar.", "No new version is ready.")
    })?;
    let a = app.clone();
    let mut gedaan: u64 = 0;
    u.download_and_install(
        move |stuk, totaal| {
            gedaan += stuk as u64;
            let _ = a.emit("update_voortgang", serde_json::json!({ "gedaan": gedaan, "totaal": totaal.unwrap_or(0) }));
        },
        || {},
    )
    .await
    .map_err(|e| {
        Tekst::new(
            format!("Bijwerken lukte niet: {e}. Download de nieuwe versie op hop.aaltun.nl."),
            format!("Updating failed: {e}. Download the new version at hop.aaltun.nl."),
        )
    })?;
    app.restart();
}
