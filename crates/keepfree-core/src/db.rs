use crate::models::{
    AchievementGameSummary, AchievementPlatform, AchievementRecord, AchievementSyncStatus,
    AppSettings, GameRecord, GogOAuthSession, MatchStatus,
};
use crate::secrets::{delete_secret, load_secret, save_secret, KEY_GOG_OAUTH, KEY_STEAM_API_KEY};
use chrono::Utc;
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create DB directory: {}", e))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        #[cfg(unix)]
        if !path.exists() {
            use std::os::unix::fs::OpenOptionsExt;
            let _ = std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(path);
        }
        let conn = Connection::open(path).map_err(|e| format!("Failed to open SQLite DB: {}", e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA busy_timeout = 5000;
            PRAGMA cache_size = -512;
            PRAGMA mmap_size = 0;
            PRAGMA temp_store = FILE;

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS games (
                steam_appid INTEGER PRIMARY KEY,
                title TEXT NOT NULL,
                owned_on_steam INTEGER NOT NULL DEFAULT 0,
                on_wishlist INTEGER NOT NULL DEFAULT 0,
                on_gog_wishlist INTEGER NOT NULL DEFAULT 0,
                playtime_minutes INTEGER NOT NULL DEFAULT 0,
                steam_release_year INTEGER,
                steam_source TEXT NOT NULL DEFAULT 'unknown',
                steam_base_price REAL,
                steam_final_price REAL,
                steam_discount_percent INTEGER,
                steam_currency TEXT,
                steam_is_free INTEGER NOT NULL DEFAULT 0,
                steam_discount_end_at INTEGER,
                gog_id TEXT,
                gog_title TEXT,
                gog_slug TEXT,
                gog_url TEXT,
                gog_release_year INTEGER,
                gog_coming_soon INTEGER NOT NULL DEFAULT 0,
                gog_base_price REAL,
                gog_final_price REAL,
                gog_discount_percent INTEGER,
                gog_currency TEXT,
                match_status TEXT NOT NULL DEFAULT 'Unavailable',
                match_reason TEXT,
                owned_on_gog_auto INTEGER NOT NULL DEFAULT 0,
                owned_gog_id TEXT,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS overrides (
                steam_appid INTEGER PRIMARY KEY,
                manual_match_status TEXT,
                manual_owned_on_gog INTEGER,
                skipped INTEGER NOT NULL DEFAULT 0,
                manual_gog_url TEXT,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS achievement_summaries (
                platform TEXT NOT NULL,
                game_id TEXT NOT NULL,
                resolved_client_id TEXT,
                total_count INTEGER NOT NULL DEFAULT 0,
                unlocked_count INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'not_scanned',
                last_error TEXT,
                last_synced_at TEXT,
                PRIMARY KEY (platform, game_id)
            );

            CREATE TABLE IF NOT EXISTS achievements (
                platform TEXT NOT NULL,
                game_id TEXT NOT NULL,
                achievement_key TEXT NOT NULL,
                sort_order INTEGER NOT NULL DEFAULT 0,
                name TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                hidden INTEGER NOT NULL DEFAULT 0,
                unlocked INTEGER NOT NULL DEFAULT 0,
                unlocked_at INTEGER,
                rarity_pct REAL,
                icon_unlocked_url TEXT,
                icon_locked_url TEXT,
                PRIMARY KEY (platform, game_id, achievement_key)
            );
            ",
        )
        .map_err(|e| format!("Failed to initialize DB schema: {}", e))?;

        let _ = conn.execute(
            "ALTER TABLE games ADD COLUMN on_gog_wishlist INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE overrides ADD COLUMN skipped INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE overrides ADD COLUMN manual_gog_url TEXT",
            [],
        );
        let _ = conn.execute("ALTER TABLE games ADD COLUMN steam_base_price REAL", []);
        let _ = conn.execute("ALTER TABLE games ADD COLUMN steam_final_price REAL", []);
        let _ = conn.execute(
            "ALTER TABLE games ADD COLUMN steam_discount_percent INTEGER",
            [],
        );
        let _ = conn.execute("ALTER TABLE games ADD COLUMN steam_currency TEXT", []);
        let _ = conn.execute(
            "ALTER TABLE games ADD COLUMN steam_is_free INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE games ADD COLUMN steam_discount_end_at INTEGER",
            [],
        );
        let _ = conn.execute("ALTER TABLE games ADD COLUMN owned_gog_id TEXT", []);
        Ok(())
    }

    fn get_setting_raw(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        Ok(conn
            .query_row("SELECT value FROM settings WHERE key = ?1", params![key], |row| {
                row.get::<_, String>(0)
            })
            .ok())
    }

    fn set_setting_raw(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn delete_setting_raw(&self, key: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM settings WHERE key = ?1", params![key])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_settings(&self) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut settings = AppSettings::default();

        let mut stmt = conn
            .prepare("SELECT key, value FROM settings")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| e.to_string())?;

        for row in rows.flatten() {
            match row.0.as_str() {
                "steam_id_input" => settings.steam_id_input = row.1,
                "resolved_steam_id" => {
                    settings.resolved_steam_id = if row.1.is_empty() { None } else { Some(row.1) }
                }
                "steam_api_key" => {
                    if !row.1.trim().is_empty() {
                        settings.has_steam_api_key = true;
                        settings.steam_api_key = row.1;
                    }
                }
                "has_steam_api_key" => {
                    if row.1 == "1" || row.1 == "true" {
                        settings.has_steam_api_key = true;
                    }
                }
                "steam_path" => {
                    if !row.1.is_empty() {
                        settings.steam_path = row.1;
                    }
                }
                "heroic_library_path" => {
                    if !row.1.trim().is_empty() {
                        settings.heroic_library_path = row.1;
                    }
                }
                "gog_username" => settings.gog_username = row.1,
                "gog_oauth_connected" => {
                    if row.1 == "1" || row.1 == "true" {
                        settings.gog_oauth_connected = true;
                    }
                }
                "gog_oauth_username" => {
                    if !row.1.trim().is_empty() {
                        settings.gog_oauth_username = Some(row.1);
                    }
                }
                "gog_oauth_session" => {
                    if let Ok(sess) = serde_json::from_str::<GogOAuthSession>(&row.1) {
                        settings.gog_oauth_connected = !sess.refresh_token.is_empty()
                            || !sess.access_token.is_empty();
                        settings.gog_oauth_username = if sess.username.is_empty() {
                            Some(sess.user_id)
                        } else {
                            Some(sess.username)
                        };
                    }
                }
                "steam_cef_enabled" => {
                    settings.steam_cef_enabled = row.1 == "1" || row.1 == "true";
                }
                "use_local_fallbacks" => {
                    settings.use_local_fallbacks = row.1 == "1" || row.1 == "true";
                }
                "steam_web_owned_appids" => {
                    settings.steam_web_owned_count = row
                        .1
                        .split(',')
                        .filter(|s| !s.trim().is_empty())
                        .count();
                }
                "steam_web_wishlist_appids" => {
                    settings.steam_web_wishlist_count = row
                        .1
                        .split(',')
                        .filter(|s| !s.trim().is_empty())
                        .count();
                }
                "steam_country_code" => {
                    let cc = row.1.trim().to_ascii_uppercase();
                    if cc.len() == 2 && cc.chars().all(|c| c.is_ascii_alphabetic()) {
                        settings.steam_country_code = cc;
                    }
                }
                "last_sync_at" => {
                    settings.last_sync_at = if row.1.is_empty() { None } else { Some(row.1) }
                }
                _ => {}
            }
        }
        drop(stmt);

        // Load Steam Web API key from OS keyring (migrating legacy plaintext SQLite row if found).
        if let Ok(Some(kr_key)) = load_secret(KEY_STEAM_API_KEY) {
            if !kr_key.trim().is_empty() {
                settings.steam_api_key = kr_key;
                settings.has_steam_api_key = true;
            }
        } else if !settings.steam_api_key.trim().is_empty()
            && save_secret(KEY_STEAM_API_KEY, settings.steam_api_key.trim()).is_ok()
        {
            let _ = conn.execute("DELETE FROM settings WHERE key = 'steam_api_key'", []);
            let _ = conn.execute(
                "INSERT INTO settings (key, value) VALUES ('has_steam_api_key', '1')
                 ON CONFLICT(key) DO UPDATE SET value = '1'",
                [],
            );
        }

        // Reflect GOG OAuth presence from OS keyring if metadata wasn't written yet.
        if !settings.gog_oauth_connected {
            if let Ok(Some(raw)) = load_secret(KEY_GOG_OAUTH) {
                if let Ok(sess) = serde_json::from_str::<GogOAuthSession>(&raw) {
                    settings.gog_oauth_connected =
                        !sess.refresh_token.is_empty() || !sess.access_token.is_empty();
                    settings.gog_oauth_username = if sess.username.is_empty() {
                        Some(sess.user_id)
                    } else {
                        Some(sess.username)
                    };
                }
            }
        }
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let effective_api_key: String = if !settings.steam_api_key.trim().is_empty() {
            settings.steam_api_key.trim().to_string()
        } else if settings.has_steam_api_key {
            load_secret(KEY_STEAM_API_KEY)
                .ok()
                .flatten()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    conn.query_row(
                        "SELECT value FROM settings WHERE key = 'steam_api_key'",
                        [],
                        |row| row.get::<_, String>(0),
                    )
                    .unwrap_or_default()
                })
        } else {
            String::new()
        };

        let mut sqlite_api_key = "";
        let has_key_flag = if effective_api_key.is_empty() {
            let _ = delete_secret(KEY_STEAM_API_KEY);
            let _ = conn.execute("DELETE FROM settings WHERE key = 'steam_api_key'", []);
            "0"
        } else if save_secret(KEY_STEAM_API_KEY, &effective_api_key).is_ok() {
            let _ = conn.execute("DELETE FROM settings WHERE key = 'steam_api_key'", []);
            "1"
        } else {
            // Fallback for headless/minimal environments without an OS keyring daemon
            sqlite_api_key = effective_api_key.as_str();
            "1"
        };

        let pairs = [
            ("steam_id_input", settings.steam_id_input.as_str()),
            (
                "resolved_steam_id",
                settings.resolved_steam_id.as_deref().unwrap_or(""),
            ),
            ("has_steam_api_key", has_key_flag),
            ("steam_path", settings.steam_path.as_str()),
            ("heroic_library_path", settings.heroic_library_path.as_str()),
            ("gog_username", settings.gog_username.as_str()),
            (
                "steam_cef_enabled",
                if settings.steam_cef_enabled { "1" } else { "0" },
            ),
            (
                "use_local_fallbacks",
                if settings.use_local_fallbacks { "1" } else { "0" },
            ),
            (
                "steam_country_code",
                if settings.steam_country_code.trim().len() == 2 {
                    settings.steam_country_code.trim()
                } else {
                    "US"
                },
            ),
            (
                "last_sync_at",
                settings.last_sync_at.as_deref().unwrap_or(""),
            ),
        ];

        for (k, v) in pairs {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )
            .map_err(|e| e.to_string())?;
        }
        if !sqlite_api_key.is_empty() {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES ('steam_api_key', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![sqlite_api_key],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn save_gog_oauth(&self, session: &GogOAuthSession) -> Result<(), String> {
        let raw = serde_json::to_string(session).map_err(|e| e.to_string())?;
        let display_user = if session.username.is_empty() {
            session.user_id.as_str()
        } else {
            session.username.as_str()
        };
        self.set_setting_raw("gog_oauth_connected", "1")?;
        self.set_setting_raw("gog_oauth_username", display_user)?;
        if save_secret(KEY_GOG_OAUTH, &raw).is_ok() {
            // Remove any legacy plaintext token row from SQLite once persisted in OS keyring.
            let _ = self.delete_setting_raw("gog_oauth_session");
            Ok(())
        } else {
            // Fallback for headless/minimal environments without an OS keyring daemon.
            self.set_setting_raw("gog_oauth_session", &raw)
        }
    }

    pub fn load_gog_oauth(&self) -> Result<Option<GogOAuthSession>, String> {
        if let Ok(Some(raw)) = load_secret(KEY_GOG_OAUTH) {
            if !raw.trim().is_empty() {
                return serde_json::from_str::<GogOAuthSession>(&raw)
                    .map(Some)
                    .map_err(|e| format!("Corrupt GOG OAuth session in keyring: {}", e));
            }
        }
        let Some(raw) = self.get_setting_raw("gog_oauth_session")? else {
            return Ok(None);
        };
        if raw.trim().is_empty() {
            return Ok(None);
        }
        let sess = serde_json::from_str::<GogOAuthSession>(&raw)
            .map_err(|e| format!("Corrupt GOG OAuth session in DB: {}", e))?;
        // Auto-migrate legacy plaintext SQLite session to OS keyring.
        if save_secret(KEY_GOG_OAUTH, &raw).is_ok() {
            let display_user = if sess.username.is_empty() {
                sess.user_id.as_str()
            } else {
                sess.username.as_str()
            };
            let _ = self.set_setting_raw("gog_oauth_connected", "1");
            let _ = self.set_setting_raw("gog_oauth_username", display_user);
            let _ = self.delete_setting_raw("gog_oauth_session");
        }
        Ok(Some(sess))
    }

    pub fn clear_gog_oauth(&self) -> Result<(), String> {
        let _ = delete_secret(KEY_GOG_OAUTH);
        let _ = self.delete_setting_raw("gog_oauth_connected");
        let _ = self.delete_setting_raw("gog_oauth_username");
        self.delete_setting_raw("gog_oauth_session")
    }

    pub fn save_theme_json(&self, json: &str) -> Result<(), String> {
        self.set_setting_raw("theme_state_json", json)
    }

    pub fn load_theme_json(&self) -> Result<Option<String>, String> {
        self.get_setting_raw("theme_state_json")
    }

    pub fn save_web_owned_appids(&self, appids: &[u32]) -> Result<(), String> {
        let serialized: String = appids
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        self.set_setting_raw("steam_web_owned_appids", &serialized)
    }

    pub fn load_web_owned_appids(&self) -> Result<Vec<u32>, String> {
        self.load_u32_list_setting("steam_web_owned_appids")
    }

    pub fn save_web_wishlist_appids(&self, appids: &[u32]) -> Result<(), String> {
        let serialized: String = appids
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        self.set_setting_raw("steam_web_wishlist_appids", &serialized)
    }

    pub fn load_web_wishlist_appids(&self) -> Result<Vec<u32>, String> {
        self.load_u32_list_setting("steam_web_wishlist_appids")
    }

    fn load_u32_list_setting(&self, key: &str) -> Result<Vec<u32>, String> {
        let Some(raw) = self.get_setting_raw(key)? else {
            return Ok(Vec::new());
        };
        let mut ids: Vec<u32> = raw
            .split(',')
            .filter_map(|s| s.trim().parse::<u32>().ok())
            .filter(|&id| id > 0)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    }

    fn upsert_games_in_tx(
        tx: &rusqlite::Transaction<'_>,
        games: &[GameRecord],
        now: &str,
    ) -> Result<(), String> {
        let mut stmt = tx
            .prepare(
                "INSERT INTO games (
                    steam_appid, title, owned_on_steam, on_wishlist, on_gog_wishlist, playtime_minutes,
                    steam_release_year, steam_source,
                    steam_base_price, steam_final_price, steam_discount_percent, steam_currency,
                    steam_is_free, steam_discount_end_at,
                    gog_id, gog_title, gog_slug, gog_url, gog_release_year,
                    gog_coming_soon, gog_base_price, gog_final_price, gog_discount_percent,
                    gog_currency, match_status, match_reason, owned_on_gog_auto, owned_gog_id, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8,
                    ?9, ?10, ?11, ?12,
                    ?13, ?14,
                    ?15, ?16, ?17, ?18, ?19,
                    ?20, ?21, ?22, ?23,
                    ?24, ?25, ?26, ?27, ?28, ?29
                )
                ON CONFLICT(steam_appid) DO UPDATE SET
                    title = excluded.title,
                    owned_on_steam = excluded.owned_on_steam,
                    on_wishlist = CASE
                        WHEN excluded.steam_source = 'paste_import' THEN MAX(games.on_wishlist, excluded.on_wishlist)
                        ELSE excluded.on_wishlist
                    END,
                    on_gog_wishlist = excluded.on_gog_wishlist,
                    playtime_minutes = MAX(games.playtime_minutes, excluded.playtime_minutes),
                    steam_release_year = COALESCE(excluded.steam_release_year, games.steam_release_year),
                    steam_source = excluded.steam_source,
                    steam_base_price = excluded.steam_base_price,
                    steam_final_price = excluded.steam_final_price,
                    steam_discount_percent = excluded.steam_discount_percent,
                    steam_currency = excluded.steam_currency,
                    steam_is_free = excluded.steam_is_free,
                    steam_discount_end_at = excluded.steam_discount_end_at,
                    gog_id = excluded.gog_id,
                    gog_title = excluded.gog_title,
                    gog_slug = excluded.gog_slug,
                    gog_url = CASE
                        WHEN excluded.gog_url IS NOT NULL
                             AND excluded.gog_url = (SELECT manual_gog_url FROM overrides WHERE steam_appid = excluded.steam_appid)
                        THEN games.gog_url
                        ELSE excluded.gog_url
                    END,
                    gog_release_year = excluded.gog_release_year,
                    gog_coming_soon = excluded.gog_coming_soon,
                    gog_base_price = excluded.gog_base_price,
                    gog_final_price = excluded.gog_final_price,
                    gog_discount_percent = excluded.gog_discount_percent,
                    gog_currency = excluded.gog_currency,
                    match_status = excluded.match_status,
                    match_reason = excluded.match_reason,
                    owned_on_gog_auto = excluded.owned_on_gog_auto,
                    owned_gog_id = COALESCE(excluded.owned_gog_id, games.owned_gog_id),
                    updated_at = excluded.updated_at",
            )
            .map_err(|e| e.to_string())?;

        for g in games {
            stmt.execute(params![
                g.steam_appid,
                g.title,
                g.owned_on_steam as i32,
                g.on_wishlist as i32,
                g.on_gog_wishlist as i32,
                g.playtime_minutes,
                g.steam_release_year,
                g.steam_source,
                g.steam_base_price,
                g.steam_final_price,
                g.steam_discount_percent,
                g.steam_currency,
                g.steam_is_free as i32,
                g.steam_discount_end_at,
                g.gog_id,
                g.gog_title,
                g.gog_slug,
                g.gog_url,
                g.gog_release_year,
                g.gog_coming_soon as i32,
                g.gog_base_price,
                g.gog_final_price,
                g.gog_discount_percent,
                g.gog_currency,
                g.raw_match_status.as_str(),
                g.match_reason,
                g.owned_on_gog_auto as i32,
                g.owned_gog_id,
                now,
            ])
            .map_err(|e| format!("Failed to upsert game {}: {}", g.steam_appid, e))?;
        }
        Ok(())
    }

    pub fn upsert_games(&self, games: &[GameRecord]) -> Result<(), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        Self::upsert_games_in_tx(&tx, games, &now)?;
        tx.commit().map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE); PRAGMA shrink_memory;");
        Ok(())
    }

    pub fn replace_games(&self, games: &[GameRecord]) -> Result<(), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        tx.execute("DELETE FROM games", [])
            .map_err(|e| format!("Failed to clear stale games: {}", e))?;
        Self::upsert_games_in_tx(&tx, games, &now)?;
        tx.commit().map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA shrink_memory;");
        Ok(())
    }

    pub fn compute_sync_summary(
        &self,
        heroic_owned_matched: usize,
        warnings: Vec<String>,
    ) -> Result<crate::models::SyncSummary, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let (total, owned, wishlist, gog_avail, needs_review): (i64, i64, i64, i64, i64) = conn
            .query_row(
                "SELECT
                    COUNT(*),
                    COALESCE(SUM(CASE WHEN g.owned_on_steam != 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN g.on_wishlist != 0 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN COALESCE(o.manual_match_status, g.match_status) IN ('Exact', 'EditionOrBundle') THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN COALESCE(o.manual_match_status, g.match_status) = 'NeedsReview' THEN 1 ELSE 0 END), 0)
                FROM games g
                LEFT JOIN overrides o ON g.steam_appid = o.steam_appid",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )
            .map_err(|e| e.to_string())?;

        Ok(crate::models::SyncSummary {
            total_games: total.max(0) as usize,
            owned_count: owned.max(0) as usize,
            wishlist_count: wishlist.max(0) as usize,
            gog_available_count: gog_avail.max(0) as usize,
            needs_review_count: needs_review.max(0) as usize,
            heroic_owned_matched,
            warnings,
        })
    }

    pub fn list_games(&self) -> Result<Vec<GameRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT
                    g.steam_appid, g.title, g.owned_on_steam, g.on_wishlist, g.on_gog_wishlist, g.playtime_minutes,
                    g.steam_release_year, g.steam_source,
                    g.gog_id, g.gog_title, g.gog_slug, g.gog_url, g.gog_release_year,
                    g.gog_coming_soon, g.gog_base_price, g.gog_final_price, g.gog_discount_percent,
                    g.gog_currency, g.match_status, g.match_reason, g.owned_on_gog_auto, g.updated_at,
                    o.manual_match_status, o.manual_owned_on_gog,
                    COALESCE(o.skipped, 0), o.manual_gog_url,
                    g.steam_base_price, g.steam_final_price, g.steam_discount_percent,
                    g.steam_currency, COALESCE(g.steam_is_free, 0), g.steam_discount_end_at,
                    g.owned_gog_id
                FROM games g
                LEFT JOIN overrides o ON g.steam_appid = o.steam_appid
                ORDER BY g.title COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                let raw_status = MatchStatus::from_db_str(&row.get::<_, String>(18)?);
                let manual_status_str: Option<String> = row.get(22)?;
                let manual_match_override = manual_status_str.as_deref().map(MatchStatus::from_db_str);
                let effective_status = manual_match_override.unwrap_or(raw_status);

                let owned_on_gog_auto = row.get::<_, i32>(20)? != 0;
                let manual_owned_int: Option<i32> = row.get(23)?;
                let manual_owned_on_gog = manual_owned_int.map(|v| v != 0);
                let owned_on_gog = manual_owned_on_gog.unwrap_or(owned_on_gog_auto);

                let skipped = row.get::<_, i32>(24)? != 0;
                let manual_gog_url: Option<String> = row.get(25)?;
                let raw_gog_url: Option<String> = row.get(11)?;
                let effective_gog_url = manual_gog_url
                    .as_ref()
                    .filter(|s| !s.trim().is_empty())
                    .cloned()
                    .or(raw_gog_url);

                Ok(GameRecord {
                    steam_appid: row.get(0)?,
                    title: row.get(1)?,
                    owned_on_steam: row.get::<_, i32>(2)? != 0,
                    on_wishlist: row.get::<_, i32>(3)? != 0,
                    on_gog_wishlist: row.get::<_, i32>(4)? != 0,
                    playtime_minutes: row.get(5)?,
                    steam_release_year: row.get(6)?,
                    steam_source: row.get(7)?,
                    steam_base_price: row.get(26)?,
                    steam_final_price: row.get(27)?,
                    steam_discount_percent: row.get(28)?,
                    steam_currency: row.get(29)?,
                    steam_is_free: row.get::<_, i32>(30)? != 0,
                    steam_discount_end_at: row.get(31)?,
                    gog_id: row.get(8)?,
                    gog_title: row.get(9)?,
                    gog_slug: row.get(10)?,
                    gog_url: effective_gog_url,
                    gog_release_year: row.get(12)?,
                    gog_coming_soon: row.get::<_, i32>(13)? != 0,
                    gog_base_price: row.get(14)?,
                    gog_final_price: row.get(15)?,
                    gog_discount_percent: row.get(16)?,
                    gog_currency: row.get(17)?,
                    raw_match_status: raw_status,
                    match_status: effective_status,
                    match_reason: row.get(19)?,
                    manual_match_override,
                    owned_on_gog_auto,
                    manual_owned_on_gog,
                    owned_on_gog,
                    owned_gog_id: row.get(32)?,
                    skipped,
                    manual_gog_url,
                    updated_at: row.get(21)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut games = Vec::new();
        for r in rows {
            games.push(r.map_err(|e| e.to_string())?);
        }
        Ok(games)
    }

    pub fn set_match_override(
        &self,
        steam_appid: u32,
        status: Option<MatchStatus>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        let status_str = status.map(|s| s.as_str().to_string());

        conn.execute(
            "INSERT INTO overrides (steam_appid, manual_match_status, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(steam_appid) DO UPDATE SET
                manual_match_status = excluded.manual_match_status,
                updated_at = excluded.updated_at",
            params![steam_appid, status_str, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_manual_gog_override(
        &self,
        steam_appid: u32,
        status: Option<MatchStatus>,
        gog_url: Option<String>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        let status_str = status.map(|s| s.as_str().to_string());
        let clean_url = gog_url
            .map(|u| u.trim().to_string())
            .filter(|u| !u.is_empty());

        conn.execute(
            "INSERT INTO overrides (steam_appid, manual_match_status, manual_gog_url, updated_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(steam_appid) DO UPDATE SET
                manual_match_status = excluded.manual_match_status,
                manual_gog_url = excluded.manual_gog_url,
                updated_at = excluded.updated_at",
            params![steam_appid, status_str, clean_url, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_owned_on_gog_override(
        &self,
        steam_appid: u32,
        owned: Option<bool>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();
        let owned_int = owned.map(|b| b as i32);

        conn.execute(
            "INSERT INTO overrides (steam_appid, manual_owned_on_gog, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(steam_appid) DO UPDATE SET
                manual_owned_on_gog = excluded.manual_owned_on_gog,
                updated_at = excluded.updated_at",
            params![steam_appid, owned_int, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn set_skipped(&self, steam_appid: u32, skipped: bool) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let now = Utc::now().to_rfc3339();

        conn.execute(
            "INSERT INTO overrides (steam_appid, skipped, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(steam_appid) DO UPDATE SET
                skipped = excluded.skipped,
                updated_at = excluded.updated_at",
            params![steam_appid, skipped as i32, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_games(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM games", [])
            .map_err(|e| e.to_string())?;
        let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); PRAGMA shrink_memory;");
        Ok(())
    }

    pub fn list_achievement_summaries(
        &self,
        platform: AchievementPlatform,
    ) -> Result<Vec<AchievementGameSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT platform, game_id, resolved_client_id, total_count, unlocked_count,
                        status, last_error, last_synced_at
                 FROM achievement_summaries
                 WHERE platform = ?1",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![platform.as_str()], |row| {
                Ok(AchievementGameSummary {
                    platform: AchievementPlatform::from_db_str(&row.get::<_, String>(0)?),
                    game_id: row.get(1)?,
                    resolved_client_id: row.get(2)?,
                    total_count: row.get::<_, i64>(3)?.max(0) as u32,
                    unlocked_count: row.get::<_, i64>(4)?.max(0) as u32,
                    status: AchievementSyncStatus::from_db_str(&row.get::<_, String>(5)?),
                    last_error: row.get(6)?,
                    last_synced_at: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn get_achievement_summary(
        &self,
        platform: AchievementPlatform,
        game_id: &str,
    ) -> Result<Option<AchievementGameSummary>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let res = conn.query_row(
            "SELECT platform, game_id, resolved_client_id, total_count, unlocked_count,
                    status, last_error, last_synced_at
             FROM achievement_summaries
             WHERE platform = ?1 AND game_id = ?2",
            params![platform.as_str(), game_id],
            |row| {
                Ok(AchievementGameSummary {
                    platform: AchievementPlatform::from_db_str(&row.get::<_, String>(0)?),
                    game_id: row.get(1)?,
                    resolved_client_id: row.get(2)?,
                    total_count: row.get::<_, i64>(3)?.max(0) as u32,
                    unlocked_count: row.get::<_, i64>(4)?.max(0) as u32,
                    status: AchievementSyncStatus::from_db_str(&row.get::<_, String>(5)?),
                    last_error: row.get(6)?,
                    last_synced_at: row.get(7)?,
                })
            },
        );
        match res {
            Ok(s) => Ok(Some(s)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn list_game_achievements(
        &self,
        platform: AchievementPlatform,
        game_id: &str,
    ) -> Result<Vec<AchievementRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT platform, game_id, achievement_key, sort_order, name, description,
                        hidden, unlocked, unlocked_at, rarity_pct, icon_unlocked_url, icon_locked_url
                 FROM achievements
                 WHERE platform = ?1 AND game_id = ?2
                 ORDER BY sort_order ASC, name COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![platform.as_str(), game_id], |row| {
                Ok(AchievementRecord {
                    platform: AchievementPlatform::from_db_str(&row.get::<_, String>(0)?),
                    game_id: row.get(1)?,
                    achievement_key: row.get(2)?,
                    sort_order: row.get::<_, i64>(3)?.max(0) as u32,
                    name: row.get(4)?,
                    description: row.get(5)?,
                    hidden: row.get::<_, i32>(6)? != 0,
                    unlocked: row.get::<_, i32>(7)? != 0,
                    unlocked_at: row.get(8)?,
                    rarity_pct: row.get::<_, Option<f64>>(9)?.map(|v| v as f32),
                    icon_unlocked_url: row.get(10)?,
                    icon_locked_url: row.get(11)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn save_game_achievements(
        &self,
        summary: &AchievementGameSummary,
        items: &[AchievementRecord],
    ) -> Result<(), String> {
        let mut conn = self.conn.lock().map_err(|e| e.to_string())?;
        let tx = conn.transaction().map_err(|e| e.to_string())?;

        let replace_items = matches!(
            summary.status,
            AchievementSyncStatus::Ok | AchievementSyncStatus::NoAchievements
        );

        if replace_items {
            tx.execute(
                "INSERT INTO achievement_summaries (
                    platform, game_id, resolved_client_id, total_count, unlocked_count,
                    status, last_error, last_synced_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(platform, game_id) DO UPDATE SET
                    resolved_client_id = COALESCE(excluded.resolved_client_id, achievement_summaries.resolved_client_id),
                    total_count = excluded.total_count,
                    unlocked_count = excluded.unlocked_count,
                    status = excluded.status,
                    last_error = excluded.last_error,
                    last_synced_at = excluded.last_synced_at",
                params![
                    summary.platform.as_str(),
                    summary.game_id,
                    summary.resolved_client_id,
                    summary.total_count,
                    summary.unlocked_count,
                    summary.status.as_str(),
                    summary.last_error,
                    summary.last_synced_at,
                ],
            )
            .map_err(|e| e.to_string())?;

            tx.execute(
                "DELETE FROM achievements WHERE platform = ?1 AND game_id = ?2",
                params![summary.platform.as_str(), summary.game_id],
            )
            .map_err(|e| e.to_string())?;

            let mut stmt = tx
                .prepare(
                    "INSERT INTO achievements (
                        platform, game_id, achievement_key, sort_order, name, description,
                        hidden, unlocked, unlocked_at, rarity_pct, icon_unlocked_url, icon_locked_url
                    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                )
                .map_err(|e| e.to_string())?;

            for a in items {
                stmt.execute(params![
                    a.platform.as_str(),
                    a.game_id,
                    a.achievement_key,
                    a.sort_order,
                    a.name,
                    a.description,
                    a.hidden as i32,
                    a.unlocked as i32,
                    a.unlocked_at,
                    a.rarity_pct.map(|r| r as f64),
                    a.icon_unlocked_url,
                    a.icon_locked_url,
                ])
                .map_err(|e| e.to_string())?;
            }
        } else {
            // Preserve previously cached Ok items/counts on transient errors while recording last_error
            tx.execute(
                "INSERT INTO achievement_summaries (
                    platform, game_id, resolved_client_id, total_count, unlocked_count,
                    status, last_error, last_synced_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                ON CONFLICT(platform, game_id) DO UPDATE SET
                    status = CASE
                        WHEN achievement_summaries.status = 'ok' THEN achievement_summaries.status
                        ELSE excluded.status
                    END,
                    last_error = excluded.last_error,
                    last_synced_at = excluded.last_synced_at",
                params![
                    summary.platform.as_str(),
                    summary.game_id,
                    summary.resolved_client_id,
                    summary.total_count,
                    summary.unlocked_count,
                    summary.status.as_str(),
                    summary.last_error,
                    summary.last_synced_at,
                ],
            )
            .map_err(|e| e.to_string())?;
        }

        tx.commit().map_err(|e| e.to_string())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_overrides_and_oauth_persist() {
        let tmp = std::env::temp_dir().join(format!(
            "keepfree_core_db_test_{}.sqlite",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&tmp);
        let db = Database::open(&tmp).unwrap();

        let game = GameRecord {
            steam_appid: 367520,
            title: "Hollow Knight".to_string(),
            owned_on_steam: true,
            on_wishlist: false,
            on_gog_wishlist: false,
            playtime_minutes: 600,
            steam_release_year: Some(2017),
            steam_source: "api".to_string(),
            steam_base_price: Some(14.99),
            steam_final_price: Some(7.49),
            steam_discount_percent: Some(50),
            steam_currency: Some("USD".to_string()),
            steam_is_free: false,
            steam_discount_end_at: None,
            gog_id: None,
            gog_title: None,
            gog_slug: None,
            gog_url: None,
            gog_release_year: None,
            gog_coming_soon: false,
            gog_base_price: None,
            gog_final_price: None,
            gog_discount_percent: None,
            gog_currency: None,
            raw_match_status: MatchStatus::Unavailable,
            match_status: MatchStatus::Unavailable,
            match_reason: None,
            manual_match_override: None,
            owned_on_gog_auto: false,
            manual_owned_on_gog: None,
            owned_on_gog: false,
            owned_gog_id: None,
            skipped: false,
            manual_gog_url: None,
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };

        db.upsert_games(std::slice::from_ref(&game)).unwrap();
        db.set_manual_gog_override(
            367520,
            Some(MatchStatus::Exact),
            Some("https://www.gog.com/en/game/hollow_knight".to_string()),
        )
        .unwrap();
        db.set_skipped(367520, true).unwrap();
        db.set_owned_on_gog_override(367520, Some(true)).unwrap();
        db.upsert_games(&[game]).unwrap();

        let loaded = db.list_games().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].match_status, MatchStatus::Exact);
        assert!(loaded[0].skipped);
        assert!(loaded[0].owned_on_gog);

        let sess = GogOAuthSession {
            user_id: "12345".into(),
            username: "player".into(),
            access_token: "SECRET_ACCESS".into(),
            refresh_token: "SECRET_REFRESH".into(),
            expires_at: 2_000_000_000,
        };
        assert!(!format!("{sess:?}").contains("SECRET_ACCESS"));
        db.save_gog_oauth(&sess).unwrap();
        assert_eq!(db.load_gog_oauth().unwrap(), Some(sess));
        let s = db.load_settings().unwrap();
        assert!(s.gog_oauth_connected);
        assert_eq!(s.gog_oauth_username.as_deref(), Some("player"));
        db.clear_gog_oauth().unwrap();
        assert_eq!(db.load_gog_oauth().unwrap(), None);

        // Verify strict platform isolation for achievements on the same numeric game_id
        let steam_sum = AchievementGameSummary {
            platform: AchievementPlatform::Steam,
            game_id: "367520".into(),
            resolved_client_id: None,
            total_count: 1,
            unlocked_count: 1,
            status: AchievementSyncStatus::Ok,
            last_error: None,
            last_synced_at: Some("2026-01-01T00:00:00Z".into()),
        };
        let steam_item = AchievementRecord {
            platform: AchievementPlatform::Steam,
            game_id: "367520".into(),
            achievement_key: "ACH_1".into(),
            sort_order: 0,
            name: "Steam Ach".into(),
            description: "Desc".into(),
            hidden: false,
            unlocked: true,
            unlocked_at: Some(1700000000),
            rarity_pct: Some(12.5),
            icon_unlocked_url: None,
            icon_locked_url: None,
        };
        let gog_sum = AchievementGameSummary {
            platform: AchievementPlatform::Gog,
            game_id: "367520".into(),
            resolved_client_id: Some("367520".into()),
            total_count: 1,
            unlocked_count: 0,
            status: AchievementSyncStatus::Ok,
            last_error: None,
            last_synced_at: Some("2026-01-01T00:00:00Z".into()),
        };
        let gog_item = AchievementRecord {
            platform: AchievementPlatform::Gog,
            game_id: "367520".into(),
            achievement_key: "ACH_1".into(),
            sort_order: 0,
            name: "GOG Ach".into(),
            description: "Desc".into(),
            hidden: true,
            unlocked: false,
            unlocked_at: None,
            rarity_pct: Some(4.0),
            icon_unlocked_url: None,
            icon_locked_url: None,
        };
        db.save_game_achievements(&steam_sum, &[steam_item]).unwrap();
        db.save_game_achievements(&gog_sum, &[gog_item]).unwrap();

        let loaded_steam = db.list_game_achievements(AchievementPlatform::Steam, "367520").unwrap();
        let loaded_gog = db.list_game_achievements(AchievementPlatform::Gog, "367520").unwrap();
        assert_eq!(loaded_steam.len(), 1);
        assert_eq!(loaded_steam[0].name, "Steam Ach");
        assert_eq!(loaded_gog.len(), 1);
        assert_eq!(loaded_gog[0].name, "GOG Ach");
        assert_eq!(db.list_achievement_summaries(AchievementPlatform::Steam).unwrap().len(), 1);
        assert_eq!(db.list_achievement_summaries(AchievementPlatform::Gog).unwrap().len(), 1);

        let _ = std::fs::remove_file(&tmp);
    }
}
