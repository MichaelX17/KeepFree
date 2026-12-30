use crate::db::Database;
use crate::export::write_export_file;
use crate::gog::achievements::fetch_gog_game_achievements;
use crate::gog::catalog::check_games_batch_on_gog;
use crate::gog::heroic::{
    detect_gog_library_path, fetch_public_gog_profile_games, load_heroic_gog_library,
    synthetic_gog_owned_appid, HeroicGogLibrary,
};
use crate::gog::oauth::{
    ensure_fresh_session, exchange_code, fetch_authenticated_gog_library,
    fetch_authenticated_gog_wishlist,
};
use crate::gog::wishlist::{
    fetch_public_gog_wishlist, synthetic_gog_wishlist_appid, GogWishlist,
};
use crate::login_helper::SteamHelperPayload;
use crate::models::{
    AchievementGameSummary, AchievementPlatform, AchievementRecord, AchievementScanProgress,
    AchievementScanSummary, AchievementSyncStatus, AppSettings, DetectedGogLibrary, ExportFormat,
    GameRecord, GogOAuthSession, LocalSteamAccount, MatchStatus, PasteImportResult, SteamCefAccess,
    SyncProgressEvent, SyncSummary,
};
use crate::steam::achievements::{
    fetch_steam_game_achievements, fetch_steam_game_achievements_with_session,
};
use crate::steam::api::{
    batch_resolve_store_items, fetch_owned_games_api, fetch_wishlist_appids, resolve_steam_id,
    StoreItemMeta,
};
use crate::steam::cef_client::{
    check_access, ensure_debug_flag, read_owned_games_from_cef, remove_debug_flag, CefSession,
};
use crate::steam::paste::parse_steam_paste;
use crate::steam::vdf::{
    load_local_steam_accounts, load_owned_appids_from_packageinfo, load_owned_games_from_local_vdf,
};
use crate::steam::web_session::fetch_dynamic_userdata;
use crate::steam::SteamGame;
use chrono::Utc;
use reqwest::Client;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct KeepFreeService {
    pub db: Arc<Database>,
    pub http: Client,
    pub sync_in_progress: Arc<AtomicBool>,
}

struct SyncGuard(Arc<AtomicBool>);

impl SyncGuard {
    fn acquire(flag: &Arc<AtomicBool>) -> Result<Self, String> {
        if flag
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return Err("A library sync or refresh is already in progress.".to_string());
        }
        Ok(Self(Arc::clone(flag)))
    }
}

impl Drop for SyncGuard {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[inline]
fn trim_process_heap() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        let _ = malloc_trim(0);
    }
}

fn has_parent_dir_traversal(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
}

fn is_under_allowed_user_roots(path: &Path) -> bool {
    let mut allowed_roots: Vec<PathBuf> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        allowed_roots.push(home);
    }
    #[cfg(unix)]
    {
        for root in ["/mnt", "/media", "/run/media", "/tmp"] {
            allowed_roots.push(PathBuf::from(root));
        }
    }
    allowed_roots.iter().any(|r| path.starts_with(r))
}

fn validate_local_read_path(raw: &str) -> Result<PathBuf, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Path cannot be empty".to_string());
    }
    let path = PathBuf::from(trimmed);
    if has_parent_dir_traversal(&path) {
        return Err("Path must not contain '..' traversal segments".to_string());
    }
    let canonical = path
        .canonicalize()
        .map_err(|_| "Configured local path does not exist or is inaccessible".to_string())?;
    if !is_under_allowed_user_roots(&canonical) {
        return Err("Local path must be inside your home directory or removable media".to_string());
    }
    Ok(canonical)
}

fn validate_export_path(path: &Path, expected_ext: &str) -> Result<PathBuf, String> {
    if has_parent_dir_traversal(path) {
        return Err("Export path must not contain '..' traversal segments".to_string());
    }
    let actual_ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());
    if actual_ext.as_deref() != Some(expected_ext) {
        return Err(format!(
            "Export path must end with .{} for the selected format",
            expected_ext
        ));
    }
    let parent = path
        .parent()
        .ok_or_else(|| "Export path must have a valid parent directory".to_string())?;
    let mut ancestor = parent;
    while !ancestor.exists() {
        ancestor = ancestor
            .parent()
            .ok_or_else(|| "Export directory ancestor does not exist".to_string())?;
    }
    let canon_ancestor = ancestor
        .canonicalize()
        .map_err(|e| format!("Invalid export directory: {}", e))?;
    if !is_under_allowed_user_roots(&canon_ancestor) {
        return Err("Export path must be inside your home directory or removable media".to_string());
    }
    let blocked_segments = [".ssh", ".gnupg", ".aws", ".kube", ".config", ".mozilla"];
    for comp in path.components() {
        if let std::path::Component::Normal(seg) = comp {
            if let Some(s) = seg.to_str() {
                if blocked_segments.contains(&s) {
                    return Err(format!(
                        "Refusing to export into sensitive directory '{}'",
                        s
                    ));
                }
            }
        }
    }
    Ok(path.to_path_buf())
}

fn mask_settings_for_ui(mut s: AppSettings) -> AppSettings {
    s.has_steam_api_key = s.has_steam_api_key || !s.steam_api_key.trim().is_empty();
    s.steam_api_key.clear();
    s
}

/// Validates that an external link is strictly HTTPS on Steam or GOG before opening in the OS browser.
pub fn validate_external_store_url(raw: &str) -> Result<String, String> {
    let parsed = url::Url::parse(raw.trim()).map_err(|_| "Invalid URL".to_string())?;
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let allowed = host == "store.steampowered.com"
        || host == "steamcommunity.com"
        || host == "gog.com"
        || host.ends_with(".gog.com");
    if parsed.scheme() != "https" || !allowed {
        return Err("Blocked external link outside Steam/GOG.".to_string());
    }
    Ok(parsed.into())
}

/// Validates that an achievement icon URL is strictly HTTPS on official Steam or GOG CDN hosts.
pub fn validate_achievement_icon_url(raw: &str) -> Result<String, String> {
    let parsed = url::Url::parse(raw.trim()).map_err(|_| "Invalid icon URL".to_string())?;
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let allowed = host == "steamcdn-a.akamaihd.net"
        || host == "media.steampowered.com"
        || host == "images.gog.com"
        || host.ends_with(".steamstatic.com")
        || host.ends_with(".gog-statics.com")
        || host.ends_with(".gog.com");
    if parsed.scheme() != "https" || !allowed {
        return Err("Blocked achievement icon host".to_string());
    }
    Ok(parsed.into())
}

/// Maps legacy Steam achievement icon URLs (`steamcdn-a.akamaihd.net` / `media.steampowered.com`)
/// to Steam's current Fastly community assets CDN when the legacy host returns 404 for newer apps.
fn steam_community_asset_fallback_url(url: &str) -> Option<String> {
    let parsed = url::Url::parse(url).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "steamcdn-a.akamaihd.net" && host != "media.steampowered.com" {
        return None;
    }
    let rest = parsed
        .path()
        .strip_prefix("/steamcommunity/public/images/apps/")?;
    if rest.is_empty() {
        return None;
    }
    Some(format!(
        "https://shared.fastly.steamstatic.com/community_assets/images/apps/{}",
        rest
    ))
}

fn fnv1a_64_hex(input: &str) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in input.as_bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", hash)
}

fn icon_cache_dir() -> Option<PathBuf> {
    let base = dirs::data_dir().or_else(dirs::home_dir)?;
    Some(base.join("com.miguel.keepfree").join("icon_cache"))
}

const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;
const MAX_ICON_CACHE_BYTES: u64 = 64 * 1024 * 1024;

fn prune_icon_cache_once() {
    static PRUNED: AtomicBool = AtomicBool::new(false);
    if PRUNED.swap(true, Ordering::Relaxed) {
        return;
    }
    let Some(dir) = icon_cache_dir() else {
        return;
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = Vec::new();
    let mut total: u64 = 0;
    for entry in entries.flatten() {
        if let Ok(meta) = entry.metadata() {
            if meta.is_file() {
                let len = meta.len();
                let modified = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                total = total.saturating_add(len);
                files.push((modified, len, entry.path()));
            }
        }
    }
    if total <= MAX_ICON_CACHE_BYTES {
        return;
    }
    // Remove oldest cached icons first until under budget
    files.sort_by_key(|(m, _, _)| *m);
    for (_, len, path) in files {
        if total <= MAX_ICON_CACHE_BYTES {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total = total.saturating_sub(len);
        }
    }
}

impl KeepFreeService {
    pub fn new(db: Database) -> Self {
        let http = Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(4)
            .pool_idle_timeout(Duration::from_secs(15))
            .build()
            .expect("Failed to build reqwest client");
        Self {
            db: Arc::new(db),
            http,
            sync_in_progress: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn list_games(&self) -> Result<Vec<GameRecord>, String> {
        self.db.list_games()
    }

    pub fn get_settings(&self) -> Result<AppSettings, String> {
        self.db.load_settings().map(mask_settings_for_ui)
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<AppSettings, String> {
        self.db.save_settings(settings)?;
        if settings.steam_cef_enabled {
            let _ = ensure_debug_flag(&settings.steam_path);
        } else {
            let _ = remove_debug_flag(&settings.steam_path);
        }
        self.db.load_settings().map(mask_settings_for_ui)
    }

    pub fn check_steam_cef(&self) -> SteamCefAccess {
        let steam_path = self
            .db
            .load_settings()
            .map(|s| s.steam_path)
            .unwrap_or_default();
        check_access(&steam_path)
    }

    pub async fn login_gog_with_code(&self, code_or_url: &str) -> Result<GogOAuthSession, String> {
        let session = exchange_code(&self.http, code_or_url).await?;
        self.db.save_gog_oauth(&session)?;
        Ok(session)
    }

    pub fn logout_gog(&self) -> Result<(), String> {
        self.db.clear_gog_oauth()
    }

    pub async fn apply_steam_web_login(
        &self,
        payload: SteamHelperPayload,
    ) -> Result<(usize, usize, Option<String>), String> {
        let userdata = fetch_dynamic_userdata(&self.http, &payload.cookies).await?;
        if userdata.owned_appids.is_empty() && userdata.wishlist_appids.is_empty() {
            return Err(
                "Steam session returned 0 owned and 0 wishlisted apps. Make sure you finished signing in."
                    .to_string(),
            );
        }
        if !userdata.owned_appids.is_empty() {
            self.db.save_web_owned_appids(&userdata.owned_appids)?;
        }
        if !userdata.wishlist_appids.is_empty() {
            self.db.save_web_wishlist_appids(&userdata.wishlist_appids)?;
        }
        if let Some(ref sid) = payload.steam_id {
            if let Ok(mut s) = self.db.load_settings() {
                if s.steam_id_input.trim().is_empty() {
                    s.steam_id_input = sid.clone();
                    s.resolved_steam_id = Some(sid.clone());
                    let _ = self.db.save_settings(&s);
                }
            }
        }
        Ok((
            userdata.owned_appids.len(),
            userdata.wishlist_appids.len(),
            payload.steam_id,
        ))
    }

    pub fn detect_local_steam_accounts(
        &self,
        steam_path: Option<String>,
    ) -> Result<Vec<LocalSteamAccount>, String> {
        let path_str = match steam_path {
            Some(p) if !p.trim().is_empty() => p,
            _ => self.db.load_settings()?.steam_path,
        };
        let validated = validate_local_read_path(&path_str)?;
        load_local_steam_accounts(&validated)
    }

    pub fn detect_local_gog_library(&self) -> Result<DetectedGogLibrary, String> {
        let Some((source, path)) = detect_gog_library_path() else {
            return Err(
                "No Heronite or Heroic gog_library.json cache found on this machine.".to_string(),
            );
        };
        let lib = load_heroic_gog_library(&path);
        Ok(DetectedGogLibrary {
            source: source.to_string(),
            path: path.to_string_lossy().to_string(),
            count: lib.count,
        })
    }

    pub fn set_match_override(
        &self,
        steam_appid: u32,
        status: Option<MatchStatus>,
    ) -> Result<(), String> {
        self.db.set_match_override(steam_appid, status)
    }

    pub fn set_manual_gog_override(
        &self,
        steam_appid: u32,
        status: Option<MatchStatus>,
        gog_url: Option<String>,
    ) -> Result<(), String> {
        let validated_url = match gog_url {
            Some(raw) if !raw.trim().is_empty() => {
                let trimmed = raw.trim().to_string();
                let parsed = reqwest::Url::parse(&trimmed).map_err(|_| {
                    "Manual GOG URL must be a valid https://www.gog.com/... URL".to_string()
                })?;
                let host = parsed.host_str().unwrap_or("");
                if parsed.scheme() != "https" || !(host == "gog.com" || host.ends_with(".gog.com"))
                {
                    return Err("Manual GOG URL must be an https:// gog.com link".to_string());
                }
                Some(trimmed)
            }
            _ => None,
        };
        self.db
            .set_manual_gog_override(steam_appid, status, validated_url)
    }

    pub fn toggle_owned_on_gog(&self, steam_appid: u32, owned: bool) -> Result<(), String> {
        self.db.set_owned_on_gog_override(steam_appid, Some(owned))
    }

    pub fn toggle_skipped(&self, steam_appid: u32, skipped: bool) -> Result<(), String> {
        self.db.set_skipped(steam_appid, skipped)
    }

    pub fn export_report(&self, path: &Path, format: ExportFormat) -> Result<String, String> {
        let target = validate_export_path(path, format.extension())?;
        let games = self.db.list_games()?;
        write_export_file(&target, format, &games)?;
        Ok(target.to_string_lossy().to_string())
    }

    pub fn export_report_to_desktop(&self, format: ExportFormat) -> Result<String, String> {
        let games = self.db.list_games()?;
        let desktop = dirs::desktop_dir()
            .or_else(dirs::home_dir)
            .ok_or_else(|| "Could not determine Desktop or Home directory".to_string())?;
        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let target = desktop.join(format!("keepfree_report_{}.{}", timestamp, format.extension()));
        write_export_file(&target, format, &games)?;
        Ok(target.to_string_lossy().to_string())
    }

    pub fn clear_library(&self) -> Result<(), String> {
        let _ = self.db.save_web_owned_appids(&[]);
        let _ = self.db.save_web_wishlist_appids(&[]);
        let res = self.db.clear_games();
        trim_process_heap();
        res
    }

    async fn fetch_gog_account_data(
        &self,
        settings: &AppSettings,
        warnings: &mut Vec<String>,
        on_progress: &(impl Fn(SyncProgressEvent) + Send + Sync),
    ) -> (HeroicGogLibrary, GogWishlist, bool, bool) {
        let mut gog_owned = if settings.use_local_fallbacks {
            match validate_local_read_path(&settings.heroic_library_path) {
                Ok(p) => load_heroic_gog_library(&p),
                Err(_) => HeroicGogLibrary::empty(),
            }
        } else {
            HeroicGogLibrary::empty()
        };
        let mut gog_wishlist = GogWishlist::empty();
        let mut owned_ok = settings.use_local_fallbacks;
        let mut wl_ok = false;

        // 1. Authenticated GOG OAuth (works on private profiles & private wishlists!)
        match ensure_fresh_session(&self.http, &self.db).await {
            Ok(Some(session)) => {
                on_progress(SyncProgressEvent {
                    phase: "gog_owned".to_string(),
                    current: 0,
                    total: 1,
                    current_title: None,
                    message: format!(
                        "Fetching authenticated GOG library & wishlist for {}...",
                        session.username
                    ),
                });
                let (lib_res, wl_res) = tokio::join!(
                    fetch_authenticated_gog_library(&self.http, &session),
                    fetch_authenticated_gog_wishlist(&self.http, &session)
                );
                match lib_res {
                    Ok(lib) => {
                        gog_owned.merge(lib);
                        owned_ok = true;
                    }
                    Err(e) => warnings.push(format!("GOG OAuth library: {}", e)),
                }
                match wl_res {
                    Ok(wl) => {
                        gog_wishlist = wl;
                        wl_ok = true;
                    }
                    Err(e) => warnings.push(format!("GOG OAuth wishlist: {}", e)),
                }
            }
            Ok(None) => {}
            Err(e) => warnings.push(e),
        }

        // 2. Fallback / supplement via public GOG profile username
        if (!owned_ok || !wl_ok) && !settings.gog_username.trim().is_empty() {
            on_progress(SyncProgressEvent {
                phase: "gog_owned".to_string(),
                current: 0,
                total: 1,
                current_title: None,
                message: format!(
                    "Fetching public GOG profile & wishlist for {}...",
                    settings.gog_username.trim()
                ),
            });
            let (profile_res, wl_res) = tokio::join!(
                fetch_public_gog_profile_games(&self.http, &settings.gog_username),
                fetch_public_gog_wishlist(&self.http, &settings.gog_username)
            );
            if !owned_ok {
                match profile_res {
                    Ok(profile_lib) => {
                        gog_owned.merge(profile_lib);
                        owned_ok = true;
                    }
                    Err(e) => warnings.push(e),
                }
            }
            if !wl_ok {
                match wl_res {
                    Ok(wl) => {
                        gog_wishlist = wl;
                        wl_ok = true;
                    }
                    Err(e) => warnings.push(e),
                }
            }
        }

        (gog_owned, gog_wishlist, owned_ok, wl_ok)
    }

    pub async fn sync_library<F>(&self, on_progress: F) -> Result<SyncSummary, String>
    where
        F: Fn(SyncProgressEvent) + Send + Sync + Clone + 'static,
    {
        let _guard = SyncGuard::acquire(&self.sync_in_progress)?;
        let mut settings = self.db.load_settings()?;
        let mut warnings: Vec<String> = Vec::new();
        let mut merged: HashMap<u32, SteamGame> = HashMap::new();
        let mut steam_meta_cache: HashMap<u32, StoreItemMeta> = HashMap::new();
        let country_code = settings.steam_country_code.clone();

        // Preserve previously paste-imported games
        if let Ok(existing) = self.db.list_games() {
            for g in existing {
                if g.steam_source == "paste_import" {
                    merged.insert(
                        g.steam_appid,
                        SteamGame {
                            appid: g.steam_appid,
                            title: g.title,
                            owned_on_steam: g.owned_on_steam,
                            on_wishlist: g.on_wishlist,
                            playtime_minutes: g.playtime_minutes,
                            release_year: g.steam_release_year,
                            source: g.steam_source,
                        },
                    );
                }
            }
        }

        on_progress(SyncProgressEvent {
            phase: "steam_resolve".to_string(),
            current: 0,
            total: 1,
            current_title: None,
            message: "Resolving Steam account...".to_string(),
        });

        let resolved_id: Option<String> = if !settings.steam_id_input.trim().is_empty() {
            match resolve_steam_id(
                &self.http,
                &settings.steam_id_input,
                Some(&settings.steam_api_key),
            )
            .await
            {
                Ok(id) => {
                    settings.resolved_steam_id = Some(id.clone());
                    let _ = self.db.save_settings(&settings);
                    Some(id)
                }
                Err(e) => {
                    if settings.use_local_fallbacks {
                        if let Ok(accounts) =
                            load_local_steam_accounts(&PathBuf::from(&settings.steam_path))
                        {
                            if let Some(acc) = accounts.first() {
                                warnings.push(format!(
                                    "Vanity resolution fallback: using local Steam account {} ({})",
                                    acc.persona_name, acc.steam_id
                                ));
                                settings.resolved_steam_id = Some(acc.steam_id.clone());
                                let _ = self.db.save_settings(&settings);
                                Some(acc.steam_id.clone())
                            } else {
                                warnings.push(format!("Steam ID resolution failed: {}", e));
                                None
                            }
                        } else {
                            warnings.push(format!("Steam ID resolution failed: {}", e));
                            None
                        }
                    } else {
                        warnings.push(format!("Steam ID resolution failed: {}", e));
                        None
                    }
                }
            }
        } else if settings.use_local_fallbacks {
            load_local_steam_accounts(&PathBuf::from(&settings.steam_path))
                .ok()
                .and_then(|accounts| accounts.first().map(|a| a.steam_id.clone()))
        } else {
            None
        };

        // 1. Fetch Owned Games from Steam
        // Priority: Heronite Local Steam CEF client -> Steam Web API -> Steam Web Login -> Local VDF
        let mut has_owned_steam = false;

        if settings.steam_cef_enabled {
            let steam_path_cef = settings.steam_path.clone();
            on_progress(SyncProgressEvent {
                phase: "steam_cef".to_string(),
                current: 0,
                total: 1,
                current_title: None,
                message: "Checking running Steam client (zero-login)...".to_string(),
            });
            let cef_res = tokio::task::spawn_blocking(move || {
                read_owned_games_from_cef(&steam_path_cef)
            })
            .await
            .map_err(|e| format!("Steam CEF worker failed: {}", e))?;

            if let Ok(cef_games) = cef_res {
                if !cef_games.is_empty() {
                    has_owned_steam = true;
                    for g in cef_games {
                        merged
                            .entry(g.appid)
                            .and_modify(|e| {
                                e.owned_on_steam = true;
                                e.playtime_minutes = e.playtime_minutes.max(g.playtime_minutes);
                                if e.release_year.is_none() {
                                    e.release_year = g.release_year;
                                }
                                e.title = g.title.clone();
                            })
                            .or_insert(g);
                    }
                }
            }
        }

        if !has_owned_steam {
            if let (Some(ref steam_id), false) =
                (&resolved_id, settings.steam_api_key.trim().is_empty())
            {
                on_progress(SyncProgressEvent {
                    phase: "steam_owned".to_string(),
                    current: 0,
                    total: 1,
                    current_title: None,
                    message: "Fetching owned games from Steam Web API...".to_string(),
                });
                match fetch_owned_games_api(&self.http, steam_id, &settings.steam_api_key).await {
                    Ok(games) => {
                        has_owned_steam = !games.is_empty();
                        for g in games {
                            merged
                                .entry(g.appid)
                                .and_modify(|e| {
                                    e.owned_on_steam = true;
                                    e.playtime_minutes =
                                        e.playtime_minutes.max(g.playtime_minutes);
                                    e.title = g.title.clone();
                                })
                                .or_insert(g);
                        }
                    }
                    Err(e) => warnings.push(format!("Steam Profile Owned Games: {}", e)),
                }
            }
        }

        if !has_owned_steam {
            if let Ok(web_appids) = self.db.load_web_owned_appids() {
                if !web_appids.is_empty() {
                    on_progress(SyncProgressEvent {
                        phase: "steam_owned".to_string(),
                        current: 0,
                        total: web_appids.len(),
                        current_title: None,
                        message: format!(
                            "Resolving {} owned Steam games from Steam Login session...",
                            web_appids.len()
                        ),
                    });
                    match batch_resolve_store_items(&self.http, &web_appids, &country_code).await {
                        Ok(meta_map) => {
                            let mut added = 0usize;
                            for appid in web_appids {
                                if let Some(meta) = meta_map.get(&appid) {
                                    if matches!(meta.item_type, Some(t) if t != 0) {
                                        continue;
                                    }
                                    added += 1;
                                    merged
                                        .entry(appid)
                                        .and_modify(|e| {
                                            e.owned_on_steam = true;
                                            if e.release_year.is_none() {
                                                e.release_year = meta.release_year;
                                            }
                                        })
                                        .or_insert(SteamGame {
                                            appid,
                                            title: meta.title.clone(),
                                            owned_on_steam: true,
                                            on_wishlist: false,
                                            playtime_minutes: 0,
                                            release_year: meta.release_year,
                                            source: "steam_web_login".to_string(),
                                        });
                                }
                            }
                            steam_meta_cache.extend(meta_map);
                            if added > 0 {
                                has_owned_steam = true;
                            }
                        }
                        Err(e) => {
                            warnings.push(format!("Steam Login metadata resolution error: {}", e))
                        }
                    }
                }
            }
        }

        if !has_owned_steam {
            if let Ok(steam_dir) = validate_local_read_path(&settings.steam_path) {
                if steam_dir.join("appcache/packageinfo.vdf").exists() {
                    on_progress(SyncProgressEvent {
                        phase: "steam_vdf".to_string(),
                        current: 0,
                        total: 1,
                        current_title: None,
                        message: "Reading owned games from local Steam install...".to_string(),
                    });
                    let steam_dir_vdf = steam_dir.clone();
                    let vdf_res = tokio::task::spawn_blocking(move || {
                        load_owned_games_from_local_vdf(&steam_dir_vdf)
                    })
                    .await
                    .map_err(|e| format!("Local VDF worker failed: {}", e))?;

                    match vdf_res {
                        Ok(vdf_games) if !vdf_games.is_empty() => {
                            has_owned_steam = true;
                            for g in vdf_games {
                                merged
                                    .entry(g.appid)
                                    .and_modify(|e| {
                                        e.owned_on_steam = true;
                                        if e.release_year.is_none() {
                                            e.release_year = g.release_year;
                                        }
                                    })
                                    .or_insert(g);
                            }
                        }
                        _ => {
                            let steam_dir_pkg = steam_dir.clone();
                            let pkg_res = tokio::task::spawn_blocking(move || {
                                load_owned_appids_from_packageinfo(&steam_dir_pkg)
                            })
                            .await
                            .map_err(|e| format!("Local packageinfo worker failed: {}", e))?;

                            match pkg_res {
                                Ok(pkg_appids) if !pkg_appids.is_empty() => {
                                    on_progress(SyncProgressEvent {
                                        phase: "steam_vdf".to_string(),
                                        current: 0,
                                        total: pkg_appids.len(),
                                        current_title: None,
                                        message: format!(
                                            "Resolving {} AppIDs from local Steam packageinfo.vdf...",
                                            pkg_appids.len()
                                        ),
                                    });
                                    if let Ok(meta_map) = batch_resolve_store_items(
                                        &self.http,
                                        &pkg_appids,
                                        &country_code,
                                    )
                                    .await
                                    {
                                        let mut added = 0usize;
                                        for appid in pkg_appids {
                                            if let Some(meta) = meta_map.get(&appid) {
                                                if matches!(meta.item_type, Some(t) if t != 0) {
                                                    continue;
                                                }
                                                added += 1;
                                                merged
                                                    .entry(appid)
                                                    .and_modify(|e| {
                                                        e.owned_on_steam = true;
                                                        if e.release_year.is_none() {
                                                            e.release_year = meta.release_year;
                                                        }
                                                    })
                                                    .or_insert(SteamGame {
                                                        appid,
                                                        title: meta.title.clone(),
                                                        owned_on_steam: true,
                                                        on_wishlist: false,
                                                        playtime_minutes: 0,
                                                        release_year: meta.release_year,
                                                        source: "local_packageinfo".to_string(),
                                                    });
                                            }
                                        }
                                        steam_meta_cache.extend(meta_map);
                                        if added > 0 {
                                            has_owned_steam = true;
                                        }
                                    }
                                }
                                Ok(_) => warnings
                                    .push("Local packageinfo.vdf contained 0 AppIDs".to_string()),
                                Err(e) => {
                                    warnings.push(format!("Local Steam VDF unavailable: {}", e))
                                }
                            }
                        }
                    }
                }
            }
        }

        if !has_owned_steam && resolved_id.is_some() {
            warnings.push(
                "No Steam owned games found. Open Steam locally (zero-login), click 'Sign in to Steam' in Settings, or add a Steam Web API key."
                    .to_string(),
            );
        }

        // 2. Fetch Steam Wishlist (public IWishlistService + private Steam Login wishlist fallback)
        let mut wishlist_ids: Vec<u32> = Vec::new();
        if let Some(ref steam_id) = resolved_id {
            on_progress(SyncProgressEvent {
                phase: "steam_wishlist".to_string(),
                current: 0,
                total: 1,
                current_title: None,
                message: "Fetching Steam wishlist...".to_string(),
            });
            match fetch_wishlist_appids(&self.http, steam_id).await {
                Ok(ids) => wishlist_ids = ids,
                Err(e) => warnings.push(format!("Public Steam wishlist skipped: {}", e)),
            }
        }
        if let Ok(web_wl) = self.db.load_web_wishlist_appids() {
            for id in web_wl {
                if !wishlist_ids.contains(&id) {
                    wishlist_ids.push(id);
                }
            }
        }

        if !wishlist_ids.is_empty() {
            on_progress(SyncProgressEvent {
                phase: "steam_wishlist".to_string(),
                current: 0,
                total: wishlist_ids.len(),
                current_title: None,
                message: format!(
                    "Resolving {} wishlist titles & release dates...",
                    wishlist_ids.len()
                ),
            });
            match batch_resolve_store_items(&self.http, &wishlist_ids, &country_code).await {
                Ok(meta_map) => {
                    for appid in wishlist_ids {
                        if let Some(meta) = meta_map.get(&appid) {
                            merged
                                .entry(appid)
                                .and_modify(|e| {
                                    e.on_wishlist = true;
                                    if e.release_year.is_none() {
                                        e.release_year = meta.release_year;
                                    }
                                })
                                .or_insert(SteamGame {
                                    appid,
                                    title: meta.title.clone(),
                                    owned_on_steam: false,
                                    on_wishlist: true,
                                    playtime_minutes: 0,
                                    release_year: meta.release_year,
                                    source: "steam_wishlist".to_string(),
                                });
                        }
                    }
                    steam_meta_cache.extend(meta_map);
                }
                Err(e) => warnings.push(format!("Wishlist metadata resolution error: {}", e)),
            }
        }

        // 3. Fetch GOG Owned Library & GOG Wishlist (OAuth -> public profile -> local fallback)
        let (heroic, gog_wishlist, _, _) = self
            .fetch_gog_account_data(&settings, &mut warnings, &on_progress)
            .await;

        if merged.is_empty() && heroic.items.is_empty() && gog_wishlist.products.is_empty() {
            return Err(format!(
                "No games found from Steam or GOG. Sign in or configure your sources in Settings. Details: {}",
                warnings.join(" | ")
            ));
        }

        // 4. Resolve missing release years for Steam games
        let missing_year_ids: Vec<u32> = merged
            .values()
            .filter(|g| g.release_year.is_none())
            .map(|g| g.appid)
            .collect();

        if !missing_year_ids.is_empty() {
            on_progress(SyncProgressEvent {
                phase: "steam_metadata".to_string(),
                current: 0,
                total: missing_year_ids.len(),
                current_title: None,
                message: format!(
                    "Fetching release years for {} Steam games...",
                    missing_year_ids.len()
                ),
            });
            if let Ok(meta_map) =
                batch_resolve_store_items(&self.http, &missing_year_ids, &country_code).await
            {
                for (appid, meta) in &meta_map {
                    if let Some(game) = merged.get_mut(appid) {
                        if game.release_year.is_none() {
                            game.release_year = meta.release_year;
                        }
                    }
                }
                steam_meta_cache.extend(meta_map);
            }
        }

        // 5. Query GOG Catalog concurrently (8 workers)
        let gog_inputs: Vec<(u32, String, Option<i32>)> = merged
            .values()
            .map(|g| (g.appid, g.title.clone(), g.release_year))
            .collect();

        let progress_cb = on_progress.clone();
        let decisions = check_games_batch_on_gog(&self.http, gog_inputs, 8, move |ev| {
            progress_cb(ev);
        })
        .await;

        let decision_map: HashMap<u32, _> = decisions.into_iter().collect();

        // 5b. Fetch Steam prices/discounts for Steam-Only and Wishlist games not yet in `steam_meta_cache`
        let steam_price_missing: Vec<u32> = merged
            .values()
            .filter(|sg| {
                let raw_status = decision_map
                    .get(&sg.appid)
                    .map(|d| d.status)
                    .unwrap_or(MatchStatus::Unavailable);
                (sg.on_wishlist || !raw_status.is_gog_available())
                    && !steam_meta_cache.contains_key(&sg.appid)
            })
            .map(|sg| sg.appid)
            .collect();

        if !steam_price_missing.is_empty() {
            on_progress(SyncProgressEvent {
                phase: "steam_deals".to_string(),
                current: 0,
                total: steam_price_missing.len(),
                current_title: None,
                message: format!(
                    "Fetching Steam prices & sales for {} Steam-Only / Wishlist games...",
                    steam_price_missing.len()
                ),
            });
            if let Ok(meta_map) =
                batch_resolve_store_items(&self.http, &steam_price_missing, &country_code).await
            {
                steam_meta_cache.extend(meta_map);
            }
        }

        let now = Utc::now().to_rfc3339();
        let mut heroic_matched = 0usize;
        let mut matched_gog_owned_ids: HashSet<String> = HashSet::new();
        let mut matched_gog_wl_ids: HashSet<String> = HashSet::new();

        let mut records: Vec<GameRecord> = merged
            .into_values()
            .map(|sg| {
                let decision = decision_map.get(&sg.appid);
                let raw_status = decision
                    .map(|d| d.status)
                    .unwrap_or(MatchStatus::Unavailable);
                let reason = decision.map(|d| d.reason.clone());
                let prod = decision.and_then(|d| d.product.as_ref());

                let owned_gog_id = heroic.find_owned_id(
                    prod.map(|p| p.id.as_str()),
                    &sg.title,
                    prod.map(|p| p.title.as_str()),
                );
                let owned_on_gog_auto = owned_gog_id.is_some()
                    || heroic.is_owned(
                        prod.map(|p| p.id.as_str()),
                        &sg.title,
                        prod.map(|p| p.title.as_str()),
                    );
                if owned_on_gog_auto {
                    heroic_matched += 1;
                    if let Some(p) = prod {
                        matched_gog_owned_ids.insert(p.id.clone());
                        matched_gog_owned_ids.insert(crate::matcher::normalize_title(&p.title));
                    }
                    matched_gog_owned_ids.insert(crate::matcher::normalize_title(&sg.title));
                    matched_gog_owned_ids.insert(crate::matcher::normalize_title(
                        &crate::matcher::strip_edition_suffix(&sg.title),
                    ));
                }

                let on_gog_wishlist = gog_wishlist.contains(
                    prod.map(|p| p.id.as_str()),
                    &sg.title,
                    prod.map(|p| p.title.as_str()),
                );
                if on_gog_wishlist {
                    if let Some(p) = prod {
                        matched_gog_wl_ids.insert(p.id.clone());
                        matched_gog_wl_ids.insert(crate::matcher::normalize_title(&p.title));
                        matched_gog_wl_ids.insert(crate::matcher::normalize_title(
                            &crate::matcher::strip_edition_suffix(&p.title),
                        ));
                    }
                    matched_gog_wl_ids.insert(crate::matcher::normalize_title(&sg.title));
                    matched_gog_wl_ids.insert(crate::matcher::normalize_title(
                        &crate::matcher::strip_edition_suffix(&sg.title),
                    ));
                }

                let include_steam_price = sg.on_wishlist || !raw_status.is_gog_available();
                let steam_meta = if include_steam_price {
                    steam_meta_cache.get(&sg.appid)
                } else {
                    None
                };

                GameRecord {
                    steam_appid: sg.appid,
                    title: sg.title,
                    owned_on_steam: sg.owned_on_steam,
                    on_wishlist: sg.on_wishlist,
                    on_gog_wishlist,
                    playtime_minutes: sg.playtime_minutes,
                    steam_release_year: sg.release_year,
                    steam_source: sg.source,
                    steam_base_price: steam_meta.and_then(|m| m.base_price),
                    steam_final_price: steam_meta.and_then(|m| m.final_price),
                    steam_discount_percent: steam_meta.and_then(|m| m.discount_percent),
                    steam_currency: steam_meta.and_then(|m| m.currency.clone()),
                    steam_is_free: steam_meta.is_some_and(|m| m.is_free),
                    steam_discount_end_at: steam_meta.and_then(|m| m.discount_end_at),
                    gog_id: prod.map(|p| p.id.clone()),
                    gog_title: prod.map(|p| p.title.clone()),
                    gog_slug: prod.map(|p| p.slug.clone()),
                    gog_url: prod.map(|p| p.url.clone()),
                    gog_release_year: prod.and_then(|p| p.release_year),
                    gog_coming_soon: prod.is_some_and(|p| p.coming_soon),
                    gog_base_price: prod.and_then(|p| p.base_price),
                    gog_final_price: prod.and_then(|p| p.final_price),
                    gog_discount_percent: prod.and_then(|p| p.discount_percent),
                    gog_currency: prod.and_then(|p| p.currency.clone()),
                    raw_match_status: raw_status,
                    match_status: raw_status,
                    match_reason: reason,
                    manual_match_override: None,
                    owned_on_gog_auto,
                    manual_owned_on_gog: None,
                    owned_on_gog: owned_on_gog_auto,
                    owned_gog_id,
                    skipped: false,
                    manual_gog_url: None,
                    updated_at: now.clone(),
                }
            })
            .collect();

        append_gog_only_records(
            &mut records,
            &heroic,
            &gog_wishlist,
            &matched_gog_owned_ids,
            &mut matched_gog_wl_ids,
            &now,
        );

        self.db.replace_games(&records)?;
        drop(records);
        drop(decision_map);
        drop(heroic);
        drop(gog_wishlist);
        drop(matched_gog_owned_ids);
        drop(matched_gog_wl_ids);

        settings.last_sync_at = Some(now);
        let _ = self.db.save_settings(&settings);

        let summary = self.db.compute_sync_summary(heroic_matched, warnings)?;
        trim_process_heap();

        on_progress(SyncProgressEvent {
            phase: "done".to_string(),
            current: summary.total_games,
            total: summary.total_games,
            current_title: None,
            message: format!("Sync complete — {} games indexed", summary.total_games),
        });

        Ok(summary)
    }

    pub async fn refresh_deals<F>(&self, on_progress: F) -> Result<SyncSummary, String>
    where
        F: Fn(SyncProgressEvent) + Send + Sync + Clone + 'static,
    {
        let _guard = SyncGuard::acquire(&self.sync_in_progress)?;
        let mut settings = self.db.load_settings()?;
        let existing = self.db.list_games()?;
        if existing.is_empty() {
            return Err("No cached games yet. Run Sync Library first.".to_string());
        }

        let mut warnings = Vec::new();
        let (heroic, gog_wishlist, gog_owned_fetch_ok, gog_wishlist_fetch_ok) = self
            .fetch_gog_account_data(&settings, &mut warnings, &on_progress)
            .await;

        let to_refresh: Vec<(u32, String, Option<i32>)> = existing
            .iter()
            .filter(|g| {
                !g.owned_on_gog
                    && !g.skipped
                    && (g.match_status.is_gog_available()
                        || g.match_status == MatchStatus::NeedsReview)
            })
            .map(|g| (g.steam_appid, g.title.clone(), g.steam_release_year))
            .collect();

        on_progress(SyncProgressEvent {
            phase: "refresh_deals".to_string(),
            current: 0,
            total: to_refresh.len().max(1),
            current_title: None,
            message: format!(
                "Refreshing live GOG prices for {} To-Buy games...",
                to_refresh.len()
            ),
        });

        let progress_cb = on_progress.clone();
        let decisions: HashMap<u32, _> =
            check_games_batch_on_gog(&self.http, to_refresh, 8, move |ev| {
                progress_cb(ev);
            })
            .await
            .into_iter()
            .collect();

        // Also refresh live Steam prices & discounts for Steam-Only and Steam Wishlist games
        let steam_price_ids: Vec<u32> = existing
            .iter()
            .filter(|g| g.should_show_steam_price())
            .map(|g| g.steam_appid)
            .collect();
        let steam_price_map: HashMap<u32, StoreItemMeta> = if !steam_price_ids.is_empty() {
            on_progress(SyncProgressEvent {
                phase: "steam_deals".to_string(),
                current: 0,
                total: steam_price_ids.len(),
                current_title: None,
                message: format!(
                    "Refreshing live Steam deals for {} Steam-Only / Wishlist games...",
                    steam_price_ids.len()
                ),
            });
            batch_resolve_store_items(&self.http, &steam_price_ids, &settings.steam_country_code)
                .await
                .unwrap_or_default()
        } else {
            HashMap::new()
        };

        let now = Utc::now().to_rfc3339();
        let mut heroic_matched = 0usize;
        let mut matched_gog_owned_ids: HashSet<String> = HashSet::new();
        let mut matched_gog_wl_ids: HashSet<String> = HashSet::new();

        let mut updated: Vec<GameRecord> = existing
            .into_iter()
            .filter(|g| {
                if g.steam_source == "gog_owned" && gog_owned_fetch_ok {
                    return false;
                }
                if g.steam_source == "gog_wishlist" && gog_wishlist_fetch_ok {
                    return false;
                }
                true
            })
            .map(|mut g| {
                if let Some(decision) = decisions.get(&g.steam_appid) {
                    g.raw_match_status = decision.status;
                    g.match_reason = Some(decision.reason.clone());
                    if let Some(prod) = decision.product.as_ref() {
                        g.gog_id = Some(prod.id.clone());
                        g.gog_title = Some(prod.title.clone());
                        g.gog_slug = Some(prod.slug.clone());
                        g.gog_url = Some(prod.url.clone());
                        g.gog_release_year = prod.release_year;
                        g.gog_coming_soon = prod.coming_soon;
                        g.gog_base_price = prod.base_price;
                        g.gog_final_price = prod.final_price;
                        g.gog_discount_percent = prod.discount_percent;
                        g.gog_currency = prod.currency.clone();
                    }
                }

                if g.should_show_steam_price() {
                    if let Some(meta) = steam_price_map.get(&g.steam_appid) {
                        g.steam_base_price = meta.base_price;
                        g.steam_final_price = meta.final_price;
                        g.steam_discount_percent = meta.discount_percent;
                        g.steam_currency = meta.currency.clone();
                        g.steam_is_free = meta.is_free;
                        g.steam_discount_end_at = meta.discount_end_at;
                    }
                } else {
                    g.steam_base_price = None;
                    g.steam_final_price = None;
                    g.steam_discount_percent = None;
                    g.steam_currency = None;
                    g.steam_is_free = false;
                    g.steam_discount_end_at = None;
                }

                if gog_owned_fetch_ok {
                    let found_id = heroic.find_owned_id(
                        g.gog_id.as_deref(),
                        &g.title,
                        g.gog_title.as_deref(),
                    );
                    let auto_owned = found_id.is_some()
                        || heroic.is_owned(
                            g.gog_id.as_deref(),
                            &g.title,
                            g.gog_title.as_deref(),
                        );
                    g.owned_on_gog_auto = auto_owned;
                    if found_id.is_some() {
                        g.owned_gog_id = found_id;
                    }
                    if auto_owned {
                        heroic_matched += 1;
                        if let Some(ref id) = g.gog_id {
                            matched_gog_owned_ids.insert(id.clone());
                        }
                        matched_gog_owned_ids.insert(crate::matcher::normalize_title(&g.title));
                        matched_gog_owned_ids.insert(crate::matcher::normalize_title(
                            &crate::matcher::strip_edition_suffix(&g.title),
                        ));
                    }
                } else if g.owned_on_gog_auto {
                    heroic_matched += 1;
                }

                if gog_wishlist_fetch_ok {
                    g.on_gog_wishlist = gog_wishlist.contains(
                        g.gog_id.as_deref(),
                        &g.title,
                        g.gog_title.as_deref(),
                    );
                    if g.on_gog_wishlist {
                        if let Some(ref id) = g.gog_id {
                            matched_gog_wl_ids.insert(id.clone());
                        }
                        if let Some(ref gt) = g.gog_title {
                            matched_gog_wl_ids.insert(crate::matcher::normalize_title(gt));
                            matched_gog_wl_ids.insert(crate::matcher::normalize_title(
                                &crate::matcher::strip_edition_suffix(gt),
                            ));
                        }
                        matched_gog_wl_ids.insert(crate::matcher::normalize_title(&g.title));
                        matched_gog_wl_ids.insert(crate::matcher::normalize_title(
                            &crate::matcher::strip_edition_suffix(&g.title),
                        ));
                    }
                }
                g.updated_at = now.clone();
                g
            })
            .collect();

        append_gog_only_records(
            &mut updated,
            &heroic,
            &gog_wishlist,
            &matched_gog_owned_ids,
            &mut matched_gog_wl_ids,
            &now,
        );

        self.db.replace_games(&updated)?;
        drop(updated);
        drop(decisions);
        drop(heroic);
        drop(gog_wishlist);
        drop(matched_gog_owned_ids);
        drop(matched_gog_wl_ids);

        settings.last_sync_at = Some(now);
        let _ = self.db.save_settings(&settings);

        let summary = self.db.compute_sync_summary(heroic_matched, warnings)?;
        trim_process_heap();

        on_progress(SyncProgressEvent {
            phase: "done".to_string(),
            current: summary.total_games,
            total: summary.total_games,
            current_title: None,
            message: "Deals & prices refreshed".to_string(),
        });

        Ok(summary)
    }

    pub async fn import_pasted_games<F>(
        &self,
        raw_text: &str,
        run_gog_check: bool,
        on_progress: F,
    ) -> Result<PasteImportResult, String>
    where
        F: Fn(SyncProgressEvent) + Send + Sync + Clone + 'static,
    {
        let _guard = SyncGuard::acquire(&self.sync_in_progress)?;
        let parsed = parse_steam_paste(raw_text);
        if parsed.is_empty() {
            return Err(
                "No Steam games detected. Paste copied text containing [Game Name](https://store.steampowered.com/app/<appid>) links."
                    .to_string(),
            );
        }

        let settings = self.db.load_settings()?;
        let mut warnings = Vec::new();
        let (heroic, _, _, _) = self
            .fetch_gog_account_data(&settings, &mut warnings, &on_progress)
            .await;

        let appids: Vec<u32> = parsed.iter().map(|g| g.appid).collect();
        let meta_map =
            batch_resolve_store_items(&self.http, &appids, &settings.steam_country_code)
                .await
                .unwrap_or_default();

        let decisions = if run_gog_check {
            let gog_inputs: Vec<(u32, String, Option<i32>)> = parsed
                .iter()
                .map(|g| {
                    let yr = meta_map.get(&g.appid).and_then(|m| m.release_year);
                    (g.appid, g.title.clone(), yr)
                })
                .collect();
            let progress_cb = on_progress.clone();
            check_games_batch_on_gog(&self.http, gog_inputs, 8, move |ev| {
                progress_cb(ev);
            })
            .await
            .into_iter()
            .collect::<HashMap<_, _>>()
        } else {
            HashMap::new()
        };

        let now = Utc::now().to_rfc3339();
        let records: Vec<GameRecord> = parsed
            .iter()
            .map(|sg| {
                let yr = meta_map.get(&sg.appid).and_then(|m| m.release_year);
                let decision = decisions.get(&sg.appid);
                let raw_status = decision
                    .map(|d| d.status)
                    .unwrap_or(MatchStatus::Unavailable);
                let prod = decision.and_then(|d| d.product.as_ref());
                let owned_gog_id = heroic.find_owned_id(
                    prod.map(|p| p.id.as_str()),
                    &sg.title,
                    prod.map(|p| p.title.as_str()),
                );
                let owned_on_gog_auto = owned_gog_id.is_some()
                    || heroic.is_owned(
                        prod.map(|p| p.id.as_str()),
                        &sg.title,
                        prod.map(|p| p.title.as_str()),
                    );

                let steam_meta = if !raw_status.is_gog_available() {
                    meta_map.get(&sg.appid)
                } else {
                    None
                };

                GameRecord {
                    steam_appid: sg.appid,
                    title: sg.title.clone(),
                    owned_on_steam: true,
                    on_wishlist: false,
                    on_gog_wishlist: false,
                    playtime_minutes: sg.playtime_minutes,
                    steam_release_year: yr,
                    steam_source: "paste_import".to_string(),
                    steam_base_price: steam_meta.and_then(|m| m.base_price),
                    steam_final_price: steam_meta.and_then(|m| m.final_price),
                    steam_discount_percent: steam_meta.and_then(|m| m.discount_percent),
                    steam_currency: steam_meta.and_then(|m| m.currency.clone()),
                    steam_is_free: steam_meta.is_some_and(|m| m.is_free),
                    steam_discount_end_at: steam_meta.and_then(|m| m.discount_end_at),
                    gog_id: prod.map(|p| p.id.clone()),
                    gog_title: prod.map(|p| p.title.clone()),
                    gog_slug: prod.map(|p| p.slug.clone()),
                    gog_url: prod.map(|p| p.url.clone()),
                    gog_release_year: prod.and_then(|p| p.release_year),
                    gog_coming_soon: prod.is_some_and(|p| p.coming_soon),
                    gog_base_price: prod.and_then(|p| p.base_price),
                    gog_final_price: prod.and_then(|p| p.final_price),
                    gog_discount_percent: prod.and_then(|p| p.discount_percent),
                    gog_currency: prod.and_then(|p| p.currency.clone()),
                    raw_match_status: raw_status,
                    match_status: raw_status,
                    match_reason: decision.map(|d| d.reason.clone()),
                    manual_match_override: None,
                    owned_on_gog_auto,
                    manual_owned_on_gog: None,
                    owned_on_gog: owned_on_gog_auto,
                    owned_gog_id,
                    skipped: false,
                    manual_gog_url: None,
                    updated_at: now.clone(),
                }
            })
            .collect();

        self.db.upsert_games(&records)?;
        let saved_count = records.len();
        drop(records);
        drop(decisions);
        drop(meta_map);
        drop(heroic);
        trim_process_heap();

        if run_gog_check {
            on_progress(SyncProgressEvent {
                phase: "done".to_string(),
                current: saved_count,
                total: saved_count,
                current_title: None,
                message: format!("Imported {} games", saved_count),
            });
        }

        Ok(PasteImportResult {
            parsed_count: parsed.len(),
            saved_count,
        })
    }

    pub fn list_achievement_summaries(
        &self,
        platform: AchievementPlatform,
    ) -> Result<Vec<AchievementGameSummary>, String> {
        self.db.list_achievement_summaries(platform)
    }

    pub fn list_game_achievements(
        &self,
        platform: AchievementPlatform,
        game_id: &str,
    ) -> Result<(Option<AchievementGameSummary>, Vec<AchievementRecord>), String> {
        let summary = self.db.get_achievement_summary(platform, game_id)?;
        let items = self.db.list_game_achievements(platform, game_id)?;
        Ok((summary, items))
    }

    /// Fetch an achievement icon from Steam/GOG CDN with local disk caching and a strict 2 MB streaming cap.
    pub async fn fetch_achievement_icon(&self, raw_url: &str) -> Result<Vec<u8>, String> {
        prune_icon_cache_once();
        let safe_url = validate_achievement_icon_url(raw_url)?;
        let cache_file = icon_cache_dir().map(|d| d.join(format!("{}.img", fnv1a_64_hex(&safe_url))));
        if let Some(ref path) = cache_file {
            if let Ok(bytes) = tokio::fs::read(path).await {
                if !bytes.is_empty() && bytes.len() <= MAX_ICON_BYTES {
                    return Ok(bytes);
                }
            }
        }

        let mut resp = self
            .http
            .get(&safe_url)
            .send()
            .await
            .map_err(|e| format!("Icon fetch failed: {}", e))?;
        if !resp.status().is_success() {
            if let Some(fallback_raw) = steam_community_asset_fallback_url(&safe_url) {
                if let Ok(fallback_url) = validate_achievement_icon_url(&fallback_raw) {
                    if let Ok(fb_resp) = self.http.get(&fallback_url).send().await {
                        if fb_resp.status().is_success() {
                            resp = fb_resp;
                        }
                    }
                }
            }
        }
        if !resp.status().is_success() {
            return Err(format!("Icon HTTP {}", resp.status()));
        }
        if let Some(cl) = resp.content_length() {
            if cl == 0 || cl > MAX_ICON_BYTES as u64 {
                return Err("Icon size out of bounds".to_string());
            }
        }
        let mut vec = Vec::with_capacity(
            resp.content_length()
                .map(|n| (n as usize).min(MAX_ICON_BYTES))
                .unwrap_or(16 * 1024),
        );
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("Icon read failed: {}", e))?
        {
            if vec.len().saturating_add(chunk.len()) > MAX_ICON_BYTES {
                return Err("Icon size out of bounds".to_string());
            }
            vec.extend_from_slice(&chunk);
        }
        if vec.is_empty() {
            return Err("Icon size out of bounds".to_string());
        }
        if let Some(ref path) = cache_file {
            if let Some(parent) = path.parent() {
                let _ = tokio::fs::create_dir_all(parent).await;
            }
            let _ = tokio::fs::write(path, &vec).await;
        }
        Ok(vec)
    }

    /// On-demand single-game achievement fetch (persists results to SQLite).
    pub async fn fetch_game_achievements(
        &self,
        platform: AchievementPlatform,
        game_id: &str,
    ) -> Result<(AchievementGameSummary, Vec<AchievementRecord>), String> {
        let (summary, items) = match platform {
            AchievementPlatform::Steam => {
                let appid: u32 = game_id
                    .trim()
                    .parse()
                    .map_err(|_| format!("Invalid Steam AppID '{}'", game_id))?;
                let settings = self.db.load_settings()?;
                fetch_steam_game_achievements(&self.http, &settings, appid).await
            }
            AchievementPlatform::Gog => {
                let session = ensure_fresh_session(&self.http, &self.db)
                    .await?
                    .ok_or_else(|| {
                        "Sign in to your GOG account in Settings (OAuth) to view GOG achievements."
                            .to_string()
                    })?;
                let cached_cid = self
                    .db
                    .get_achievement_summary(AchievementPlatform::Gog, game_id)
                    .ok()
                    .flatten()
                    .and_then(|s| s.resolved_client_id);
                fetch_gog_game_achievements(
                    &self.http,
                    &session,
                    game_id,
                    cached_cid.as_deref(),
                )
                .await
            }
        };

        self.db.save_game_achievements(&summary, &items)?;
        let returned_items = if summary.status == AchievementSyncStatus::Error {
            self.db
                .list_game_achievements(platform, game_id)
                .unwrap_or_default()
        } else {
            items
        };
        let returned_summary = self
            .db
            .get_achievement_summary(platform, game_id)
            .ok()
            .flatten()
            .unwrap_or(summary);
        Ok((returned_summary, returned_items))
    }

    /// Batch-scan all owned games for a single platform (`Steam` OR `Gog`) to populate overview summaries.
    /// Respects `cancel_flag` between games and persists every completed game immediately to SQLite.
    pub async fn scan_all_achievements<Fp, Fs>(
        &self,
        platform: AchievementPlatform,
        rescan_existing: bool,
        cancel_flag: Arc<AtomicBool>,
        on_progress: Fp,
        on_summary: Fs,
    ) -> Result<AchievementScanSummary, String>
    where
        Fp: Fn(AchievementScanProgress) + Send + Sync + 'static,
        Fs: Fn(AchievementGameSummary) + Send + Sync + 'static,
    {
        let games = self.db.list_games()?;
        let existing_map: HashMap<String, AchievementGameSummary> = self
            .db
            .list_achievement_summaries(platform)?
            .into_iter()
            .map(|s| (s.game_id.clone(), s))
            .collect();

        let mut targets: Vec<(String, String)> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for g in &games {
            let candidate = match platform {
                AchievementPlatform::Steam if g.owned_on_steam && g.is_real_steam_game() => {
                    Some((g.steam_appid.to_string(), g.title.clone()))
                }
                AchievementPlatform::Gog if g.owned_on_gog => g
                    .effective_gog_achievement_id()
                    .map(|id| (id.to_string(), g.title.clone())),
                _ => None,
            };
            let Some((gid, title)) = candidate else {
                continue;
            };
            if !seen.insert(gid.clone()) {
                continue;
            }
            if !rescan_existing {
                if let Some(prev) = existing_map.get(&gid) {
                    if matches!(
                        prev.status,
                        AchievementSyncStatus::Ok | AchievementSyncStatus::NoAchievements
                    ) {
                        continue;
                    }
                }
            }
            targets.push((gid, title));
        }

        if targets.is_empty() {
            return Ok(AchievementScanSummary {
                platform,
                scanned: 0,
                with_achievements: 0,
                with_unlocked: 0,
                failed: 0,
                cancelled: false,
            });
        }

        let gog_session = if platform == AchievementPlatform::Gog {
            let sess = ensure_fresh_session(&self.http, &self.db)
                .await?
                .ok_or_else(|| {
                    "Sign in to your GOG account in Settings (OAuth) before scanning GOG achievements."
                        .to_string()
                })?;
            Some(sess)
        } else {
            None
        };
        let settings = self.db.load_settings()?;
        let steam_cef_addr = if platform == AchievementPlatform::Steam && settings.steam_cef_enabled
        {
            let sp = settings.steam_path.clone();
            tokio::task::spawn_blocking(move || match check_access(&sp) {
                SteamCefAccess::Ready { addr } => Some(addr),
                _ => None,
            })
            .await
            .ok()
            .flatten()
        } else {
            None
        };

        let total = targets.len();
        let mut scanned = 0usize;
        let mut with_achievements = 0usize;
        let mut with_unlocked = 0usize;
        let mut failed = 0usize;
        let mut consecutive_rate_limits = 0usize;
        let mut cancelled = false;
        let shared_cef_session: Option<Arc<std::sync::Mutex<Option<CefSession>>>> =
            steam_cef_addr
                .as_ref()
                .map(|_| Arc::new(std::sync::Mutex::new(None)));

        for (idx, (game_id, title)) in targets.into_iter().enumerate() {
            if cancel_flag.load(Ordering::Relaxed) {
                cancelled = true;
                break;
            }

            on_progress(AchievementScanProgress {
                platform,
                current: idx,
                total,
                current_title: Some(title.clone()),
                message: format!(
                    "Scanning {} achievements ({}/{}) — {}",
                    platform.label(),
                    idx + 1,
                    total,
                    title
                ),
            });

            let (summary, items) = match platform {
                AchievementPlatform::Steam => {
                    let appid = game_id.parse::<u32>().unwrap_or(0);
                    fetch_steam_game_achievements_with_session(
                        &self.http,
                        &settings,
                        appid,
                        steam_cef_addr.as_deref(),
                        shared_cef_session.as_ref().map(Arc::clone),
                    )
                    .await
                }
                AchievementPlatform::Gog => {
                    let sess = gog_session.as_ref().expect("validated above");
                    let cached_cid = existing_map
                        .get(&game_id)
                        .and_then(|s| s.resolved_client_id.as_deref());
                    fetch_gog_game_achievements(&self.http, sess, &game_id, cached_cid).await
                }
            };

            let is_rate_limited = summary
                .last_error
                .as_deref()
                .is_some_and(|e| e.contains("429"));

            let _ = self.db.save_game_achievements(&summary, &items);
            let stored = self
                .db
                .get_achievement_summary(platform, &game_id)
                .ok()
                .flatten()
                .unwrap_or(summary);

            scanned += 1;
            match stored.status {
                AchievementSyncStatus::Ok => {
                    consecutive_rate_limits = 0;
                    if stored.total_count > 0 {
                        with_achievements += 1;
                    }
                    if stored.unlocked_count > 0 {
                        with_unlocked += 1;
                    }
                }
                AchievementSyncStatus::Error => {
                    failed += 1;
                    if is_rate_limited {
                        consecutive_rate_limits += 1;
                    }
                }
                _ => {
                    consecutive_rate_limits = 0;
                }
            }

            on_summary(stored);

            if consecutive_rate_limits >= 3 {
                return Err(format!(
                    "{} rate-limited (HTTP 429) after {} games. Open the Steam desktop client (zero-login CEF) or add a Steam Web API key in Settings.",
                    platform.label(),
                    scanned
                ));
            }

            let delay_ms = if platform == AchievementPlatform::Steam && steam_cef_addr.is_some() {
                25
            } else {
                80
            };
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }

        on_progress(AchievementScanProgress {
            platform,
            current: scanned,
            total,
            current_title: None,
            message: if cancelled {
                format!(
                    "Cancelled {} scan after {}/{} games",
                    platform.label(),
                    scanned,
                    total
                )
            } else {
                format!("Finished scanning {} {} games", scanned, platform.label())
            },
        });

        trim_process_heap();
        Ok(AchievementScanSummary {
            platform,
            scanned,
            with_achievements,
            with_unlocked,
            failed,
            cancelled,
        })
    }
}

fn append_gog_only_records(
    records: &mut Vec<GameRecord>,
    heroic: &HeroicGogLibrary,
    gog_wishlist: &GogWishlist,
    matched_gog_owned_ids: &HashSet<String>,
    matched_gog_wl_ids: &mut HashSet<String>,
    now: &str,
) {
    for item in &heroic.items {
        let norm_title = crate::matcher::normalize_title(&item.title);
        let base_title =
            crate::matcher::normalize_title(&crate::matcher::strip_edition_suffix(&item.title));
        if (!item.id.is_empty() && matched_gog_owned_ids.contains(&item.id))
            || matched_gog_owned_ids.contains(&norm_title)
            || matched_gog_owned_ids.contains(&base_title)
        {
            continue;
        }
        let on_gog_wishlist = gog_wishlist.contains(Some(&item.id), &item.title, Some(&item.title));
        if on_gog_wishlist {
            matched_gog_wl_ids.insert(item.id.clone());
            matched_gog_wl_ids.insert(norm_title.clone());
            matched_gog_wl_ids.insert(base_title.clone());
        }
        records.push(GameRecord {
            steam_appid: synthetic_gog_owned_appid(&item.id, &item.slug),
            title: item.title.clone(),
            owned_on_steam: false,
            on_wishlist: false,
            on_gog_wishlist,
            playtime_minutes: 0,
            steam_release_year: None,
            steam_source: "gog_owned".to_string(),
            steam_base_price: None,
            steam_final_price: None,
            steam_discount_percent: None,
            steam_currency: None,
            steam_is_free: false,
            steam_discount_end_at: None,
            gog_id: if item.id.is_empty() {
                None
            } else {
                Some(item.id.clone())
            },
            gog_title: Some(item.title.clone()),
            gog_slug: Some(item.slug.clone()),
            gog_url: Some(format!("https://www.gog.com/en/game/{}", item.slug)),
            gog_release_year: None,
            gog_coming_soon: false,
            gog_base_price: None,
            gog_final_price: None,
            gog_discount_percent: None,
            gog_currency: None,
            raw_match_status: MatchStatus::Exact,
            match_status: MatchStatus::Exact,
            match_reason: Some("Owned on GOG".to_string()),
            manual_match_override: None,
            owned_on_gog_auto: true,
            manual_owned_on_gog: None,
            owned_on_gog: true,
            owned_gog_id: if item.id.is_empty() {
                None
            } else {
                Some(item.id.clone())
            },
            skipped: false,
            manual_gog_url: None,
            updated_at: now.to_string(),
        });
    }

    for prod in &gog_wishlist.products {
        let norm_title = crate::matcher::normalize_title(&prod.title);
        let base_title =
            crate::matcher::normalize_title(&crate::matcher::strip_edition_suffix(&prod.title));
        if (!prod.id.is_empty() && matched_gog_wl_ids.contains(&prod.id))
            || matched_gog_wl_ids.contains(&norm_title)
            || matched_gog_wl_ids.contains(&base_title)
        {
            continue;
        }
        let owned_gog_id = heroic.find_owned_id(Some(&prod.id), &prod.title, Some(&prod.title));
        let owned_on_gog_auto =
            owned_gog_id.is_some() || heroic.is_owned(Some(&prod.id), &prod.title, Some(&prod.title));
        records.push(GameRecord {
            steam_appid: synthetic_gog_wishlist_appid(&prod.id, &prod.slug),
            title: prod.title.clone(),
            owned_on_steam: false,
            on_wishlist: false,
            on_gog_wishlist: true,
            playtime_minutes: 0,
            steam_release_year: prod.release_year,
            steam_source: "gog_wishlist".to_string(),
            steam_base_price: None,
            steam_final_price: None,
            steam_discount_percent: None,
            steam_currency: None,
            steam_is_free: false,
            steam_discount_end_at: None,
            gog_id: Some(prod.id.clone()),
            gog_title: Some(prod.title.clone()),
            gog_slug: Some(prod.slug.clone()),
            gog_url: Some(prod.url.clone()),
            gog_release_year: prod.release_year,
            gog_coming_soon: prod.coming_soon,
            gog_base_price: prod.base_price,
            gog_final_price: prod.final_price,
            gog_discount_percent: prod.discount_percent,
            gog_currency: prod.currency.clone(),
            raw_match_status: MatchStatus::Exact,
            match_status: MatchStatus::Exact,
            match_reason: Some("Synced from GOG Wishlist".to_string()),
            manual_match_override: None,
            owned_on_gog_auto,
            manual_owned_on_gog: None,
            owned_on_gog: owned_on_gog_auto,
            owned_gog_id,
            skipped: false,
            manual_gog_url: None,
            updated_at: now.to_string(),
        });
    }
}
