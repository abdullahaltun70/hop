//! De schil van Hop: één venster met het scherm uit `app/src`, en de brug naar de kern.

// Geen zwart opdrachtvenster achter de app op Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod opdrachten;

fn main() {
    tauri::Builder::default()
        // Eén Hop tegelijk: een tweede start brengt het open venster naar voren.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            opdrachten::proef_bijwerken(app.handle().clone());
            // Nieuwste app-catalogus van de site op de achtergrond; zonder internet
            // blijft de ingebakken versie staan.
            std::thread::spawn(|| {
                let _ = verhuis_kern::catalogus::ververs_van_site();
            });
            Ok(())
        })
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
            opdrachten::versie_info,
            opdrachten::zoek_update,
            opdrachten::installeer_update,
        ])
        .run(tauri::generate_context!())
        .expect("Hop kon niet starten");
}
