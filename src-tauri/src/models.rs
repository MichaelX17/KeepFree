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

    pub fn from_str(s: &str) -> Self {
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
    /// User marked this game as skipped / won't re-buy on GOG
    #[serde(default)]
    pub skipped: bool,
    /// Optional manually linked GOG store URL
    pub manual_gog_url: Option<String>,
    pub updated_at: String,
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
    pub use_local_fallbacks: bool,
    #[serde(default)]
    pub steam_web_owned_count: usize,
    #[serde(default)]
    pub has_steam_api_key: bool,
    pub last_sync_at: Option<String>,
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
            use_local_fallbacks: false,
            steam_web_owned_count: 0,
            has_steam_api_key: false,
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

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Txt,
    Csv,
    Json,
}
