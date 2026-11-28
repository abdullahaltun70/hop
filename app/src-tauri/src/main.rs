//! De schil van Verhuis: één venster met het scherm uit `app/src`, en de brug naar de kern.

// Geen zwart opdrachtvenster achter de app op Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod opdrachten;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            opdrachten::apparaat,
            opdrachten::toegang,
            opdrachten::open_toegang,
            opdrachten::herstart,
            opdrachten::scan,
            opdrachten::draaiende_apps,
            opdrachten::sluit_apps,
            opdrachten::zoek_ontvangers,
            opdrachten::stop_zoeken,
            opdrachten::verstuur_direct,
            opdrachten::verstuur_internet,
            opdrachten::verstuur_bestand,
            opdrachten::kies_opslaan,
            opdrachten::kies_openen,
            opdrachten::ontvang_direct,
            opdrachten::ontvang_internet,
            opdrachten::ontvang_bestand,
            opdrachten::ontvangst,
            opdrachten::neerzetten,
            opdrachten::terugdraaien,
            opdrachten::bewaar_verslag,
            opdrachten::annuleer,
            opdrachten::open,
        ])
        .run(tauri::generate_context!())
        .expect("Verhuis kon niet starten");
}
