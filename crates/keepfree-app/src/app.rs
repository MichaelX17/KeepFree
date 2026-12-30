use crate::theme::{compute_theme, ComputedTheme, ThemeState};
use crate::ui::achievements::{
    render_achievements_screen, AchievementsAction, AchievementsState, SelectedAchievementGame,
};
use crate::ui::bento::{render_bento, BentoAction};
use crate::ui::inspector::{render_inspector_panel, InspectorAction, InspectorState};
use crate::ui::modals::paste::{render_paste_modal, PasteImportModalState};
use crate::ui::modals::settings::{
    render_settings_modal, SettingsAction, SettingsModalState,
};
use crate::ui::modals::theme::render_theme_modal;
use crate::ui::progress::render_progress_banner;
use crate::ui::sidebar::render_sidebar;
use crate::ui::table::{render_table_card, RowAction, TableFilters};
use crate::ui::toast::ToastKind;
use crate::ui::topbar::{render_topbar, TopBarAction};
use crate::ui::widgets::paint_ambient_canvas_glow;
use crate::worker::{BackgroundWorker, WorkerCommand, WorkerEvent};
use egui::{ColorImage, TextureHandle, TextureOptions};
use keepfree_core::models::{
    AchievementPlatform, AppSettings, ExportFormat, GameRecord, MatchStatus, SteamCefAccess,
    SyncProgressEvent,
};
use keepfree_core::service::{validate_external_store_url, KeepFreeService};
use std::collections::HashSet;
use std::sync::Arc;

const LOGO_PNG: &[u8] = include_bytes!("../assets/app-logo.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilterTab {
    All,
    ToBuy,
    GogOwned,
    GogWishlist,
    GogUserWishlist,
    NonGogOwned,
    NonGogWishlist,
    NeedsReview,
    OwnedOnGog,
    Skipped,
    SteamAchievements,
    GogAchievements,
}

impl FilterTab {
    pub fn title(self) -> &'static str {
        match self {
            FilterTab::ToBuy => "To Buy on GOG",
            FilterTab::All => "All Indexed Games",
            FilterTab::GogOwned => "GOG Available — Owned on Steam",
            FilterTab::GogWishlist => "GOG Available — Steam Wishlist",
            FilterTab::GogUserWishlist => "GOG.com Wishlist",
            FilterTab::NonGogOwned => "Steam-Only — Owned on Steam",
            FilterTab::NonGogWishlist => "Steam-Only — Wishlist",
            FilterTab::NeedsReview => "Matches Needing Review",
            FilterTab::OwnedOnGog => "Already Owned on GOG",
            FilterTab::Skipped => "Skipped Games",
            FilterTab::SteamAchievements => "Steam Achievements",
            FilterTab::GogAchievements => "GOG Achievements",
        }
    }

    pub fn achievement_platform(self) -> Option<AchievementPlatform> {
        match self {
            FilterTab::SteamAchievements => Some(AchievementPlatform::Steam),
            FilterTab::GogAchievements => Some(AchievementPlatform::Gog),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortField {
    Title,
    Playtime,
    Price,
    Discount,
    ReleaseYear,
}

impl SortField {
    pub const ALL: [SortField; 5] = [
        SortField::Title,
        SortField::Playtime,
        SortField::Price,
        SortField::Discount,
        SortField::ReleaseYear,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortField::Title => "Sort: Name",
            SortField::Playtime => "Sort: Playtime",
            SortField::Price => "Sort: Price",
            SortField::Discount => "Sort: Discount %",
            SortField::ReleaseYear => "Sort: Release Year",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Default, Clone)]
pub struct TabCounts {
    pub all: usize,
    pub to_buy: usize,
    pub gog_owned: usize,
    pub gog_wishlist: usize,
    pub gog_user_wishlist: usize,
    pub non_gog_owned: usize,
    pub non_gog_wishlist: usize,
    pub needs_review: usize,
    pub owned_on_gog: usize,
    pub skipped: usize,
}

#[derive(Debug, Default, Clone)]
pub struct MemoizedStats {
    pub tab_counts: TabCounts,
    pub active_gog_pool_len: usize,
    pub migrated: usize,
    pub left_to_buy_len: usize,
    pub migration_pct: u32,
    pub gog_coverage_pct: u32,
    pub non_gog_count: usize,
    pub owned_steam_count: usize,
    pub wishlist_only_count: usize,
    pub owned_on_gog_total: usize,
    pub final_cost: f64,
    pub savings: f64,
    pub on_sale_count: usize,
    pub not_on_gog_wl_count: usize,
    pub primary_currency: String,
    pub mixed_currencies: bool,
    // Pre-formatted strings (memoized on games_version change for 0 allocs/frame)
    pub migrated_str: String,
    pub left_to_buy_str: String,
    pub active_gog_pool_str: String,
    pub non_gog_str: String,
    pub total_all_str: String,
    pub steam_owned_wl_str: String,
    pub owned_on_gog_total_str: String,
    pub budget_price_str: String,
    pub budget_meta_str: String,
    pub on_sale_pill_str: String,
    pub not_on_wl_pill_str: String,
    pub migration_pct_str: String,
    pub sidebar_goal_sub_str: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FilterKey {
    games_version: u64,
    active_tab: FilterTab,
    only_on_sale: bool,
    only_not_on_gog_wishlist: bool,
    hide_owned_on_gog: bool,
    search_query: String,
    sort_field: SortField,
    sort_dir: SortDirection,
}

pub struct KeepFreeApp {
    service: Arc<KeepFreeService>,
    worker: BackgroundWorker,

    games: Vec<GameRecord>,
    games_version: u64,
    stats_version: u64,
    stats: MemoizedStats,
    filter_key: Option<FilterKey>,
    filtered_indices: Vec<usize>,

    settings: AppSettings,
    steam_cef: SteamCefAccess,

    active_tab: FilterTab,
    only_on_sale: bool,
    only_not_on_gog_wishlist: bool,
    hide_owned_on_gog: bool,
    search_query: String,
    sort_field: SortField,
    sort_dir: SortDirection,

    syncing: bool,
    sync_progress: Option<SyncProgressEvent>,
    sync_fallback_msg: Option<String>,

    theme_state: ThemeState,
    theme_snapshot: Option<ThemeState>,
    computed_theme: ComputedTheme,
    theme_open: bool,
    settings_modal: SettingsModalState,
    inspector: InspectorState,
    paste_modal: PasteImportModalState,
    achievements: AchievementsState,
    toasts: egui_notify::Toasts,
    last_sync_warnings: Vec<String>,
    warnings_open: bool,
    logo_texture: Option<TextureHandle>,
}

impl KeepFreeApp {
    pub fn new(cc: &eframe::CreationContext<'_>, service: Arc<KeepFreeService>) -> Self {
        // Load persisted theme from SQLite (or default Midnight Neon)
        let theme_state: ThemeState = service
            .db
            .load_theme_json()
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default();
        let computed_theme = compute_theme(&theme_state);
        computed_theme.apply_to_egui(&cc.egui_ctx);

        let logo_texture = load_logo_texture(&cc.egui_ctx);

        let worker = BackgroundWorker::new(Arc::clone(&service), cc.egui_ctx.clone());
        worker.send(WorkerCommand::LoadInitial);
        worker.send(WorkerCommand::CheckSteamCef);
        worker.send(WorkerCommand::LoadAchievementSummaries(
            AchievementPlatform::Steam,
        ));
        worker.send(WorkerCommand::LoadAchievementSummaries(
            AchievementPlatform::Gog,
        ));

        Self {
            service,
            worker,
            games: Vec::new(),
            games_version: 1,
            stats_version: 0,
            stats: MemoizedStats::default(),
            filter_key: None,
            filtered_indices: Vec::new(),
            settings: AppSettings::default(),
            steam_cef: SteamCefAccess::Closed,
            active_tab: FilterTab::ToBuy,
            only_on_sale: false,
            only_not_on_gog_wishlist: false,
            hide_owned_on_gog: false,
            search_query: String::new(),
            sort_field: SortField::Title,
            sort_dir: SortDirection::Asc,
            syncing: false,
            sync_progress: None,
            sync_fallback_msg: None,
            theme_state,
            theme_snapshot: None,
            computed_theme,
            theme_open: false,
            settings_modal: SettingsModalState::default(),
            inspector: InspectorState::default(),
            paste_modal: PasteImportModalState::default(),
            achievements: AchievementsState::default(),
            toasts: egui_notify::Toasts::default()
                .with_anchor(egui_notify::Anchor::BottomRight)
                .with_margin(egui::vec2(16.0, 36.0)),
            last_sync_warnings: Vec::new(),
            warnings_open: false,
            logo_texture,
        }
    }

    fn close_all_modals(&mut self) {
        self.theme_open = false;
        self.theme_snapshot = None;
        self.settings_modal.open = false;
        self.paste_modal.open = false;
    }

    fn show_toast(&mut self, msg: impl Into<String>, kind: ToastKind) {
        let text = msg.into();
        match kind {
            ToastKind::Success => {
                self.toasts
                    .success(text)
                    .duration(Some(std::time::Duration::from_secs(4)));
            }
            ToastKind::Error => {
                self.toasts
                    .error(text)
                    .duration(Some(std::time::Duration::from_secs(7)));
            }
        }
    }

    fn persist_and_apply_theme(&mut self, ctx: &egui::Context) {
        self.computed_theme = compute_theme(&self.theme_state);
        self.computed_theme.apply_to_egui(ctx);
        if let Ok(json) = serde_json::to_string(&self.theme_state) {
            let _ = self.service.db.save_theme_json(&json);
        }
    }

    fn start_sync(&mut self) {
        if self.syncing {
            return;
        }
        self.syncing = true;
        self.sync_progress = None;
        self.sync_fallback_msg = Some("Starting library sync...".to_string());
        self.worker.send(WorkerCommand::SyncLibrary);
    }

    fn open_external_url(&mut self, url: &str) {
        match validate_external_store_url(url) {
            Ok(safe_url) => {
                if let Err(e) = open::that(&safe_url) {
                    self.show_toast(format!("Could not open browser: {}", e), ToastKind::Error);
                }
            }
            Err(e) => self.show_toast(e, ToastKind::Error),
        }
    }

    fn trigger_export_dialog(&mut self, format: ExportFormat) {
        let ext = format.extension();
        let default_name = format!("keepfree_report.{}", ext);
        let picked = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(ext.to_ascii_uppercase(), &[ext])
            .save_file();
        if let Some(mut path) = picked {
            if path.extension().and_then(|e| e.to_str()) != Some(ext) {
                path.set_extension(ext);
            }
            self.worker
                .send(WorkerCommand::ExportToPath { path, format });
        }
    }

    fn drain_worker_events(&mut self, ctx: &egui::Context) {
        while let Some(ev) = self.worker.try_recv() {
            match ev {
                WorkerEvent::DataLoaded { games, settings } => {
                    self.games = games;
                    self.settings = settings;
                    self.games_version = self.games_version.wrapping_add(1);
                }
                WorkerEvent::SteamCefStatus(status) => {
                    self.steam_cef = status;
                }
                WorkerEvent::SyncProgress(progress) => {
                    self.sync_progress = Some(progress);
                }
                WorkerEvent::SyncFinished(res) => {
                    self.syncing = false;
                    self.sync_progress = None;
                    self.sync_fallback_msg = None;
                    match res {
                        Ok(summary) => {
                            self.last_sync_warnings = summary.warnings.clone();
                            let warn_suffix = if summary.warnings.is_empty() {
                                String::new()
                            } else {
                                format!(
                                    " ({} notice{} — see status bar)",
                                    summary.warnings.len(),
                                    if summary.warnings.len() > 1 { "s" } else { "" }
                                )
                            };
                            self.show_toast(
                                format!(
                                    "Synced {} games — {} on GOG, {} need review{}",
                                    summary.total_games,
                                    summary.gog_available_count,
                                    summary.needs_review_count,
                                    warn_suffix
                                ),
                                ToastKind::Success,
                            );
                        }
                        Err(e) => self.show_toast(e, ToastKind::Error),
                    }
                }
                WorkerEvent::RefreshFinished(res) => {
                    self.syncing = false;
                    self.sync_progress = None;
                    self.sync_fallback_msg = None;
                    match res {
                        Ok(summary) => self.show_toast(
                            format!(
                                "Refreshed live GOG & Steam deals — {} GOG-available games tracked",
                                summary.gog_available_count
                            ),
                            ToastKind::Success,
                        ),
                        Err(e) => self.show_toast(e, ToastKind::Error),
                    }
                }
                WorkerEvent::PasteFinished(res) => {
                    self.syncing = false;
                    self.sync_progress = None;
                    self.sync_fallback_msg = None;
                    match res {
                        Ok(r) => {
                            self.paste_modal.clear();
                            self.show_toast(
                                format!("Imported {} Steam games from paste.", r.saved_count),
                                ToastKind::Success,
                            );
                        }
                        Err(e) => self.show_toast(e, ToastKind::Error),
                    }
                }
                WorkerEvent::SettingsSaved(res) => {
                    self.settings_modal.saving = false;
                    match res {
                        Ok(saved) => {
                            self.settings = saved;
                            self.settings_modal.open = false;
                            self.worker.send(WorkerCommand::CheckSteamCef);
                            self.show_toast("Settings saved.", ToastKind::Success);
                        }
                        Err(e) => {
                            self.settings_modal.error_msg =
                                Some(format!("Failed to save settings: {}", e));
                        }
                    }
                }
                WorkerEvent::LibraryCleared(res) => match res {
                    Ok(()) => {
                        self.settings_modal.open = false;
                        self.show_toast(
                            "Cleared cached games (manual overrides preserved).",
                            ToastKind::Success,
                        );
                    }
                    Err(e) => {
                        self.settings_modal.error_msg =
                            Some(format!("Failed to clear library: {}", e));
                    }
                },
                WorkerEvent::LocalSteamAccountsDetected(res) => match res {
                    Ok(accounts) => {
                        let count = accounts.len();
                        if let Some(first) = accounts.first() {
                            self.settings_modal.draft.steam_id_input = first.steam_id.clone();
                        }
                        self.settings_modal.local_accounts = accounts;
                        self.settings_modal.detect_msg = Some((
                            if count > 0 {
                                format!("Detected {} local account(s) from loginusers.vdf", count)
                            } else {
                                "loginusers.vdf found, but no Steam accounts listed.".to_string()
                            },
                            count == 0,
                        ));
                    }
                    Err(e) => self.settings_modal.detect_msg = Some((e, true)),
                },
                WorkerEvent::LocalGogDetected(res) => match res {
                    Ok(det) => {
                        self.settings_modal.draft.heroic_library_path = det.path;
                        self.settings_modal.gog_detect_msg = Some((
                            format!("Detected {} owned GOG games from {}", det.count, det.source),
                            false,
                        ));
                    }
                    Err(e) => self.settings_modal.gog_detect_msg = Some((e, true)),
                },
                WorkerEvent::OverrideError(e) => self.show_toast(e, ToastKind::Error),
                WorkerEvent::ManualOverrideSaved(res) => {
                    self.inspector.saving = false;
                    match res {
                        Ok(()) => {
                            self.inspector.sync_from_games(&self.games);
                            self.show_toast("Saved GOG match override.", ToastKind::Success);
                        }
                        Err(e) => self.inspector.error = Some(e),
                    }
                }
                WorkerEvent::ExportFinished(res) => match res {
                    Ok(path) => {
                        self.show_toast(format!("Exported report to {}", path), ToastKind::Success)
                    }
                    Err(e) => self.show_toast(format!("Export failed: {}", e), ToastKind::Error),
                },
                WorkerEvent::GogLoginWindowResult {
                    outcome,
                    reveal_browser_fallback,
                } => {
                    self.settings_modal.gog_window_busy = false;
                    if reveal_browser_fallback {
                        self.settings_modal.show_gog_browser_fallback = true;
                    }
                    match outcome {
                        Ok(username) => {
                            self.settings_modal.gog_notice = Some((
                                format!("Signed in to GOG as {} — syncing library...", username),
                                false,
                            ));
                            self.show_toast(
                                format!("Connected to GOG as {} — syncing library...", username),
                                ToastKind::Success,
                            );
                            self.start_sync();
                        }
                        Err(msg) if !msg.is_empty() => {
                            self.settings_modal.gog_notice = Some((msg.clone(), true));
                            self.show_toast(msg, ToastKind::Error);
                        }
                        Err(_) => {}
                    }
                }
                WorkerEvent::GogLoggedOut(res) => match res {
                    Ok(()) => {
                        self.settings_modal.gog_notice =
                            Some(("Signed out of GOG.".to_string(), false));
                        self.show_toast("Signed out of GOG.", ToastKind::Success);
                    }
                    Err(e) => self.show_toast(e, ToastKind::Error),
                },
                WorkerEvent::SteamLoginWindowResult { outcome, cancelled } => {
                    self.settings_modal.steam_window_busy = false;
                    if cancelled {
                        continue;
                    }
                    match outcome {
                        Ok((owned_count, wl_count, _)) => {
                            let extra = if wl_count > 0 {
                                format!(" + {} wishlist items", wl_count)
                            } else {
                                String::new()
                            };
                            self.settings_modal.steam_notice = Some((
                                format!(
                                    "Steam sign-in captured {} owned apps{} — syncing library...",
                                    owned_count, extra
                                ),
                                false,
                            ));
                            self.show_toast(
                                format!(
                                    "Steam sign-in captured {} owned apps{} — syncing library...",
                                    owned_count, extra
                                ),
                                ToastKind::Success,
                            );
                            self.start_sync();
                        }
                        Err(e) => {
                            self.settings_modal.steam_notice = Some((e.clone(), true));
                            self.show_toast(e, ToastKind::Error);
                        }
                    }
                }
                WorkerEvent::AchievementSummariesLoaded {
                    platform,
                    summaries,
                } => {
                    self.achievements
                        .for_platform_mut(platform)
                        .set_summaries(summaries);
                }
                WorkerEvent::AchievementSummaryUpdated(summary) => {
                    self.achievements
                        .for_platform_mut(summary.platform)
                        .upsert_summary(summary);
                }
                WorkerEvent::AchievementScanProgress(prog) => {
                    self.achievements.scan_progress = Some(prog);
                }
                WorkerEvent::AchievementScanFinished(res) => {
                    self.achievements.scanning_platform = None;
                    self.achievements.scan_progress = None;
                    match res {
                        Ok(sum) => {
                            if sum.scanned == 0 && !sum.cancelled {
                                self.show_toast(
                                    format!(
                                        "All owned {} games are already scanned (use Rescan All to refresh).",
                                        sum.platform.label()
                                    ),
                                    ToastKind::Success,
                                );
                            } else {
                                let prefix = if sum.cancelled {
                                    "Scan cancelled"
                                } else {
                                    "Scan complete"
                                };
                                let fail_part = if sum.failed > 0 {
                                    format!(", {} failed", sum.failed)
                                } else {
                                    String::new()
                                };
                                self.show_toast(
                                    format!(
                                        "{}: {} {} games scanned ({} with ≥1 unlocked{})",
                                        prefix,
                                        sum.scanned,
                                        sum.platform.label(),
                                        sum.with_unlocked,
                                        fail_part
                                    ),
                                    if sum.failed > 0 && sum.with_achievements == 0 {
                                        ToastKind::Error
                                    } else {
                                        ToastKind::Success
                                    },
                                );
                            }
                        }
                        Err(e) => self.show_toast(e, ToastKind::Error),
                    }
                }
                WorkerEvent::GameAchievementsCached {
                    platform,
                    game_id,
                    summary,
                    items,
                    will_fetch,
                } => {
                    self.achievements
                        .for_platform_mut(platform)
                        .apply_detail_data(&game_id, summary, items, !will_fetch, None);
                }
                WorkerEvent::GameAchievementsFetched {
                    platform,
                    game_id,
                    result,
                } => match result {
                    Ok((summary, items)) => {
                        self.achievements.for_platform_mut(platform).apply_detail_data(
                            &game_id,
                            Some(summary),
                            items,
                            true,
                            None,
                        );
                    }
                    Err(e) => {
                        self.achievements.for_platform_mut(platform).apply_detail_data(
                            &game_id,
                            None,
                            Vec::new(),
                            true,
                            Some(e.clone()),
                        );
                        self.show_toast(e, ToastKind::Error);
                    }
                },
                WorkerEvent::AchievementIconDecoded { url, image } => {
                    self.achievements.insert_decoded_icon(ctx, url, image);
                }
            }
        }
    }

    fn open_achievement_game(&mut self, game: SelectedAchievementGame, force_refresh: bool) {
        let platform = game.platform;
        let game_id = game.game_id.clone();
        self.achievements.clear_detail_textures();
        self.achievements.for_platform_mut(platform).open_game(game);
        self.active_tab = match platform {
            AchievementPlatform::Steam => FilterTab::SteamAchievements,
            AchievementPlatform::Gog => FilterTab::GogAchievements,
        };
        self.worker.send(WorkerCommand::OpenGameAchievements {
            platform,
            game_id,
            force_refresh,
        });
    }

    fn ensure_stats_and_filter(&mut self) {
        if self.stats_version != self.games_version {
            self.stats = compute_stats(&self.games);
            self.stats_version = self.games_version;
        }

        let needs_refilter = match &self.filter_key {
            Some(prev) => {
                prev.games_version != self.games_version
                    || prev.active_tab != self.active_tab
                    || prev.only_on_sale != self.only_on_sale
                    || prev.only_not_on_gog_wishlist != self.only_not_on_gog_wishlist
                    || prev.hide_owned_on_gog != self.hide_owned_on_gog
                    || prev.sort_field != self.sort_field
                    || prev.sort_dir != self.sort_dir
                    || prev.search_query.as_str() != self.search_query.as_str()
            }
            None => true,
        };

        if needs_refilter {
            let key = FilterKey {
                games_version: self.games_version,
                active_tab: self.active_tab,
                only_on_sale: self.only_on_sale,
                only_not_on_gog_wishlist: self.only_not_on_gog_wishlist,
                hide_owned_on_gog: self.hide_owned_on_gog,
                search_query: self.search_query.clone(),
                sort_field: self.sort_field,
                sort_dir: self.sort_dir,
            };
            self.filtered_indices = compute_filtered_indices(&self.games, &key);
            self.filter_key = Some(key);
        }
    }
}

impl eframe::App for KeepFreeApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.computed_theme.palette.bg_canvas.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain_worker_events(ctx);
        self.ensure_stats_and_filter();

        // Keep spinner smooth only while an async operation is active
        let ach_busy = self.achievements.scanning_platform.is_some()
            || self.achievements.steam.loading_detail
            || self.achievements.gog.loading_detail;
        if self.syncing || ach_busy {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
        }

        // Global keyboard shortcuts (when no modal is open)
        let modal_open = self.settings_modal.open || self.theme_open || self.paste_modal.open;
        let mut focus_search = false;
        if !modal_open {
            let wants_kb = ctx.wants_keyboard_input();
            let any_popup_open = ctx.memory(|m| m.any_popup_open());
            let (ctrl_f, slash, ctrl_comma, ctrl_r, esc) = ctx.input(|i| {
                (
                    i.modifiers.command && i.key_pressed(egui::Key::F),
                    !wants_kb && i.key_pressed(egui::Key::Slash),
                    i.modifiers.command && i.key_pressed(egui::Key::Comma),
                    i.modifiers.command && i.key_pressed(egui::Key::R),
                    !any_popup_open && i.key_pressed(egui::Key::Escape),
                )
            });
            if ctrl_f || slash {
                focus_search = true;
            } else if ctrl_comma {
                self.close_all_modals();
                self.settings_modal.open_with(&self.settings);
                self.worker.send(WorkerCommand::CheckSteamCef);
            } else if ctrl_r && !self.syncing {
                self.start_sync();
            } else if esc {
                if self.inspector.game.is_some() {
                    self.inspector.close();
                } else if let Some(plat) = self.active_tab.achievement_platform() {
                    let ps = self.achievements.for_platform_mut(plat);
                    if ps.active_game.is_some() {
                        if !ps.detail_search_query.is_empty() {
                            ps.detail_search_query.clear();
                        } else {
                            ps.close_game();
                            self.achievements.clear_detail_textures();
                        }
                    } else if !self.search_query.is_empty() {
                        self.search_query.clear();
                    }
                } else if !self.search_query.is_empty() {
                    self.search_query.clear();
                }
            }
        }

        let p = self.computed_theme.palette.clone();

        // 1. Top Toolbar Panel (46px height, soft hairline bottom border)
        let mut topbar_action = None;
        egui::TopBottomPanel::top("keepfree_topbar")
            .exact_height(46.0)
            .frame(
                egui::Frame::new()
                    .fill(p.bg_panel)
                    .inner_margin(egui::Margin::symmetric(16, 6))
                    .stroke(egui::Stroke::NONE),
            )
            .show(ctx, |ui| {
                let active_detail_platform = self
                    .active_tab
                    .achievement_platform()
                    .filter(|&plat| self.achievements.for_platform(plat).active_game.is_some());
                let (active_search_query, search_hint) = if let Some(plat) = active_detail_platform {
                    (
                        &mut self.achievements.for_platform_mut(plat).detail_search_query,
                        "Search achievements by name or description...",
                    )
                } else {
                    (
                        &mut self.search_query,
                        "Search games, GOG titles, or AppID...",
                    )
                };
                topbar_action = render_topbar(
                    ui,
                    &self.computed_theme,
                    active_search_query,
                    search_hint,
                    self.syncing,
                    !self.games.is_empty(),
                    focus_search,
                );
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left() - 16.0, rect.bottom() + 6.0),
                        egui::pos2(rect.right() + 16.0, rect.bottom() + 6.0),
                    ],
                    egui::Stroke::new(1.0_f32, p.border_subtle),
                );
            });

        if let Some(action) = topbar_action {
            match action {
                TopBarAction::Sync => self.start_sync(),
                TopBarAction::RefreshDeals => {
                    if !self.syncing {
                        self.syncing = true;
                        self.sync_progress = None;
                        self.sync_fallback_msg =
                            Some("Refreshing live GOG & Steam prices & deals...".to_string());
                        self.worker.send(WorkerCommand::RefreshDeals);
                    }
                }
                TopBarAction::OpenPaste => {
                    self.close_all_modals();
                    self.paste_modal.open = true;
                }
                TopBarAction::ExportDialog(fmt) => self.trigger_export_dialog(fmt),
                TopBarAction::ExportDesktop(fmt) => {
                    self.worker.send(WorkerCommand::ExportToDesktop(fmt));
                }
                TopBarAction::OpenTheme => {
                    self.close_all_modals();
                    self.theme_open = true;
                }
                TopBarAction::OpenSettings => {
                    self.close_all_modals();
                    self.settings_modal.open_with(&self.settings);
                    self.worker.send(WorkerCommand::CheckSteamCef);
                }
            }
        }

        // 2. Bottom Telemetry / Status Bar (28px height, soft hairline top border)
        egui::TopBottomPanel::bottom("keepfree_status_bar")
            .exact_height(28.0)
            .frame(
                egui::Frame::new()
                    .fill(p.bg_panel)
                    .inner_margin(egui::Margin::symmetric(16, 4))
                    .stroke(egui::Stroke::NONE),
            )
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.left() - 16.0, rect.top() - 4.0),
                        egui::pos2(rect.right() + 16.0, rect.top() - 4.0),
                    ],
                    egui::Stroke::new(1.0_f32, p.border_subtle),
                );
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    ui.label(
                        egui::RichText::new(self.active_tab.title())
                            .font(crate::theme::font_medium(11.5))
                            .color(p.text_secondary),
                    );
                    if let Some(plat) = self.active_tab.achievement_platform() {
                        let ps = self.achievements.for_platform(plat);
                        let status_text = if let Some(ref ag) = ps.active_game {
                            format!(
                                "{} — {}",
                                ag.title, ps.detail_stats.unlocked_str
                            )
                        } else {
                            format!(
                                "{} {} owned",
                                match plat {
                                    AchievementPlatform::Steam => self.stats.owned_steam_count,
                                    AchievementPlatform::Gog => self.stats.owned_on_gog_total,
                                },
                                plat.label()
                            )
                        };
                        ui.label(
                            egui::RichText::new(status_text)
                                .monospace()
                                .size(11.5)
                                .color(p.text_muted),
                        );
                    } else {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} shown / {} total",
                                self.filtered_indices.len(),
                                self.games.len()
                            ))
                            .monospace()
                            .size(11.5)
                            .color(p.text_muted),
                        );
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 12.0;
                        let (cef_text, cef_color, dot_color) = match self.steam_cef {
                            SteamCefAccess::Ready { .. } => ("Steam CEF: Ready", p.emerald_text, p.emerald),
                            SteamCefAccess::Starting { .. } => ("Steam CEF: Starting", p.amber_text, p.amber),
                            SteamCefAccess::NeedsRestart => ("Steam CEF: Restart Steam", p.amber_text, p.amber),
                            SteamCefAccess::PortTaken { .. } => ("Steam CEF: Port Busy", p.danger_text, p.magenta),
                            SteamCefAccess::Closed => ("Steam CEF: Closed", p.text_muted, p.text_muted),
                            SteamCefAccess::NotInstalled => ("Steam: Not Detected", p.text_muted, p.text_muted),
                        };
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            ui.label(
                                egui::RichText::new(cef_text)
                                    .size(11.5)
                                    .color(cef_color),
                            );
                            let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(7.0, 12.0), egui::Sense::hover());
                            ui.painter().circle_filled(dot_rect.center(), 3.0, dot_color);
                        });
                        if self.syncing {
                            ui.label(
                                egui::RichText::new("Syncing...")
                                    .font(crate::theme::font_medium(11.5))
                                    .color(p.cyan_text),
                            );
                        } else if let Some(plat) = self.achievements.scanning_platform {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Scanning {} achievements...",
                                    plat.label()
                                ))
                                .font(crate::theme::font_medium(11.5))
                                .color(p.cyan_text),
                            );
                        }
                        if !self.last_sync_warnings.is_empty() {
                            let label = format!(
                                "{} {} notice{}",
                                egui_phosphor::regular::WARNING,
                                self.last_sync_warnings.len(),
                                if self.last_sync_warnings.len() == 1 { "" } else { "s" }
                            );
                            if ui
                                .add(
                                    egui::Button::new(
                                        egui::RichText::new(label)
                                            .font(crate::theme::font_medium(11.5))
                                            .color(p.amber_text),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Click to inspect sync warnings")
                                .clicked()
                            {
                                self.warnings_open = !self.warnings_open;
                            }
                        }
                    });
                });
            });

        // 3. Left Navigation Sidebar (resizable 232..=276px, soft right border)
        egui::SidePanel::left("keepfree_sidebar")
            .default_width(256.0)
            .width_range(232.0..=276.0)
            .resizable(true)
            .frame(
                egui::Frame::new()
                    .fill(p.bg_panel)
                    .inner_margin(egui::Margin::same(14))
                    .stroke(egui::Stroke::NONE),
            )
            .show(ctx, |ui| {
                render_sidebar(
                    ui,
                    &self.computed_theme,
                    self.logo_texture.as_ref(),
                    &mut self.active_tab,
                    &self.stats,
                );
                let rect = ui.max_rect();
                ui.painter().line_segment(
                    [
                        egui::pos2(rect.right() + 14.0, rect.top() - 14.0),
                        egui::pos2(rect.right() + 14.0, rect.bottom() + 14.0),
                    ],
                    egui::Stroke::new(1.0_f32, p.border_subtle),
                );
            });

        // 3b. Collapsible Right Property Inspector (270..=330px, soft left border)
        // Only shown on Library / Migration views (not on Achievements screens)
        if self.inspector.game.is_some() && self.active_tab.achievement_platform().is_none() {
            let mut inspector_action = None;
            egui::SidePanel::right("keepfree_inspector")
                .default_width(304.0)
                .width_range(270.0..=330.0)
                .resizable(true)
                .frame(
                    egui::Frame::new()
                        .fill(p.bg_panel)
                        .inner_margin(egui::Margin::same(14))
                        .stroke(egui::Stroke::NONE),
                )
                .show(ctx, |ui| {
                    let rect = ui.max_rect();
                    ui.painter().line_segment(
                        [
                            egui::pos2(rect.left() - 14.0, rect.top() - 14.0),
                            egui::pos2(rect.left() - 14.0, rect.bottom() + 14.0),
                        ],
                        egui::Stroke::new(1.0_f32, p.border_subtle),
                    );
                    inspector_action =
                        render_inspector_panel(ui, &self.computed_theme, &mut self.inspector);
                });
            if let Some(ia) = inspector_action {
                match ia {
                    InspectorAction::Save {
                        steam_appid,
                        status,
                        gog_url,
                    } => self.worker.send(WorkerCommand::SetManualGogOverride {
                        steam_appid,
                        status,
                        gog_url,
                    }),
                    InspectorAction::Reset { steam_appid } => {
                        self.worker.send(WorkerCommand::SetManualGogOverride {
                            steam_appid,
                            status: None,
                            gog_url: None,
                        })
                    }
                    InspectorAction::OpenExternal(url) => self.open_external_url(&url),
                    InspectorAction::OpenAchievements { platform, game } => {
                        let game_id = match platform {
                            AchievementPlatform::Steam => Some(game.steam_appid.to_string()),
                            AchievementPlatform::Gog => {
                                game.effective_gog_achievement_id().map(str::to_string)
                            }
                        };
                        if let Some(gid) = game_id {
                            let store_url = match platform {
                                AchievementPlatform::Steam => Some(format!(
                                    "https://store.steampowered.com/app/{}",
                                    game.steam_appid
                                )),
                                AchievementPlatform::Gog => game.gog_url.clone(),
                            };
                            self.inspector.close();
                            self.open_achievement_game(
                                SelectedAchievementGame {
                                    platform,
                                    game_id: gid,
                                    title: game.title,
                                    store_url,
                                    playtime_minutes: game.playtime_minutes,
                                },
                                false,
                            );
                        }
                    }
                }
            }
        }

        // 4. Main Central Viewport (centered max measure on ultrawide screens to eliminate dead-space rivers)
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(p.bg_canvas)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                paint_ambient_canvas_glow(ui.painter(), panel_rect, &self.computed_theme);
                const MAX_CONTENT_W: f32 = 1520.0;
                let content_rect = if panel_rect.width() > MAX_CONTENT_W {
                    let inset_x = (panel_rect.width() - MAX_CONTENT_W) * 0.5;
                    egui::Rect::from_min_max(
                        egui::pos2(panel_rect.left() + inset_x, panel_rect.top()),
                        egui::pos2(panel_rect.right() - inset_x, panel_rect.bottom()),
                    )
                } else {
                    panel_rect
                };
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(content_rect)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                    |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(content_rect));
                ui.set_max_width(content_rect.width());
                ui.spacing_mut().item_spacing.y = 12.0;

                // Live Sync Progress Banner
                render_progress_banner(
                    ui,
                    &self.computed_theme,
                    self.syncing,
                    self.sync_progress.as_ref(),
                    self.sync_fallback_msg.as_deref(),
                );

                // Dedicated Achievements Screen (Steam OR GOG, strictly separated)
                if let Some(ach_platform) = self.active_tab.achievement_platform() {
                    let ach_actions = render_achievements_screen(
                        ui,
                        &self.computed_theme,
                        &mut self.achievements,
                        ach_platform,
                        &self.games,
                        self.games_version,
                        &self.search_query,
                    );
                    for act in ach_actions {
                        match act {
                            AchievementsAction::OpenGame {
                                game,
                                force_refresh,
                            } => self.open_achievement_game(game, force_refresh),
                            AchievementsAction::BackToOverview(plat) => {
                                self.achievements.for_platform_mut(plat).close_game();
                                self.achievements.clear_detail_textures();
                            }
                            AchievementsAction::ScanAll {
                                platform,
                                rescan_existing,
                            } => {
                                if self.achievements.scanning_platform.is_none() {
                                    self.achievements.scanning_platform = Some(platform);
                                    self.achievements.scan_progress = Some(
                                        keepfree_core::models::AchievementScanProgress {
                                            platform,
                                            current: 0,
                                            total: 1,
                                            current_title: None,
                                            message: format!(
                                                "Starting {} achievements scan...",
                                                platform.label()
                                            ),
                                        },
                                    );
                                    self.worker.send(WorkerCommand::ScanAllAchievements {
                                        platform,
                                        rescan_existing,
                                    });
                                }
                            }
                            AchievementsAction::CancelScan => {
                                self.worker.send(WorkerCommand::CancelAchievementScan);
                            }
                            AchievementsAction::OpenExternal(url) => self.open_external_url(&url),
                            AchievementsAction::OpenSettings => {
                                self.close_all_modals();
                                self.settings_modal.open_with(&self.settings);
                                self.worker.send(WorkerCommand::CheckSteamCef);
                            }
                            AchievementsAction::RequestIcon(url) => {
                                self.worker.send(WorkerCommand::FetchAchievementIcon { url });
                            }
                        }
                    }
                    return;
                }

                // 3. Analytics Bento Row
                if let Some(bento_action) = render_bento(ui, &self.computed_theme, &self.stats) {
                    match bento_action {
                        BentoAction::FilterOnSale => {
                            self.active_tab = FilterTab::ToBuy;
                            self.only_on_sale = true;
                            self.only_not_on_gog_wishlist = false;
                            self.sort_field = SortField::Discount;
                            self.sort_dir = SortDirection::Desc;
                        }
                        BentoAction::FilterNotOnGogWishlist => {
                            self.active_tab = FilterTab::ToBuy;
                            self.only_on_sale = false;
                            self.only_not_on_gog_wishlist = true;
                        }
                    }
                }

                // 4. Virtualized Table Card
                let mut filters = TableFilters {
                    active_tab: self.active_tab,
                    only_on_sale: &mut self.only_on_sale,
                    only_not_on_gog_wishlist: &mut self.only_not_on_gog_wishlist,
                    hide_owned_on_gog: &mut self.hide_owned_on_gog,
                    sort_field: &mut self.sort_field,
                    sort_dir: &mut self.sort_dir,
                };
                let selected_appid = self.inspector.game.as_ref().map(|g| g.steam_appid);
                if let Some(row_action) = render_table_card(
                    ui,
                    &self.computed_theme,
                    &self.games,
                    &self.filtered_indices,
                    selected_appid,
                    &mut filters,
                ) {
                    match row_action {
                        RowAction::MatchOverride(appid, status) => {
                            for g in &mut self.games {
                                if g.steam_appid == appid {
                                    g.manual_match_override = status;
                                    g.match_status = status.unwrap_or(g.raw_match_status);
                                    break;
                                }
                            }
                            self.games_version = self.games_version.wrapping_add(1);
                            self.worker.send(WorkerCommand::SetMatchOverride {
                                steam_appid: appid,
                                status,
                            });
                        }
                        RowAction::ToggleOwnedOnGog(appid, cur) => {
                            let next = !cur;
                            for g in &mut self.games {
                                if g.steam_appid == appid {
                                    g.manual_owned_on_gog = Some(next);
                                    g.owned_on_gog = next;
                                    break;
                                }
                            }
                            self.games_version = self.games_version.wrapping_add(1);
                            self.worker.send(WorkerCommand::ToggleOwnedOnGog {
                                steam_appid: appid,
                                owned: next,
                            });
                        }
                        RowAction::ToggleSkipped(appid, cur) => {
                            let next = !cur;
                            for g in &mut self.games {
                                if g.steam_appid == appid {
                                    g.skipped = next;
                                    break;
                                }
                            }
                            self.games_version = self.games_version.wrapping_add(1);
                            self.worker.send(WorkerCommand::ToggleSkipped {
                                steam_appid: appid,
                                skipped: next,
                            });
                        }
                        RowAction::EditGame(game) => self.inspector.open(*game),
                        RowAction::OpenExternal(url) => self.open_external_url(&url),
                        RowAction::OpenSettings => {
                            self.close_all_modals();
                            self.settings_modal.open_with(&self.settings);
                            self.worker.send(WorkerCommand::CheckSteamCef);
                        }
                        RowAction::OpenPaste => {
                            self.close_all_modals();
                            self.paste_modal.open = true;
                        }
                        RowAction::TriggerSync => self.start_sync(),
                        RowAction::ResetFilters => {
                            self.search_query.clear();
                            self.only_on_sale = false;
                            self.only_not_on_gog_wishlist = false;
                            self.hide_owned_on_gog = false;
                            self.active_tab = FilterTab::All;
                        }
                    }
                }
                    },
                );
            });

        // Modals
        if let Some(settings_action) = render_settings_modal(
            ctx,
            &self.computed_theme,
            &mut self.settings_modal,
            &self.settings,
            &self.steam_cef,
        ) {
            match settings_action {
                SettingsAction::Save(next) => {
                    self.worker.send(WorkerCommand::SaveSettings(next));
                }
                SettingsAction::ClearLibrary => {
                    self.worker.send(WorkerCommand::ClearLibrary);
                }
                SettingsAction::OpenThemes => {
                    self.settings_modal.open = false;
                    self.theme_open = true;
                }
                SettingsAction::CheckSteamCef => {
                    self.worker.send(WorkerCommand::CheckSteamCef);
                }
                SettingsAction::StartSteamWindowLogin => {
                    self.worker.send(WorkerCommand::StartSteamWindowLogin);
                }
                SettingsAction::StartGogWindowLogin => {
                    self.worker.send(WorkerCommand::StartGogWindowLogin);
                }
                SettingsAction::OpenGogBrowserUrl(url)
                | SettingsAction::OpenExternalUrl(url) => {
                    self.open_external_url(&url);
                }
                SettingsAction::SubmitGogManualCode(code) => {
                    self.worker.send(WorkerCommand::SubmitGogManualCode(code));
                }
                SettingsAction::LogoutGog => {
                    self.worker.send(WorkerCommand::LogoutGog);
                }
                SettingsAction::DetectLocalSteam(path) => {
                    self.worker
                        .send(WorkerCommand::DetectLocalSteamAccounts(Some(path)));
                }
                SettingsAction::DetectLocalGog => {
                    self.worker.send(WorkerCommand::DetectLocalGogLibrary);
                }
            }
        }

        if render_theme_modal(
            ctx,
            &self.computed_theme,
            &mut self.theme_open,
            &mut self.theme_state,
            &mut self.theme_snapshot,
        ) {
            self.persist_and_apply_theme(ctx);
        }

        if let Some(paste_action) = render_paste_modal(
            ctx,
            &self.computed_theme,
            &mut self.paste_modal,
            self.syncing,
        ) {
            if !self.syncing {
                self.syncing = true;
                self.sync_progress = None;
                self.sync_fallback_msg = Some("Importing pasted Steam games...".to_string());
                self.worker.send(WorkerCommand::ImportPasted {
                    raw_text: paste_action.raw_text,
                    run_gog_check: paste_action.run_gog_check,
                });
            }
        }

        // Sync Warnings Inspector Window (non-blocking)
        if self.warnings_open && !self.last_sync_warnings.is_empty() {
            let mut open = true;
            let mut clear_warnings = false;
            egui::Window::new("Sync Notices")
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_width(480.0)
                .max_height(320.0)
                .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -34.0))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        for (idx, w) in self.last_sync_warnings.iter().enumerate() {
                            ui.push_id(idx, |ui| {
                                ui.label(
                                    egui::RichText::new(format!("• {}", w))
                                        .size(12.5)
                                        .color(p.text_secondary),
                                );
                            });
                        }
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("Dismiss All").clicked() {
                            clear_warnings = true;
                        }
                    });
                });
            if clear_warnings {
                self.last_sync_warnings.clear();
                self.warnings_open = false;
            } else {
                self.warnings_open = open;
            }
        }

        // Non-blocking toast queue (egui-notify)
        self.toasts.show(ctx);
    }
}

fn load_logo_texture(ctx: &egui::Context) -> Option<TextureHandle> {
    let img = image::load_from_memory(LOGO_PNG).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let pixels = img.into_raw();
    let color_image = ColorImage::from_rgba_unmultiplied(size, &pixels);
    Some(ctx.load_texture("keepfree_logo", color_image, TextureOptions::LINEAR))
}

fn compute_stats(games: &[GameRecord]) -> MemoizedStats {
    let mut s = MemoizedStats::default();
    s.tab_counts.all = games.len();
    let mut base_cost = 0.0_f64;
    let mut total_non_skipped = 0usize;
    let mut currencies: HashSet<String> = HashSet::new();

    for g in games {
        let avail = g.match_status.is_gog_available();
        let is_steam = g.owned_on_steam || g.on_wishlist;

        if is_steam && avail && !g.owned_on_gog && !g.skipped {
            s.tab_counts.to_buy += 1;
        }
        if g.owned_on_steam && avail {
            s.tab_counts.gog_owned += 1;
        }
        if !g.owned_on_steam && g.on_wishlist && avail {
            s.tab_counts.gog_wishlist += 1;
        }
        if g.on_gog_wishlist {
            s.tab_counts.gog_user_wishlist += 1;
        }
        if g.owned_on_steam && !avail {
            s.tab_counts.non_gog_owned += 1;
        }
        if !g.owned_on_steam && g.on_wishlist && !avail {
            s.tab_counts.non_gog_wishlist += 1;
        }
        if g.match_status == MatchStatus::NeedsReview && !g.skipped {
            s.tab_counts.needs_review += 1;
        }
        if g.owned_on_gog {
            s.tab_counts.owned_on_gog += 1;
            s.owned_on_gog_total += 1;
        }
        if g.skipped {
            s.tab_counts.skipped += 1;
        }

        if g.owned_on_steam {
            s.owned_steam_count += 1;
        } else if g.on_wishlist {
            s.wishlist_only_count += 1;
        }

        if is_steam && !g.skipped {
            total_non_skipped += 1;
            if avail {
                s.active_gog_pool_len += 1;
                if g.owned_on_gog {
                    s.migrated += 1;
                } else {
                    s.left_to_buy_len += 1;
                    if !g.gog_coming_soon {
                        if let Some(final_p) = g.gog_final_price {
                            s.final_cost += final_p;
                            base_cost += g.gog_base_price.unwrap_or(final_p);
                            currencies.insert(
                                g.gog_currency
                                    .as_deref()
                                    .unwrap_or("USD")
                                    .to_ascii_uppercase(),
                            );
                        }
                        if g.gog_discount_percent.unwrap_or(0) > 0 {
                            s.on_sale_count += 1;
                        }
                    }
                    if !g.on_gog_wishlist {
                        s.not_on_gog_wl_count += 1;
                    }
                }
            }
        }
    }

    s.migration_pct = if s.active_gog_pool_len > 0 {
        ((s.migrated as f64 / s.active_gog_pool_len as f64) * 100.0).round() as u32
    } else {
        0
    };
    s.gog_coverage_pct = if total_non_skipped > 0 {
        ((s.active_gog_pool_len as f64 / total_non_skipped as f64) * 100.0).round() as u32
    } else {
        0
    };
    s.non_gog_count = total_non_skipped.saturating_sub(s.active_gog_pool_len);
    s.savings = (base_cost - s.final_cost).max(0.0);
    s.mixed_currencies = currencies.len() > 1;
    s.primary_currency = if currencies.len() == 1 {
        currencies.into_iter().next().unwrap_or_else(|| "USD".into())
    } else {
        "USD".to_string()
    };

    // Memoize formatted strings so Bento & Sidebar perform zero format!() allocations per frame
    s.migrated_str = s.migrated.to_string();
    s.left_to_buy_str = s.left_to_buy_len.to_string();
    s.active_gog_pool_str = s.active_gog_pool_len.to_string();
    s.non_gog_str = s.non_gog_count.to_string();
    s.total_all_str = s.tab_counts.all.to_string();
    s.steam_owned_wl_str = format!("{} / {}", s.owned_steam_count, s.wishlist_only_count);
    s.owned_on_gog_total_str = s.owned_on_gog_total.to_string();
    s.budget_price_str = format!(
        "{}{}",
        if s.mixed_currencies { "~" } else { "" },
        crate::currency::format_price(s.final_cost, Some(&s.primary_currency))
    );
    s.budget_meta_str = if s.savings > 0.01 {
        format!(
            "Save {} with active sales",
            crate::currency::format_price(s.savings, Some(&s.primary_currency))
        )
    } else {
        format!("{} games remaining", s.left_to_buy_len)
    };
    s.on_sale_pill_str = format!(
        "{} {} on sale",
        egui_phosphor::regular::FLAME,
        s.on_sale_count
    );
    s.not_on_wl_pill_str = format!(
        "{} {} not on WL",
        egui_phosphor::regular::HEART_BREAK,
        s.not_on_gog_wl_count
    );
    s.migration_pct_str = format!("{}%", s.migration_pct);
    s.sidebar_goal_sub_str = format!("{} of {} GOG games owned", s.migrated, s.active_gog_pool_len);

    s
}

fn compute_filtered_indices(games: &[GameRecord], key: &FilterKey) -> Vec<usize> {
    let q = key.search_query.trim().to_ascii_lowercase();
    let mut indices: Vec<usize> = games
        .iter()
        .enumerate()
        .filter(|(_, g)| {
            let avail = g.match_status.is_gog_available();
            let tab_ok = match key.active_tab {
                FilterTab::ToBuy => {
                    (g.owned_on_steam || g.on_wishlist) && avail && !g.owned_on_gog && !g.skipped
                }
                FilterTab::GogOwned => g.owned_on_steam && avail,
                FilterTab::GogWishlist => !g.owned_on_steam && g.on_wishlist && avail,
                FilterTab::GogUserWishlist => g.on_gog_wishlist,
                FilterTab::NonGogOwned => g.owned_on_steam && !avail,
                FilterTab::NonGogWishlist => !g.owned_on_steam && g.on_wishlist && !avail,
                FilterTab::NeedsReview => g.match_status == MatchStatus::NeedsReview && !g.skipped,
                FilterTab::OwnedOnGog => g.owned_on_gog,
                FilterTab::Skipped => g.skipped,
                FilterTab::All => true,
                FilterTab::SteamAchievements | FilterTab::GogAchievements => false,
            };
            if !tab_ok {
                return false;
            }
            if key.only_on_sale {
                let on_sale = match key.active_tab {
                    FilterTab::NonGogOwned | FilterTab::NonGogWishlist => g.is_steam_on_sale(),
                    FilterTab::GogWishlist | FilterTab::All | FilterTab::NeedsReview => {
                        g.is_gog_on_sale() || g.is_steam_on_sale()
                    }
                    _ => g.is_gog_on_sale(),
                };
                if !on_sale {
                    return false;
                }
            }
            if key.only_not_on_gog_wishlist && g.on_gog_wishlist {
                return false;
            }
            if key.hide_owned_on_gog && g.owned_on_gog {
                return false;
            }
            if !q.is_empty() {
                let in_title = g.title.to_ascii_lowercase().contains(&q);
                let in_gog = g
                    .gog_title
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains(&q);
                let in_id = g.steam_appid.to_string().contains(&q);
                if !in_title && !in_gog && !in_id {
                    return false;
                }
            }
            true
        })
        .map(|(i, _)| i)
        .collect();

    let desc = key.sort_dir == SortDirection::Desc;
    indices.sort_by(|&ia, &ib| {
        let a = &games[ia];
        let b = &games[ib];
        let ord = match key.sort_field {
            SortField::Playtime => a.playtime_minutes.cmp(&b.playtime_minutes),
            SortField::Price => {
                let eff_price = |g: &GameRecord| -> f64 {
                    match key.active_tab {
                        FilterTab::NonGogOwned | FilterTab::NonGogWishlist => g
                            .steam_final_price
                            .unwrap_or(if g.steam_is_free { 0.0 } else { f64::MAX }),
                        FilterTab::GogWishlist | FilterTab::All | FilterTab::NeedsReview => {
                            let gp = g.gog_final_price.unwrap_or(f64::MAX);
                            let sp = if g.should_show_steam_price() {
                                g.steam_final_price
                                    .unwrap_or(if g.steam_is_free { 0.0 } else { f64::MAX })
                            } else {
                                f64::MAX
                            };
                            gp.min(sp)
                        }
                        _ => g.gog_final_price.unwrap_or(f64::MAX),
                    }
                };
                eff_price(a).total_cmp(&eff_price(b))
            }
            SortField::Discount => {
                let eff_disc = |g: &GameRecord| -> i32 {
                    match key.active_tab {
                        FilterTab::NonGogOwned | FilterTab::NonGogWishlist => {
                            g.steam_discount_percent.unwrap_or(-1)
                        }
                        FilterTab::GogWishlist | FilterTab::All | FilterTab::NeedsReview => {
                            let gd = if g.gog_coming_soon {
                                -1
                            } else {
                                g.gog_discount_percent.unwrap_or(-1)
                            };
                            let sd = if g.should_show_steam_price() && !g.steam_is_free {
                                g.steam_discount_percent.unwrap_or(-1)
                            } else {
                                -1
                            };
                            gd.max(sd)
                        }
                        _ => g.gog_discount_percent.unwrap_or(-1),
                    }
                };
                eff_disc(a).cmp(&eff_disc(b))
            }
            SortField::ReleaseYear => {
                let ya = a.steam_release_year.unwrap_or(0);
                let yb = b.steam_release_year.unwrap_or(0);
                ya.cmp(&yb)
            }
            SortField::Title => a
                .title
                .bytes()
                .map(|b| b.to_ascii_lowercase())
                .cmp(b.title.bytes().map(|b| b.to_ascii_lowercase())),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });

    indices
}
