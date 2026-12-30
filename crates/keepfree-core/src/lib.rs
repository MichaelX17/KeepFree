pub mod db;
pub mod export;
pub mod gog;
pub mod login_helper;
pub mod matcher;
pub mod models;
pub mod secrets;
pub mod service;
pub mod steam;

use std::path::PathBuf;

/// Resolves the SQLite database path matching Tauri's `com.miguel.keepfree` app data directory,
/// migrating legacy `game_library_sorter.db` files on first launch if needed.
pub fn default_db_path() -> Result<PathBuf, String> {
    let base = dirs::data_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "Failed to resolve system data directory".to_string())?;
    let data_dir = base.join("com.miguel.keepfree");
    let db_path = data_dir.join("keepfree.db");

    if !db_path.exists() {
        let legacy_candidates = [
            data_dir.join("game_library_sorter.db"),
            base.join("com.miguel.gamelibrarysorter")
                .join("game_library_sorter.db"),
        ];
        for legacy in legacy_candidates {
            if legacy.is_file() {
                let _ = std::fs::create_dir_all(&data_dir);
                if std::fs::copy(&legacy, &db_path).is_ok() {
                    break;
                }
            }
        }
    }

    Ok(db_path)
}
