pub mod commands;
pub mod db;
pub mod export;
pub mod gog;
pub mod matcher;
pub mod models;
pub mod steam;

use commands::AppState;
use db::Database;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data directory");
            let db_path = data_dir.join("keepfree.db");
            if !db_path.exists() {
                let legacy_candidates = [
                    data_dir.join("game_library_sorter.db"),
                    data_dir
                        .parent()
                        .map(|p| p.join("com.miguel.gamelibrarysorter").join("game_library_sorter.db"))
                        .unwrap_or_default(),
                ];
                for legacy in legacy_candidates {
                    if legacy.is_file() {
                        if let Some(parent) = db_path.parent() {
                            let _ = std::fs::create_dir_all(parent);
                        }
                        if std::fs::copy(&legacy, &db_path).is_ok() {
                            break;
                        }
                    }
                }
            }
            let db = Database::open(&db_path).expect("Failed to initialize SQLite database");
            app.manage(AppState::new(db));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_games,
            commands::get_settings,
            commands::save_settings,
            commands::detect_local_steam_accounts,
            commands::detect_local_gog_library,
            commands::sync_library,
            commands::refresh_deals,
            commands::import_pasted_games,
            commands::set_match_override,
            commands::set_manual_gog_override,
            commands::toggle_owned_on_gog,
            commands::toggle_skipped,
            commands::export_report,
            commands::export_report_to_desktop,
            commands::clear_library,
            commands::open_steam_login,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
