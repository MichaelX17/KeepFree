use crate::db::Database;
use crate::export::write_export_file;
use crate::gog::catalog::check_games_batch_on_gog;
use crate::gog::heroic::{
    detect_gog_library_path, fetch_public_gog_profile_games, load_heroic_gog_library,
    synthetic_gog_owned_appid,
};
use crate::gog::wishlist::{
    fetch_public_gog_wishlist, synthetic_gog_wishlist_appid, GogWishlist,
};
use crate::models::{
    AppSettings, DetectedGogLibrary, ExportFormat, GameRecord, LocalSteamAccount, MatchStatus,
    PasteImportResult, SyncProgressEvent, SyncSummary,
};
use crate::steam::api::{
    batch_resolve_store_items, fetch_owned_games_api, fetch_wishlist_appids, resolve_steam_id,
};
use crate::steam::paste::parse_steam_paste;
use crate::steam::vdf::{
    load_local_steam_accounts, load_owned_appids_from_packageinfo, load_owned_games_from_local_vdf,
};
use crate::steam::SteamGame;
use chrono::Utc;
use reqwest::Client;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

pub struct AppState {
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

/// Return freed heap pages from glibc arenas back to the OS after heavy sync/parse bursts.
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

impl AppState {
    pub fn new(db: Database) -> Self {
        let http = Client::builder()
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .timeout(Duration::from_secs(20))
            .pool_max_idle_per_host(2)
            .pool_idle_timeout(Duration::from_secs(15))
            .build()
            .expect("Failed to build reqwest client");
        Self {
            db: Arc::new(db),
            http,
            sync_in_progress: Arc::new(AtomicBool::new(false)),
        }
    }
}

fn mask_settings_for_frontend(mut s: AppSettings) -> AppSettings {
    s.has_steam_api_key = s.has_steam_api_key || !s.steam_api_key.trim().is_empty();
    s.steam_api_key.clear();
    s
}

fn has_parent_dir_traversal(path: &std::path::Path) -> bool {
    path.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
}

fn is_under_allowed_user_roots(path: &std::path::Path) -> bool {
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

fn validate_export_path(path: &std::path::Path, expected_ext: &str) -> Result<PathBuf, String> {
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
    // Resolve the nearest existing ancestor to validate against symlinks/roots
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

fn emit_progress(app: &AppHandle, event: SyncProgressEvent) {
    let _ = app.emit("sync-progress", event);
}

#[tauri::command]
pub fn get_games(state: State<'_, AppState>) -> Result<Vec<GameRecord>, String> {
    state.db.list_games()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.load_settings().map(mask_settings_for_frontend)
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<AppSettings, String> {
    state.db.save_settings(&settings)?;
    state.db.load_settings().map(mask_settings_for_frontend)
}

#[tauri::command]
pub fn detect_local_steam_accounts(
    state: State<'_, AppState>,
    steam_path: Option<String>,
) -> Result<Vec<LocalSteamAccount>, String> {
    let path_str = match steam_path {
        Some(p) if !p.trim().is_empty() => p,
        _ => state.db.load_settings()?.steam_path,
    };
    let validated = validate_local_read_path(&path_str)?;
    load_local_steam_accounts(&validated)
}

#[tauri::command]
pub fn detect_local_gog_library() -> Result<DetectedGogLibrary, String> {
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

#[tauri::command]
pub async fn sync_library(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncSummary, String> {
    let _guard = SyncGuard::acquire(&state.sync_in_progress)?;
    let mut settings = state.db.load_settings()?;
    let mut warnings: Vec<String> = Vec::new();
    let mut merged: HashMap<u32, SteamGame> = HashMap::new();

    // Seed with any previously paste-imported games so paste imports aren't lost on sync
    if let Ok(existing) = state.db.list_games() {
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

    emit_progress(
        &app,
        SyncProgressEvent {
            phase: "steam_resolve".to_string(),
            current: 0,
            total: 1,
            current_title: None,
            message: "Resolving Steam account...".to_string(),
        },
    );

    // Resolve SteamID64 from Steam Profile Link (only fall back to local loginusers.vdf if enabled)
    let resolved_id: Option<String> = if !settings.steam_id_input.trim().is_empty() {
        match resolve_steam_id(
            &state.http,
            &settings.steam_id_input,
            Some(&settings.steam_api_key),
        )
        .await
        {
            Ok(id) => {
                settings.resolved_steam_id = Some(id.clone());
                let _ = state.db.save_settings(&settings);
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
                            let _ = state.db.save_settings(&settings);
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

    // 1. Fetch Owned Games from Steam (priority: Web API key -> Steam Web Login -> automatic local Steam install)
    let mut has_owned_steam = false;
    if let (Some(ref steam_id), false) = (&resolved_id, settings.steam_api_key.trim().is_empty()) {
        emit_progress(
            &app,
            SyncProgressEvent {
                phase: "steam_owned".to_string(),
                current: 0,
                total: 1,
                current_title: None,
                message: "Fetching owned games from Steam Profile API...".to_string(),
            },
        );
        match fetch_owned_games_api(&state.http, steam_id, &settings.steam_api_key).await {
            Ok(games) => {
                has_owned_steam = !games.is_empty();
                for g in games {
                    merged
                        .entry(g.appid)
                        .and_modify(|e| {
                            e.owned_on_steam = true;
                            e.playtime_minutes = e.playtime_minutes.max(g.playtime_minutes);
                            e.title = g.title.clone();
                        })
                        .or_insert(g);
                }
            }
            Err(e) => {
                warnings.push(format!("Steam Profile Owned Games: {}", e));
            }
        }
    }

    // 1b. If no API key was used, check owned AppIDs captured from the built-in Steam Login window
    if !has_owned_steam {
        if let Ok(web_appids) = state.db.load_web_owned_appids() {
            if !web_appids.is_empty() {
                emit_progress(
                    &app,
                    SyncProgressEvent {
                        phase: "steam_owned".to_string(),
                        current: 0,
                        total: web_appids.len(),
                        current_title: None,
                        message: format!(
                            "Resolving {} owned Steam games from Steam Login session...",
                            web_appids.len()
                        ),
                    },
                );
                match batch_resolve_store_items(&state.http, &web_appids).await {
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
                        if added > 0 {
                            has_owned_steam = true;
                        }
                    }
                    Err(e) => warnings.push(format!("Steam Login metadata resolution error: {}", e)),
                }
            }
        }
    }

    // 1c. Automatic fallback to local Steam install (appcache/packageinfo.vdf & appinfo.vdf)
    if !has_owned_steam {
        if let Ok(steam_dir) = validate_local_read_path(&settings.steam_path) {
            let has_local_pkg = steam_dir.join("appcache/packageinfo.vdf").exists();
            if has_local_pkg {
                emit_progress(
                    &app,
                    SyncProgressEvent {
                        phase: "steam_vdf".to_string(),
                        current: 0,
                        total: 1,
                        current_title: None,
                        message: "Reading owned games from local Steam install...".to_string(),
                    },
                );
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
                                emit_progress(
                                    &app,
                                    SyncProgressEvent {
                                        phase: "steam_vdf".to_string(),
                                        current: 0,
                                        total: pkg_appids.len(),
                                        current_title: None,
                                        message: format!(
                                            "Resolving {} AppIDs from local Steam packageinfo.vdf...",
                                            pkg_appids.len()
                                        ),
                                    },
                                );
                                match batch_resolve_store_items(&state.http, &pkg_appids).await {
                                    Ok(meta_map) => {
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
                                        if added > 0 {
                                            has_owned_steam = true;
                                        }
                                    }
                                    Err(e) => warnings.push(format!(
                                        "Local Steam packageinfo metadata resolution error: {}",
                                        e
                                    )),
                                }
                            }
                            Ok(_) => warnings.push("Local packageinfo.vdf contained 0 AppIDs".to_string()),
                            Err(e) => warnings.push(format!("Local Steam VDF unavailable: {}", e)),
                        }
                    }
                }
            }
        }
    }

    if !has_owned_steam && resolved_id.is_some() {
        warnings.push(
            "No Steam owned games found. Click 'Sign in to Steam' in Settings (no API key needed), install/log into Steam locally, or add a Steam Web API key."
                .to_string(),
        );
    }

    // 2. Fetch Steam Wishlist via public IWishlistService + resolve via IStoreBrowseService
    if let Some(ref steam_id) = resolved_id {
        emit_progress(
            &app,
            SyncProgressEvent {
                phase: "steam_wishlist".to_string(),
                current: 0,
                total: 1,
                current_title: None,
                message: "Fetching Steam wishlist...".to_string(),
            },
        );

        match fetch_wishlist_appids(&state.http, steam_id).await {
            Ok(wishlist_ids) if !wishlist_ids.is_empty() => {
                emit_progress(
                    &app,
                    SyncProgressEvent {
                        phase: "steam_wishlist".to_string(),
                        current: 0,
                        total: wishlist_ids.len(),
                        current_title: None,
                        message: format!(
                            "Resolving {} wishlist titles & release dates...",
                            wishlist_ids.len()
                        ),
                    },
                );
                match batch_resolve_store_items(&state.http, &wishlist_ids).await {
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
                    }
                    Err(e) => warnings.push(format!("Wishlist metadata resolution error: {}", e)),
                }
            }
            Ok(_) => {}
            Err(e) => warnings.push(format!("Wishlist fetch skipped: {}", e)),
        }
    }

    // 4. Load GOG Owned Library & GOG Wishlist directly from GOG Profile Link
    // (Local Heronite/Heroic JSON is only used when `use_local_fallbacks` is enabled)
    let mut heroic = if settings.use_local_fallbacks {
        match validate_local_read_path(&settings.heroic_library_path) {
            Ok(p) => load_heroic_gog_library(&p),
            Err(_) => crate::gog::heroic::HeroicGogLibrary::empty(),
        }
    } else {
        crate::gog::heroic::HeroicGogLibrary::empty()
    };
    let mut gog_wishlist = GogWishlist::empty();
    if !settings.gog_username.trim().is_empty() {
        emit_progress(
            &app,
            SyncProgressEvent {
                phase: "gog_owned".to_string(),
                current: 0,
                total: 1,
                current_title: None,
                message: format!(
                    "Fetching live GOG Profile library & wishlist for {}...",
                    settings.gog_username.trim()
                ),
            },
        );
        let (profile_res, wl_res) = tokio::join!(
            fetch_public_gog_profile_games(&state.http, &settings.gog_username),
            fetch_public_gog_wishlist(&state.http, &settings.gog_username)
        );
        match profile_res {
            Ok(profile_lib) => heroic.merge(profile_lib),
            Err(e) => warnings.push(e),
        }
        match wl_res {
            Ok(wl) => gog_wishlist = wl,
            Err(e) => warnings.push(e),
        }
    }

    if merged.is_empty() && heroic.items.is_empty() && gog_wishlist.products.is_empty() {
        return Err(format!(
            "No games found from your Steam or GOG profiles. Check your Profile Links & Steam Web API key in Settings. Details: {}",
            warnings.join(" | ")
        ));
    }

    // 3. Batch-resolve missing release years for Steam games via IStoreBrowseService
    let missing_year_ids: Vec<u32> = merged
        .values()
        .filter(|g| g.release_year.is_none())
        .map(|g| g.appid)
        .collect();

    if !missing_year_ids.is_empty() {
        emit_progress(
            &app,
            SyncProgressEvent {
                phase: "steam_metadata".to_string(),
                current: 0,
                total: missing_year_ids.len(),
                current_title: None,
                message: format!(
                    "Fetching release years for {} Steam games...",
                    missing_year_ids.len()
                ),
            },
        );
        if let Ok(meta_map) = batch_resolve_store_items(&state.http, &missing_year_ids).await {
            for (appid, meta) in meta_map {
                if let Some(game) = merged.get_mut(&appid) {
                    if game.release_year.is_none() {
                        game.release_year = meta.release_year;
                    }
                }
            }
        }
    }

    // 5. Query GOG Catalog concurrently (8 workers) with live sync-progress events
    let gog_inputs: Vec<(u32, String, Option<i32>)> = merged
        .values()
        .map(|g| (g.appid, g.title.clone(), g.release_year))
        .collect();

    let app_clone = app.clone();
    let decisions = check_games_batch_on_gog(&state.http, gog_inputs, 8, move |ev| {
        emit_progress(&app_clone, ev);
    })
    .await;

    let decision_map: HashMap<u32, _> = decisions.into_iter().collect();
    let now = Utc::now().to_rfc3339();
    let mut heroic_matched = 0usize;

    let mut matched_gog_owned_ids: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    let mut matched_gog_wl_ids: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    let mut records: Vec<GameRecord> = merged
        .into_values()
        .map(|sg| {
            let decision = decision_map.get(&sg.appid);
            let raw_status = decision
                .map(|d| d.status)
                .unwrap_or(MatchStatus::Unavailable);
            let reason = decision.map(|d| d.reason.clone());
            let prod = decision.and_then(|d| d.product.as_ref());

            let owned_on_gog_auto = heroic.is_owned(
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

            GameRecord {
                steam_appid: sg.appid,
                title: sg.title,
                owned_on_steam: sg.owned_on_steam,
                on_wishlist: sg.on_wishlist,
                on_gog_wishlist,
                playtime_minutes: sg.playtime_minutes,
                steam_release_year: sg.release_year,
                steam_source: sg.source,
                gog_id: prod.map(|p| p.id.clone()),
                gog_title: prod.map(|p| p.title.clone()),
                gog_slug: prod.map(|p| p.slug.clone()),
                gog_url: prod.map(|p| p.url.clone()),
                gog_release_year: prod.and_then(|p| p.release_year),
                gog_coming_soon: prod.map_or(false, |p| p.coming_soon),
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
                skipped: false,
                manual_gog_url: None,
                updated_at: now.clone(),
            }
        })
        .collect();

    // Add GOG-only owned games (owned in Heronite/Heroic or GOG profile, not on Steam)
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
            match_reason: Some("Owned on GOG (Heronite / GOG Library)".to_string()),
            manual_match_override: None,
            owned_on_gog_auto: true,
            manual_owned_on_gog: None,
            owned_on_gog: true,
            skipped: false,
            manual_gog_url: None,
            updated_at: now.clone(),
        });
    }

    // Add GOG-only wishlist games (wishlisted on GOG.com, not on Steam)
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
        let owned_on_gog_auto = heroic.is_owned(Some(&prod.id), &prod.title, Some(&prod.title));
        records.push(GameRecord {
            steam_appid: synthetic_gog_wishlist_appid(&prod.id, &prod.slug),
            title: prod.title.clone(),
            owned_on_steam: false,
            on_wishlist: false,
            on_gog_wishlist: true,
            playtime_minutes: 0,
            steam_release_year: prod.release_year,
            steam_source: "gog_wishlist".to_string(),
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
            match_reason: Some("Synced from GOG Public Wishlist".to_string()),
            manual_match_override: None,
            owned_on_gog_auto,
            manual_owned_on_gog: None,
            owned_on_gog: owned_on_gog_auto,
            skipped: false,
            manual_gog_url: None,
            updated_at: now.clone(),
        });
    }

    state.db.replace_games(&records)?;
    // Free large sync buffers before computing lightweight SQL summary & trimming glibc arenas
    drop(records);
    drop(decision_map);
    drop(heroic);
    drop(gog_wishlist);
    drop(matched_gog_owned_ids);
    drop(matched_gog_wl_ids);

    settings.last_sync_at = Some(now);
    let _ = state.db.save_settings(&settings);

    let summary = state.db.compute_sync_summary(heroic_matched, warnings)?;
    trim_process_heap();

    emit_progress(
        &app,
        SyncProgressEvent {
            phase: "done".to_string(),
            current: summary.total_games,
            total: summary.total_games,
            current_title: None,
            message: format!("Sync complete — {} games indexed", summary.total_games),
        },
    );

    Ok(summary)
}

#[tauri::command]
pub async fn import_pasted_games(
    app: AppHandle,
    state: State<'_, AppState>,
    raw_text: String,
    run_gog_check: bool,
) -> Result<PasteImportResult, String> {
    let _guard = SyncGuard::acquire(&state.sync_in_progress)?;
    let parsed = parse_steam_paste(&raw_text);
    if parsed.is_empty() {
        return Err(
            "No Steam games detected. Paste copied text containing [Game Name](https://store.steampowered.com/app/<appid>) links."
                .to_string(),
        );
    }

    let settings = state.db.load_settings()?;
    let mut heroic = if settings.use_local_fallbacks {
        match validate_local_read_path(&settings.heroic_library_path) {
            Ok(p) => load_heroic_gog_library(&p),
            Err(_) => crate::gog::heroic::HeroicGogLibrary::empty(),
        }
    } else {
        crate::gog::heroic::HeroicGogLibrary::empty()
    };
    if !settings.gog_username.trim().is_empty() {
        if let Ok(profile_lib) =
            fetch_public_gog_profile_games(&state.http, &settings.gog_username).await
        {
            heroic.merge(profile_lib);
        }
    }
    let appids: Vec<u32> = parsed.iter().map(|g| g.appid).collect();

    // Resolve release years for pasted games so the year-mismatch guard works
    let meta_map = batch_resolve_store_items(&state.http, &appids)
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
        let app_clone = app.clone();
        check_games_batch_on_gog(&state.http, gog_inputs, 8, move |ev| {
            emit_progress(&app_clone, ev);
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
            let owned_on_gog_auto = heroic.is_owned(
                prod.map(|p| p.id.as_str()),
                &sg.title,
                prod.map(|p| p.title.as_str()),
            );

            GameRecord {
                steam_appid: sg.appid,
                title: sg.title.clone(),
                owned_on_steam: true,
                on_wishlist: false,
                on_gog_wishlist: false,
                playtime_minutes: sg.playtime_minutes,
                steam_release_year: yr,
                steam_source: "paste_import".to_string(),
                gog_id: prod.map(|p| p.id.clone()),
                gog_title: prod.map(|p| p.title.clone()),
                gog_slug: prod.map(|p| p.slug.clone()),
                gog_url: prod.map(|p| p.url.clone()),
                gog_release_year: prod.and_then(|p| p.release_year),
                gog_coming_soon: prod.map_or(false, |p| p.coming_soon),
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
                skipped: false,
                manual_gog_url: None,
                updated_at: now.clone(),
            }
        })
        .collect();

    state.db.upsert_games(&records)?;
    let saved_count = records.len();
    drop(records);
    drop(decisions);
    drop(meta_map);
    drop(heroic);
    trim_process_heap();

    if run_gog_check {
        emit_progress(
            &app,
            SyncProgressEvent {
                phase: "done".to_string(),
                current: saved_count,
                total: saved_count,
                current_title: None,
                message: format!("Imported {} games", saved_count),
            },
        );
    }

    Ok(PasteImportResult {
        parsed_count: parsed.len(),
        saved_count,
    })
}

#[tauri::command]
pub async fn refresh_deals(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SyncSummary, String> {
    let _guard = SyncGuard::acquire(&state.sync_in_progress)?;
    let mut settings = state.db.load_settings()?;
    let existing = state.db.list_games()?;
    if existing.is_empty() {
        return Err("No cached games yet. Run Sync Library first.".to_string());
    }

    let mut warnings = Vec::new();
    let mut heroic = if settings.use_local_fallbacks {
        match validate_local_read_path(&settings.heroic_library_path) {
            Ok(p) => load_heroic_gog_library(&p),
            Err(_) => crate::gog::heroic::HeroicGogLibrary::empty(),
        }
    } else {
        crate::gog::heroic::HeroicGogLibrary::empty()
    };
    let mut gog_owned_fetch_ok = settings.use_local_fallbacks;
    let mut gog_wishlist = GogWishlist::empty();
    let mut gog_wishlist_fetch_ok = false;

    if !settings.gog_username.trim().is_empty() {
        let (profile_res, wl_res) = tokio::join!(
            fetch_public_gog_profile_games(&state.http, &settings.gog_username),
            fetch_public_gog_wishlist(&state.http, &settings.gog_username)
        );
        match profile_res {
            Ok(profile_lib) => {
                heroic.merge(profile_lib);
                gog_owned_fetch_ok = true;
            }
            Err(e) => warnings.push(e),
        }
        match wl_res {
            Ok(wl) => {
                gog_wishlist = wl;
                gog_wishlist_fetch_ok = true;
            }
            Err(e) => warnings.push(e),
        }
    }

    // Only re-query live GOG prices/discounts for unowned, non-skipped GOG-available/review games
    let to_refresh: Vec<(u32, String, Option<i32>)> = existing
        .iter()
        .filter(|g| {
            !g.owned_on_gog
                && !g.skipped
                && (g.match_status.is_gog_available() || g.match_status == MatchStatus::NeedsReview)
        })
        .map(|g| (g.steam_appid, g.title.clone(), g.steam_release_year))
        .collect();

    emit_progress(
        &app,
        SyncProgressEvent {
            phase: "refresh_deals".to_string(),
            current: 0,
            total: to_refresh.len().max(1),
            current_title: None,
            message: format!(
                "Refreshing live GOG prices for {} To-Buy games...",
                to_refresh.len()
            ),
        },
    );

    let app_clone = app.clone();
    let decisions: HashMap<u32, _> =
        check_games_batch_on_gog(&state.http, to_refresh, 8, move |ev| {
            emit_progress(&app_clone, ev);
        })
        .await
        .into_iter()
        .collect();

    let now = Utc::now().to_rfc3339();
    let mut heroic_matched = 0usize;
    let mut matched_gog_owned_ids: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    let mut matched_gog_wl_ids: std::collections::HashSet<String> =
        std::collections::HashSet::new();

    let mut updated: Vec<GameRecord> = existing
        .into_iter()
        .filter(|g| {
            // Prune stale synthetic GOG-only rows when fresh GOG data was successfully fetched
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

            if gog_owned_fetch_ok {
                let auto_owned = heroic.is_owned(
                    g.gog_id.as_deref(),
                    &g.title,
                    g.gog_title.as_deref(),
                );
                g.owned_on_gog_auto = auto_owned;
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

    // Also ensure all GOG-only owned games from Heronite/Heroic are present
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
        updated.push(GameRecord {
            steam_appid: synthetic_gog_owned_appid(&item.id, &item.slug),
            title: item.title.clone(),
            owned_on_steam: false,
            on_wishlist: false,
            on_gog_wishlist,
            playtime_minutes: 0,
            steam_release_year: None,
            steam_source: "gog_owned".to_string(),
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
            match_reason: Some("Owned on GOG (Heronite / GOG Library)".to_string()),
            manual_match_override: None,
            owned_on_gog_auto: true,
            manual_owned_on_gog: None,
            owned_on_gog: true,
            skipped: false,
            manual_gog_url: None,
            updated_at: now.clone(),
        });
    }

    // Also add GOG-only wishlist games from public GOG Wishlist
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
        let owned_on_gog_auto = heroic.is_owned(Some(&prod.id), &prod.title, Some(&prod.title));
        updated.push(GameRecord {
            steam_appid: synthetic_gog_wishlist_appid(&prod.id, &prod.slug),
            title: prod.title.clone(),
            owned_on_steam: false,
            on_wishlist: false,
            on_gog_wishlist: true,
            playtime_minutes: 0,
            steam_release_year: prod.release_year,
            steam_source: "gog_wishlist".to_string(),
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
            match_reason: Some("Synced from GOG Public Wishlist".to_string()),
            manual_match_override: None,
            owned_on_gog_auto,
            manual_owned_on_gog: None,
            owned_on_gog: owned_on_gog_auto,
            skipped: false,
            manual_gog_url: None,
            updated_at: now.clone(),
        });
    }

    state.db.replace_games(&updated)?;
    drop(updated);
    drop(decisions);
    drop(heroic);
    drop(gog_wishlist);
    drop(matched_gog_owned_ids);
    drop(matched_gog_wl_ids);

    settings.last_sync_at = Some(now);
    let _ = state.db.save_settings(&settings);

    let summary = state.db.compute_sync_summary(heroic_matched, warnings)?;
    trim_process_heap();

    emit_progress(
        &app,
        SyncProgressEvent {
            phase: "done".to_string(),
            current: summary.total_games,
            total: summary.total_games,
            current_title: None,
            message: "Deals & prices refreshed".to_string(),
        },
    );

    Ok(summary)
}

#[tauri::command]
pub fn set_match_override(
    state: State<'_, AppState>,
    steam_appid: u32,
    status: Option<MatchStatus>,
) -> Result<(), String> {
    state.db.set_match_override(steam_appid, status)
}

#[tauri::command]
pub fn set_manual_gog_override(
    state: State<'_, AppState>,
    steam_appid: u32,
    status: Option<MatchStatus>,
    gog_url: Option<String>,
) -> Result<(), String> {
    let validated_url = match gog_url {
        Some(raw) if !raw.trim().is_empty() => {
            let trimmed = raw.trim().to_string();
            let parsed = reqwest::Url::parse(&trimmed)
                .map_err(|_| "Manual GOG URL must be a valid https://www.gog.com/... URL".to_string())?;
            let host = parsed.host_str().unwrap_or("");
            if parsed.scheme() != "https" || !(host == "gog.com" || host.ends_with(".gog.com")) {
                return Err("Manual GOG URL must be an https:// gog.com link".to_string());
            }
            Some(trimmed)
        }
        _ => None,
    };
    state
        .db
        .set_manual_gog_override(steam_appid, status, validated_url)
}

#[tauri::command]
pub fn toggle_owned_on_gog(
    state: State<'_, AppState>,
    steam_appid: u32,
    owned: bool,
) -> Result<(), String> {
    state.db.set_owned_on_gog_override(steam_appid, Some(owned))
}

#[tauri::command]
pub fn toggle_skipped(
    state: State<'_, AppState>,
    steam_appid: u32,
    skipped: bool,
) -> Result<(), String> {
    state.db.set_skipped(steam_appid, skipped)
}

#[tauri::command]
pub fn export_report(
    state: State<'_, AppState>,
    path: String,
    format: ExportFormat,
) -> Result<String, String> {
    let expected_ext = match format {
        ExportFormat::Txt => "txt",
        ExportFormat::Csv => "csv",
        ExportFormat::Json => "json",
    };
    let target = validate_export_path(&PathBuf::from(&path), expected_ext)?;
    let games = state.db.list_games()?;
    write_export_file(&target, format, &games)?;
    Ok(path)
}

#[tauri::command]
pub fn export_report_to_desktop(
    state: State<'_, AppState>,
    format: ExportFormat,
) -> Result<String, String> {
    let games = state.db.list_games()?;
    let desktop = dirs::desktop_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| "Could not determine Desktop or Home directory".to_string())?;
    let ext = match format {
        ExportFormat::Txt => "txt",
        ExportFormat::Csv => "csv",
        ExportFormat::Json => "json",
    };
    let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
    let target = desktop.join(format!("keepfree_report_{}.{}", timestamp, ext));
    write_export_file(&target, format, &games)?;
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
pub fn clear_library(state: State<'_, AppState>) -> Result<(), String> {
    let _ = state.db.save_web_owned_appids(&[]);
    let res = state.db.clear_games();
    trim_process_heap();
    res
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SteamLoginCompletePayload {
    owned_count: usize,
    steam_id: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
struct DynamicStoreUserData {
    #[serde(rename = "rgOwnedApps", default)]
    rg_owned_apps: Vec<u32>,
}

fn extract_steam_id_from_cookie(cookie_val: &str) -> Option<String> {
    let decoded = urlencoding::decode(cookie_val)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| cookie_val.to_string());
    let prefix = decoded.split("||").next().unwrap_or("").trim();
    if prefix.len() == 17 && prefix.chars().all(|c| c.is_ascii_digit()) {
        Some(prefix.to_string())
    } else {
        None
    }
}

#[tauri::command]
pub fn open_steam_login(app: AppHandle) -> Result<(), String> {
    if let Some(existing) = app.get_webview_window("steam-login") {
        let _ = existing.set_focus();
        return Ok(());
    }

    let login_url: tauri::Url =
        "https://store.steampowered.com/login/?redir=dynamicstore%2Fuserdata%2F"
            .parse()
            .map_err(|e| format!("Invalid Steam login URL: {}", e))?;

    let captured = Arc::new(AtomicBool::new(false));
    let app_handle = app.clone();

    let mut builder = tauri::WebviewWindowBuilder::new(
        &app,
        "steam-login",
        tauri::WebviewUrl::External(login_url),
    )
    .title("Sign in to Steam — KeepFree")
    .inner_size(940.0, 740.0)
    .center()
    .incognito(true);

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone()).map_err(|e| format!("Failed to set Steam login window icon: {}", e))?;
    }

    builder
        .on_page_load(move |webview, payload| {
            if payload.event() != tauri::webview::PageLoadEvent::Finished {
                return;
            }
            let url = payload.url();
            let host = url.host_str().unwrap_or("");
            if url.scheme() != "https"
                || !(host == "steampowered.com" || host.ends_with(".steampowered.com"))
                || url.path().starts_with("/login")
            {
                return;
            }

            let Ok(cookies) = webview.cookies_for_url(url.clone()) else {
                return;
            };

            let mut has_login_cookie = false;
            let mut detected_steam_id: Option<String> = None;
            let mut cookie_pairs: Vec<String> = Vec::new();
            for c in &cookies {
                if c.name() == "steamLoginSecure" && !c.value().trim().is_empty() {
                    has_login_cookie = true;
                    detected_steam_id = extract_steam_id_from_cookie(c.value());
                    cookie_pairs.push(format!("{}={}", c.name(), c.value()));
                } else if c.name() == "sessionid" && !c.value().trim().is_empty() {
                    cookie_pairs.push(format!("{}={}", c.name(), c.value()));
                }
            }

            if !has_login_cookie {
                return;
            }
            if captured
                .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                .is_err()
            {
                return;
            }

            let cookie_header = cookie_pairs.join("; ");
            let app_clone = app_handle.clone();
            let captured_clone = captured.clone();
            let webview_clone = webview.clone();

            tauri::async_runtime::spawn(async move {
                let state = app_clone.state::<AppState>();
                let resp = state
                    .http
                    .get("https://store.steampowered.com/dynamicstore/userdata/")
                    .header(reqwest::header::COOKIE, cookie_header)
                    .send()
                    .await;

                let parsed_ids = match resp {
                    Ok(r) if r.status().is_success() => r
                        .json::<DynamicStoreUserData>()
                        .await
                        .ok()
                        .map(|d| d.rg_owned_apps),
                    _ => None,
                };

                if let Some(mut owned_ids) = parsed_ids {
                    owned_ids.retain(|&id| id > 0);
                    owned_ids.sort_unstable();
                    owned_ids.dedup();
                    if !owned_ids.is_empty() {
                        let _ = state.db.save_web_owned_appids(&owned_ids);
                        if let Some(ref sid) = detected_steam_id {
                            if let Ok(mut s) = state.db.load_settings() {
                                if s.steam_id_input.trim().is_empty() {
                                    s.steam_id_input = sid.clone();
                                    s.resolved_steam_id = Some(sid.clone());
                                    let _ = state.db.save_settings(&s);
                                }
                            }
                        }
                        let _ = app_clone.emit(
                            "steam-login-complete",
                            SteamLoginCompletePayload {
                                owned_count: owned_ids.len(),
                                steam_id: detected_steam_id,
                            },
                        );
                        let _ = webview_clone.close();
                        return;
                    }
                }

                // Allow retry on subsequent page load if userdata was empty
                captured_clone.store(false, Ordering::SeqCst);
            });
        })
        .build()
        .map_err(|e| format!("Failed to open Steam login window: {}", e))?;

    Ok(())
}
