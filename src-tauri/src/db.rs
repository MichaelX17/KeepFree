use crate::models::{AppSettings, GameRecord, MatchStatus};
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
            ",
        )
        .map_err(|e| format!("Failed to initialize DB schema: {}", e))?;

        // Migrate existing databases cleanly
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
                    settings.has_steam_api_key = !row.1.trim().is_empty();
                    settings.steam_api_key = row.1;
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
                "use_local_fallbacks" => settings.use_local_fallbacks = row.1 == "1" || row.1 == "true",
                "steam_web_owned_appids" => {
                    settings.steam_web_owned_count = row
                        .1
                        .split(',')
                        .filter(|s| !s.trim().is_empty())
                        .count();
                }
                "last_sync_at" => {
                    settings.last_sync_at = if row.1.is_empty() { None } else { Some(row.1) }
                }
                _ => {}
            }
        }
        Ok(settings)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let effective_api_key: String = if !settings.steam_api_key.trim().is_empty() {
            settings.steam_api_key.trim().to_string()
        } else if settings.has_steam_api_key {
            // Preserve existing stored API key when UI sends masked empty string
            conn.query_row(
                "SELECT value FROM settings WHERE key = 'steam_api_key'",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap_or_default()
        } else {
            String::new()
        };

        let pairs = [
            ("steam_id_input", settings.steam_id_input.as_str()),
            (
                "resolved_steam_id",
                settings.resolved_steam_id.as_deref().unwrap_or(""),
            ),
            ("steam_api_key", effective_api_key.as_str()),
            ("steam_path", settings.steam_path.as_str()),
            ("heroic_library_path", settings.heroic_library_path.as_str()),
            ("gog_username", settings.gog_username.as_str()),
            (
                "use_local_fallbacks",
                if settings.use_local_fallbacks { "1" } else { "0" },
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
        Ok(())
    }

    pub fn save_web_owned_appids(&self, appids: &[u32]) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let serialized: String = appids
            .iter()
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('steam_web_owned_appids', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![serialized],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn load_web_owned_appids(&self) -> Result<Vec<u32>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'steam_web_owned_appids'",
                [],
                |row| row.get(0),
            )
            .ok();
        let Some(raw) = raw else {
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
                    gog_id, gog_title, gog_slug, gog_url, gog_release_year,
                    gog_coming_soon, gog_base_price, gog_final_price, gog_discount_percent,
                    gog_currency, match_status, match_reason, owned_on_gog_auto, updated_at
                ) VALUES (
                    ?1, ?2, ?3, ?4, ?5, ?6,
                    ?7, ?8,
                    ?9, ?10, ?11, ?12, ?13,
                    ?14, ?15, ?16, ?17,
                    ?18, ?19, ?20, ?21, ?22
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

    /// Replace all cached game rows atomically in a single transaction
    /// while preserving all user manual overrides in the `overrides` table.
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

    /// Compute sync summary counts directly in SQL without loading all rows into RAM.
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
                    COALESCE(o.skipped, 0), o.manual_gog_url
                FROM games g
                LEFT JOIN overrides o ON g.steam_appid = o.steam_appid
                ORDER BY g.title COLLATE NOCASE ASC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                let raw_status = MatchStatus::from_str(&row.get::<_, String>(18)?);
                let manual_status_str: Option<String> = row.get(22)?;
                let manual_match_override = manual_status_str.as_deref().map(MatchStatus::from_str);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_overrides_persist_across_resync() {
        let tmp = std::env::temp_dir().join(format!(
            "gls_test_db_{}.sqlite",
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
            skipped: false,
            manual_gog_url: None,
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        };

        db.upsert_games(&[game.clone()]).unwrap();
        db.set_manual_gog_override(
            367520,
            Some(MatchStatus::Exact),
            Some("https://www.gog.com/en/game/hollow_knight".to_string()),
        )
        .unwrap();
        db.set_skipped(367520, true).unwrap();
        db.set_owned_on_gog_override(367520, Some(true)).unwrap();

        // Simulate a full re-sync overwriting raw game row
        db.upsert_games(&[game]).unwrap();

        let loaded = db.list_games().unwrap();
        assert_eq!(loaded.len(), 1);
        let rec = &loaded[0];
        assert_eq!(rec.match_status, MatchStatus::Exact);
        assert_eq!(
            rec.gog_url.as_deref(),
            Some("https://www.gog.com/en/game/hollow_knight")
        );
        assert!(rec.skipped);
        assert!(rec.owned_on_gog);

        let _ = std::fs::remove_file(&tmp);
    }
}
