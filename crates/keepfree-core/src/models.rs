use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatchStatus {
    Exact,
    EditionOrBundle,
    NeedsReview,
    Unavailable,
}

impl MatchStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            MatchStatus::Exact => "Exact",
            MatchStatus::EditionOrBundle => "EditionOrBundle",
            MatchStatus::NeedsReview => "NeedsReview",
            MatchStatus::Unavailable => "Unavailable",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "Exact" => MatchStatus::Exact,
            "EditionOrBundle" => MatchStatus::EditionOrBundle,
            "NeedsReview" => MatchStatus::NeedsReview,
            _ => MatchStatus::Unavailable,
        }
    }

    pub fn is_gog_available(&self) -> bool {
        matches!(self, MatchStatus::Exact | MatchStatus::EditionOrBundle)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameRecord {
    pub steam_appid: u32,
    pub title: String,
    pub owned_on_steam: bool,
    pub on_wishlist: bool,
    #[serde(default)]
    pub on_gog_wishlist: bool,
    pub playtime_minutes: u32,
    pub steam_release_year: Option<i32>,
    pub steam_source: String,
    #[serde(default)]
    pub steam_base_price: Option<f64>,
    #[serde(default)]
    pub steam_final_price: Option<f64>,
    #[serde(default)]
    pub steam_discount_percent: Option<i32>,
    #[serde(default)]
    pub steam_currency: Option<String>,
    #[serde(default)]
    pub steam_is_free: bool,
    #[serde(default)]
    pub steam_discount_end_at: Option<i64>,

    pub gog_id: Option<String>,
    pub gog_title: Option<String>,
    pub gog_slug: Option<String>,
    pub gog_url: Option<String>,
    pub gog_release_year: Option<i32>,
    pub gog_coming_soon: bool,
    pub gog_base_price: Option<f64>,
    pub gog_final_price: Option<f64>,
    pub gog_discount_percent: Option<i32>,
    pub gog_currency: Option<String>,

    /// Raw matcher status before manual override
    pub raw_match_status: MatchStatus,
    /// Effective match status after applying manual override
    pub match_status: MatchStatus,
    pub match_reason: Option<String>,
    pub manual_match_override: Option<MatchStatus>,

    pub owned_on_gog_auto: bool,
    pub manual_owned_on_gog: Option<bool>,
    /// Effective owned-on-GOG flag (manual overrides auto)
    pub owned_on_gog: bool,
    /// Exact numeric GOG product ID captured from the user's owned GOG library (for GOG achievements)
    #[serde(default)]
    pub owned_gog_id: Option<String>,
    /// User marked this game as skipped / won't re-buy on GOG
    #[serde(default)]
    pub skipped: bool,
    /// Optional manually linked GOG store URL
    pub manual_gog_url: Option<String>,
    pub updated_at: String,
}

impl GameRecord {
    /// Returns true if this record corresponds to a real Steam AppID (not a synthetic GOG-only entry).
    pub fn is_real_steam_game(&self) -> bool {
        !matches!(self.steam_source.as_str(), "gog_owned" | "gog_wishlist")
            && self.steam_appid > 0
            && self.steam_appid < 2_000_000_000
    }

    /// Steam prices & discounts apply only to Steam-Only games and Steam Wishlist games.
    pub fn should_show_steam_price(&self) -> bool {
        self.is_real_steam_game() && (self.on_wishlist || !self.match_status.is_gog_available())
    }

    pub fn is_gog_on_sale(&self) -> bool {
        !self.gog_coming_soon && self.gog_discount_percent.unwrap_or(0) > 0
    }

    pub fn is_steam_on_sale(&self) -> bool {
        self.should_show_steam_price()
            && !self.steam_is_free
            && self.steam_discount_percent.unwrap_or(0) > 0
    }

    /// Best numeric GOG product ID for querying GOG achievements.
    pub fn effective_gog_achievement_id(&self) -> Option<&str> {
        if let Some(ref id) = self.owned_gog_id {
            let t = id.trim();
            if !t.is_empty() && !t.starts_with("slug:") && t.chars().all(|c| c.is_ascii_digit()) {
                return Some(t);
            }
        }
        if let Some(ref id) = self.gog_id {
            let t = id.trim();
            if !t.is_empty() && !t.starts_with("slug:") && t.chars().all(|c| c.is_ascii_digit()) {
                return Some(t);
            }
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AchievementPlatform {
    Steam,
    Gog,
}

impl AchievementPlatform {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Steam => "steam",
            Self::Gog => "gog",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "gog" => Self::Gog,
            _ => Self::Steam,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Steam => "Steam",
            Self::Gog => "GOG",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AchievementSyncStatus {
    NotScanned,
    Ok,
    NoAchievements,
    Unsupported,
    Error,
}

impl AchievementSyncStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotScanned => "not_scanned",
            Self::Ok => "ok",
            Self::NoAchievements => "no_achievements",
            Self::Unsupported => "unsupported",
            Self::Error => "error",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "ok" => Self::Ok,
            "no_achievements" => Self::NoAchievements,
            "unsupported" => Self::Unsupported,
            "error" => Self::Error,
            _ => Self::NotScanned,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AchievementRecord {
    pub platform: AchievementPlatform,
    pub game_id: String,
    pub achievement_key: String,
    pub sort_order: u32,
    pub name: String,
    pub description: String,
    pub hidden: bool,
    pub unlocked: bool,
    pub unlocked_at: Option<i64>,
    pub rarity_pct: Option<f32>,
    pub icon_unlocked_url: Option<String>,
    pub icon_locked_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AchievementGameSummary {
    pub platform: AchievementPlatform,
    pub game_id: String,
    pub resolved_client_id: Option<String>,
    pub total_count: u32,
    pub unlocked_count: u32,
    pub status: AchievementSyncStatus,
    pub last_error: Option<String>,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AchievementScanProgress {
    pub platform: AchievementPlatform,
    pub current: usize,
    pub total: usize,
    pub current_title: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AchievementScanSummary {
    pub platform: AchievementPlatform,
    pub scanned: usize,
    pub with_achievements: usize,
    pub with_unlocked: usize,
    pub failed: usize,
    pub cancelled: bool,
}

/// Stored GOG OAuth 2.0 session (tokens are omitted from Debug output).
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GogOAuthSession {
    pub user_id: String,
    pub username: String,
    pub access_token: String,
    pub refresh_token: String,
    /// Unix timestamp (seconds) when `access_token` expires.
    pub expires_at: i64,
}

impl std::fmt::Debug for GogOAuthSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GogOAuthSession")
            .field("user_id", &self.user_id)
            .field("username", &self.username)
            .field("expires_at", &self.expires_at)
            .finish_non_exhaustive()
    }
}

/// Status of Heronite-style zero-login local Steam desktop client detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SteamCefAccess {
    Ready { addr: String },
    Closed,
    Starting { detail: String },
    NeedsRestart,
    PortTaken { detail: String },
    NotInstalled,
}

impl SteamCefAccess {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Ready { .. } => "Connected to running Steam client",
            Self::Closed => "Steam is not running",
            Self::Starting { .. } => "Steam is starting / loading library",
            Self::NeedsRestart => "Restart Steam once to enable zero-login sync",
            Self::PortTaken { .. } => "Steam debugger port is used by another app",
            Self::NotInstalled => "Steam not detected on this PC",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub steam_id_input: String,
    pub resolved_steam_id: Option<String>,
    pub steam_api_key: String,
    pub steam_path: String,
    pub heroic_library_path: String,
    #[serde(default)]
    pub gog_username: String,
    #[serde(default)]
    pub gog_oauth_connected: bool,
    #[serde(default)]
    pub gog_oauth_username: Option<String>,
    #[serde(default = "default_true")]
    pub steam_cef_enabled: bool,
    #[serde(default)]
    pub use_local_fallbacks: bool,
    #[serde(default)]
    pub steam_web_owned_count: usize,
    #[serde(default)]
    pub steam_web_wishlist_count: usize,
    #[serde(default)]
    pub has_steam_api_key: bool,
    #[serde(default = "default_steam_country_code")]
    pub steam_country_code: String,
    pub last_sync_at: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_steam_country_code() -> String {
    "US".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        let home = dirs::home_dir().unwrap_or_default();
        let steam_path = home
            .join(".local/share/Steam")
            .to_string_lossy()
            .to_string();
        let heroic_library_path = crate::gog::heroic::detect_gog_library_path()
            .map(|(_, p)| p.to_string_lossy().to_string())
            .unwrap_or_else(|| {
                home.join(".local/share/heronite/store_cache/gog_library.json")
                    .to_string_lossy()
                    .to_string()
            });
        Self {
            steam_id_input: String::new(),
            resolved_steam_id: None,
            steam_api_key: String::new(),
            steam_path,
            heroic_library_path,
            gog_username: String::new(),
            gog_oauth_connected: false,
            gog_oauth_username: None,
            steam_cef_enabled: true,
            use_local_fallbacks: false,
            steam_web_owned_count: 0,
            steam_web_wishlist_count: 0,
            has_steam_api_key: false,
            steam_country_code: default_steam_country_code(),
            last_sync_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedGogLibrary {
    pub source: String,
    pub path: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSteamAccount {
    pub steam_id: String,
    pub account_name: String,
    pub persona_name: String,
    pub most_recent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncProgressEvent {
    pub phase: String,
    pub current: usize,
    pub total: usize,
    pub current_title: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncSummary {
    pub total_games: usize,
    pub owned_count: usize,
    pub wishlist_count: usize,
    pub gog_available_count: usize,
    pub needs_review_count: usize,
    pub heroic_owned_matched: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasteImportResult {
    pub parsed_count: usize,
    pub saved_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Txt,
    Csv,
    Json,
}

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            ExportFormat::Txt => "txt",
            ExportFormat::Csv => "csv",
            ExportFormat::Json => "json",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_game(
        appid: u32,
        owned_on_steam: bool,
        on_wishlist: bool,
        status: MatchStatus,
        source: &str,
    ) -> GameRecord {
        GameRecord {
            steam_appid: appid,
            title: "Test".into(),
            owned_on_steam,
            on_wishlist,
            on_gog_wishlist: false,
            playtime_minutes: 0,
            steam_release_year: None,
            steam_source: source.into(),
            steam_base_price: None,
            steam_final_price: None,
            steam_discount_percent: None,
            steam_currency: None,
            steam_is_free: false,
            steam_discount_end_at: None,
            gog_id: Some("slug:test".into()),
            gog_title: None,
            gog_slug: None,
            gog_url: None,
            gog_release_year: None,
            gog_coming_soon: false,
            gog_base_price: None,
            gog_final_price: None,
            gog_discount_percent: None,
            gog_currency: None,
            raw_match_status: status,
            match_status: status,
            match_reason: None,
            manual_match_override: None,
            owned_on_gog_auto: false,
            manual_owned_on_gog: None,
            owned_on_gog: false,
            owned_gog_id: None,
            skipped: false,
            manual_gog_url: None,
            updated_at: String::new(),
        }
    }

    #[test]
    fn test_should_show_steam_price_scoping() {
        // Steam-Only Owned -> true
        assert!(mk_game(100, true, false, MatchStatus::Unavailable, "steam_api").should_show_steam_price());
        // Steam-Only Wishlist -> true
        assert!(mk_game(101, false, true, MatchStatus::Unavailable, "steam_wishlist").should_show_steam_price());
        // GOG-Available Steam Wishlist -> true
        assert!(mk_game(102, false, true, MatchStatus::Exact, "steam_wishlist").should_show_steam_price());
        // GOG-Available Owned (not wishlisted) -> false
        assert!(!mk_game(103, true, false, MatchStatus::Exact, "steam_api").should_show_steam_price());
        // GOG-Only synthetic entry -> false
        assert!(!mk_game(2_000_000_001, false, false, MatchStatus::Exact, "gog_owned").should_show_steam_price());
        assert!(!mk_game(2_000_000_002, false, false, MatchStatus::Exact, "gog_wishlist").should_show_steam_price());
    }

    #[test]
    fn test_effective_gog_achievement_id_prefers_owned_numeric_id() {
        let mut g = mk_game(100, true, false, MatchStatus::Exact, "steam_api");
        // slug: fallback is ignored
        assert_eq!(g.effective_gog_achievement_id(), None);
        g.gog_id = Some("111111".into());
        assert_eq!(g.effective_gog_achievement_id(), Some("111111"));
        g.owned_gog_id = Some("222222".into());
        assert_eq!(g.effective_gog_achievement_id(), Some("222222"));
    }
}
