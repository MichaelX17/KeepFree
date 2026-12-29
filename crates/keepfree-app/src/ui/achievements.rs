use crate::app::SortDirection;
use crate::theme::{font_medium, font_mono_medium, font_semibold, ComputedTheme};
use crate::ui::widgets::{
    badge, card_frame, dropdown_menu_item, filter_pill, gradient_pill_button, inset_frame,
    lerp_color, linear_progress_bar, pill_button, pill_button_colored, pill_dropdown_trigger,
    radial_ring_gauge, with_alpha_scale,
};
use chrono::DateTime;
use egui::{
    pos2, vec2, Align, CornerRadius, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, TextureHandle, TextureOptions, Ui, UiBuilder,
};
use egui_phosphor::regular as icons;
use keepfree_core::models::{
    AchievementGameSummary, AchievementPlatform, AchievementRecord, AchievementScanProgress,
    AchievementSyncStatus, GameRecord,
};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

fn label_reveal_secrets() -> &'static str {
    static L: OnceLock<String> = OnceLock::new();
    L.get_or_init(|| format!("{} Reveal Secrets", icons::EYE))
}

fn label_sort_dir(dir: SortDirection) -> &'static str {
    static ASC: OnceLock<String> = OnceLock::new();
    static DESC: OnceLock<String> = OnceLock::new();
    match dir {
        SortDirection::Asc => ASC.get_or_init(|| format!("{} Asc", icons::ARROW_UP)),
        SortDirection::Desc => DESC.get_or_init(|| format!("{} Desc", icons::ARROW_DOWN)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverviewStatusFilter {
    All,
    HasAchievements,
    Completed,
    InProgress,
    NotScanned,
    NoAchievements,
}

impl OverviewStatusFilter {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::HasAchievements,
        Self::Completed,
        Self::InProgress,
        Self::NotScanned,
        Self::NoAchievements,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Status: All Owned",
            Self::HasAchievements => "Status: Has Achievements",
            Self::Completed => "Status: 100% Completed",
            Self::InProgress => "Status: In Progress",
            Self::NotScanned => "Status: Not Scanned",
            Self::NoAchievements => "Status: No Achievements",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverviewSortField {
    Name,
    CompletionPct,
    UnlockedCount,
    TotalCount,
    Playtime,
}

impl OverviewSortField {
    pub fn options_for(platform: AchievementPlatform) -> &'static [Self] {
        match platform {
            AchievementPlatform::Steam => &[
                Self::Name,
                Self::CompletionPct,
                Self::UnlockedCount,
                Self::TotalCount,
                Self::Playtime,
            ],
            AchievementPlatform::Gog => &[
                Self::Name,
                Self::CompletionPct,
                Self::UnlockedCount,
                Self::TotalCount,
            ],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Sort: Name",
            Self::CompletionPct => "Sort: Completion %",
            Self::UnlockedCount => "Sort: Unlocked",
            Self::TotalCount => "Sort: Total",
            Self::Playtime => "Sort: Playtime",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DetailFilter {
    All,
    Unlocked,
    Locked,
    Hidden,
}

impl DetailFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Unlocked => "Unlocked",
            Self::Locked => "Locked",
            Self::Hidden => "Hidden",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DetailSortField {
    Default,
    UnlockDate,
    Rarity,
    MostCommon,
    Name,
}

impl DetailSortField {
    pub const ALL: [Self; 5] = [
        Self::Default,
        Self::UnlockDate,
        Self::Rarity,
        Self::MostCommon,
        Self::Name,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Default => "Sort: Default",
            Self::UnlockDate => "Sort: Unlock Date",
            Self::Rarity => "Sort: Rarest First",
            Self::MostCommon => "Sort: Most Common",
            Self::Name => "Sort: Name",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SelectedAchievementGame {
    pub platform: AchievementPlatform,
    pub game_id: String,
    pub title: String,
    pub store_url: Option<String>,
    pub playtime_minutes: u32,
}

#[derive(Debug, Clone)]
pub struct OverviewGameRow {
    pub game_id: Option<String>,
    pub title: String,
    pub subtitle: String,
    pub store_url: Option<String>,
    pub playtime_minutes: u32,
    pub status: AchievementSyncStatus,
    pub unlocked_count: u32,
    pub total_count: u32,
    pub pct: u32,
    pub fraction: f32,
    pub ratio_str: String,
    pub pct_str: String,
    pub error_msg: Option<String>,
}

#[derive(Debug, Default, Clone)]
pub struct OverviewKpis {
    pub owned_str: String,
    pub scanned_str: String,
    pub with_unlocked_str: String,
    pub completed_str: String,
    pub total_unlocked_str: String,
    pub scanned_count: usize,
    pub owned_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RarityTier {
    UltraRare,
    Rare,
    Uncommon,
    Common,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct DisplayAchievement {
    pub key: String,
    pub sort_order: u32,
    pub name: String,
    pub description: String,
    pub hidden: bool,
    pub unlocked: bool,
    pub unlocked_at: Option<i64>,
    pub unlock_date_str: String,
    pub rarity_pct: Option<f32>,
    pub rarity_str: String,
    pub rarity_tier: RarityTier,
    pub icon_url: Option<String>,
}

impl DisplayAchievement {
    pub fn from_record(r: AchievementRecord) -> Self {
        let unlock_date_str = match (r.unlocked, r.unlocked_at) {
            (true, Some(ts)) if ts > 0 => DateTime::from_timestamp(ts, 0)
                .map(|dt| dt.format("%b %d, %Y").to_string())
                .unwrap_or_else(|| "Unlocked".to_string()),
            (true, _) => "Unlocked".to_string(),
            (false, _) => String::new(),
        };
        let (rarity_tier, rarity_str) = match r.rarity_pct {
            Some(p) if p < 5.0 => (RarityTier::UltraRare, format!("Ultra Rare · {:.1}%", p)),
            Some(p) if p < 15.0 => (RarityTier::Rare, format!("Rare · {:.1}%", p)),
            Some(p) if p < 40.0 => (RarityTier::Uncommon, format!("{:.1}%", p)),
            Some(p) => (RarityTier::Common, format!("{:.1}%", p)),
            None => (RarityTier::Unknown, String::new()),
        };
        let icon_url = if r.unlocked {
            r.icon_unlocked_url.or(r.icon_locked_url)
        } else {
            r.icon_locked_url.or(r.icon_unlocked_url)
        };
        Self {
            key: r.achievement_key,
            sort_order: r.sort_order,
            name: r.name,
            description: r.description,
            hidden: r.hidden,
            unlocked: r.unlocked,
            unlocked_at: r.unlocked_at,
            unlock_date_str,
            rarity_pct: r.rarity_pct,
            rarity_str,
            rarity_tier,
            icon_url,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct DetailHeaderStats {
    pub pct: u32,
    pub fraction: f32,
    pub unlocked_str: String,
    pub unlocked_num_str: String,
    pub locked_num_str: String,
    pub hidden_num_str: String,
    pub remaining_str: String,
    pub subtitle_str: String,
    pub playtime_str: String,
    pub synced_str: String,
    pub filter_all_label: String,
    pub filter_unlocked_label: String,
    pub filter_locked_label: String,
    pub filter_hidden_label: String,
    pub rarest_label: &'static str,
    pub rarest_name: Option<String>,
    pub rarest_pct_str: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OverviewCacheKey {
    games_version: u64,
    summary_version: u64,
    status_filter: OverviewStatusFilter,
    sort_field: OverviewSortField,
    sort_dir: SortDirection,
    search_query: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DetailCacheKey {
    detail_version: u64,
    filter: DetailFilter,
    sort_field: DetailSortField,
    sort_dir: SortDirection,
    search_query: String,
}

pub struct PlatformAchievementState {
    pub platform: AchievementPlatform,
    pub summaries: HashMap<String, AchievementGameSummary>,
    pub summary_version: u64,

    // Level 1 Overview filters/sort
    pub status_filter: OverviewStatusFilter,
    pub sort_field: OverviewSortField,
    pub sort_dir: SortDirection,
    overview_cache_key: Option<OverviewCacheKey>,
    overview_rows: Vec<OverviewGameRow>,
    overview_kpis: OverviewKpis,
    overview_kpi_version: (u64, u64),

    // Level 2 Per-game detail state
    pub active_game: Option<SelectedAchievementGame>,
    pub active_summary: Option<AchievementGameSummary>,
    pub active_items: Vec<DisplayAchievement>,
    pub detail_stats: DetailHeaderStats,
    pub detail_version: u64,
    pub loading_detail: bool,
    pub detail_error: Option<String>,
    pub detail_filter: DetailFilter,
    pub detail_sort: DetailSortField,
    pub detail_sort_dir: SortDirection,
    pub detail_search_query: String,
    pub reveal_hidden_all: bool,
    pub revealed_keys: HashSet<String>,
    detail_cache_key: Option<DetailCacheKey>,
    detail_filtered_indices: Vec<usize>,
}

impl PlatformAchievementState {
    pub fn new(platform: AchievementPlatform) -> Self {
        Self {
            platform,
            summaries: HashMap::new(),
            summary_version: 1,
            status_filter: OverviewStatusFilter::All,
            sort_field: OverviewSortField::Name,
            sort_dir: SortDirection::Asc,
            overview_cache_key: None,
            overview_rows: Vec::new(),
            overview_kpis: OverviewKpis::default(),
            overview_kpi_version: (0, 0),
            active_game: None,
            active_summary: None,
            active_items: Vec::new(),
            detail_stats: DetailHeaderStats::default(),
            detail_version: 1,
            loading_detail: false,
            detail_error: None,
            detail_filter: DetailFilter::All,
            detail_sort: DetailSortField::Default,
            detail_sort_dir: SortDirection::Asc,
            detail_search_query: String::new(),
            reveal_hidden_all: false,
            revealed_keys: HashSet::new(),
            detail_cache_key: None,
            detail_filtered_indices: Vec::new(),
        }
    }

    pub fn set_summaries(&mut self, list: Vec<AchievementGameSummary>) {
        self.summaries.clear();
        for s in list {
            self.summaries.insert(s.game_id.clone(), s);
        }
        self.summary_version = self.summary_version.wrapping_add(1);
    }

    pub fn upsert_summary(&mut self, summary: AchievementGameSummary) {
        self.summaries.insert(summary.game_id.clone(), summary);
        self.summary_version = self.summary_version.wrapping_add(1);
    }

    pub fn open_game(&mut self, game: SelectedAchievementGame) {
        let same_game = self
            .active_game
            .as_ref()
            .is_some_and(|g| g.game_id == game.game_id);
        self.active_game = Some(game);
        if !same_game {
            self.active_summary = None;
            self.active_items.clear();
            self.detail_stats = DetailHeaderStats::default();
            self.detail_error = None;
            self.detail_filter = DetailFilter::All;
            self.detail_sort = DetailSortField::Default;
            self.detail_sort_dir = SortDirection::Asc;
            self.detail_search_query.clear();
            self.reveal_hidden_all = false;
            self.revealed_keys.clear();
            self.detail_version = self.detail_version.wrapping_add(1);
        }
        self.loading_detail = true;
    }

    pub fn close_game(&mut self) {
        self.active_game = None;
        self.active_summary = None;
        self.active_items.clear();
        self.detail_error = None;
        self.loading_detail = false;
        self.detail_search_query.clear();
        self.revealed_keys.clear();
        self.detail_version = self.detail_version.wrapping_add(1);
    }

    pub fn apply_detail_data(
        &mut self,
        game_id: &str,
        summary: Option<AchievementGameSummary>,
        items: Vec<AchievementRecord>,
        finished: bool,
        error: Option<String>,
    ) {
        if let Some(ref sum) = summary {
            self.upsert_summary(sum.clone());
        }
        let is_active = self
            .active_game
            .as_ref()
            .is_some_and(|g| g.game_id == game_id);
        if !is_active {
            return;
        }
        if finished {
            self.loading_detail = false;
        }
        self.detail_error = error.or_else(|| summary.as_ref().and_then(|s| s.last_error.clone()));
        self.active_summary = summary;
        self.active_items = items
            .into_iter()
            .map(DisplayAchievement::from_record)
            .collect();
        let playtime_mins = self.active_game.as_ref().map_or(0, |g| g.playtime_minutes);
        self.detail_stats =
            compute_detail_stats(&self.active_items, self.active_summary.as_ref(), playtime_mins);
        self.detail_version = self.detail_version.wrapping_add(1);
    }

    fn ensure_overview(
        &mut self,
        games: &[GameRecord],
        games_version: u64,
        search_query: &str,
    ) {
        let base_rows_needed = self.overview_kpi_version != (games_version, self.summary_version);
        let key = OverviewCacheKey {
            games_version,
            summary_version: self.summary_version,
            status_filter: self.status_filter,
            sort_field: self.sort_field,
            sort_dir: self.sort_dir,
            search_query: search_query.to_string(),
        };
        if !base_rows_needed && self.overview_cache_key.as_ref() == Some(&key) {
            return;
        }

        let mut owned_count = 0usize;
        let mut scanned_count = 0usize;
        let mut with_unlocked_count = 0usize;
        let mut completed_count = 0usize;
        let mut total_unlocked_sum = 0u64;

        let q = search_query.trim().to_ascii_lowercase();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut rows: Vec<OverviewGameRow> = Vec::new();

        for g in games {
            let (game_id_opt, store_url, subtitle) = match self.platform {
                AchievementPlatform::Steam => {
                    if !g.owned_on_steam || !g.is_real_steam_game() {
                        continue;
                    }
                    let gid = g.steam_appid.to_string();
                    if !seen_ids.insert(gid.clone()) {
                        continue;
                    }
                    let sub = if g.playtime_minutes > 0 {
                        format!(
                            "AppID {} · {:.1} hrs",
                            g.steam_appid,
                            g.playtime_minutes as f64 / 60.0
                        )
                    } else {
                        format!("AppID {}", g.steam_appid)
                    };
                    (
                        Some(gid),
                        Some(format!("https://store.steampowered.com/app/{}", g.steam_appid)),
                        sub,
                    )
                }
                AchievementPlatform::Gog => {
                    if !g.owned_on_gog {
                        continue;
                    }
                    let gid = g.effective_gog_achievement_id().map(str::to_string);
                    if let Some(ref id) = gid {
                        if !seen_ids.insert(id.clone()) {
                            continue;
                        }
                    }
                    let sub = match &gid {
                        Some(id) => format!("GOG ID {}", id),
                        None => "No numeric GOG ID linked (sync GOG OAuth)".to_string(),
                    };
                    (gid, g.gog_url.clone(), sub)
                }
            };

            owned_count += 1;
            let summary = game_id_opt.as_ref().and_then(|id| self.summaries.get(id));
            let status = summary
                .map(|s| s.status)
                .unwrap_or(AchievementSyncStatus::NotScanned);
            let unlocked_count = summary.map(|s| s.unlocked_count).unwrap_or(0);
            let total_count = summary.map(|s| s.total_count).unwrap_or(0);
            let error_msg = summary.and_then(|s| s.last_error.clone());

            if matches!(
                status,
                AchievementSyncStatus::Ok | AchievementSyncStatus::NoAchievements
            ) {
                scanned_count += 1;
            }
            if unlocked_count > 0 {
                with_unlocked_count += 1;
                total_unlocked_sum += unlocked_count as u64;
            }
            if total_count > 0 && unlocked_count >= total_count {
                completed_count += 1;
            }

            // Apply Level 1 filters
            let status_ok = match self.status_filter {
                OverviewStatusFilter::All => true,
                OverviewStatusFilter::HasAchievements => {
                    status == AchievementSyncStatus::Ok && total_count > 0
                }
                OverviewStatusFilter::Completed => {
                    total_count > 0 && unlocked_count >= total_count
                }
                OverviewStatusFilter::InProgress => {
                    total_count > 0 && unlocked_count > 0 && unlocked_count < total_count
                }
                OverviewStatusFilter::NotScanned => status == AchievementSyncStatus::NotScanned,
                OverviewStatusFilter::NoAchievements => {
                    status == AchievementSyncStatus::NoAchievements
                }
            };
            if !status_ok {
                continue;
            }
            if !q.is_empty() {
                let in_title = g.title.to_ascii_lowercase().contains(&q);
                let in_id = game_id_opt
                    .as_deref()
                    .is_some_and(|id| id.to_ascii_lowercase().contains(&q));
                if !in_title && !in_id {
                    continue;
                }
            }

            let pct = if total_count > 0 {
                ((unlocked_count as f64 / total_count as f64) * 100.0).round() as u32
            } else {
                0
            };
            let fraction = if total_count > 0 {
                (unlocked_count as f32 / total_count as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let ratio_str = if total_count > 0 {
                format!("{} / {}", unlocked_count, total_count)
            } else {
                String::new()
            };
            let pct_str = if total_count > 0 {
                format!("{}%", pct)
            } else {
                String::new()
            };

            rows.push(OverviewGameRow {
                game_id: game_id_opt,
                title: g.title.clone(),
                subtitle,
                store_url,
                playtime_minutes: g.playtime_minutes,
                status,
                unlocked_count,
                total_count,
                pct,
                fraction,
                ratio_str,
                pct_str,
                error_msg,
            });
        }

        let desc = self.sort_dir == SortDirection::Desc;
        rows.sort_by(|a, b| {
            let ord = match self.sort_field {
                OverviewSortField::Name => a
                    .title
                    .to_ascii_lowercase()
                    .cmp(&b.title.to_ascii_lowercase()),
                OverviewSortField::CompletionPct => a
                    .pct
                    .cmp(&b.pct)
                    .then_with(|| a.unlocked_count.cmp(&b.unlocked_count))
                    .then_with(|| {
                        a.title
                            .to_ascii_lowercase()
                            .cmp(&b.title.to_ascii_lowercase())
                    }),
                OverviewSortField::UnlockedCount => a
                    .unlocked_count
                    .cmp(&b.unlocked_count)
                    .then_with(|| a.pct.cmp(&b.pct)),
                OverviewSortField::TotalCount => a
                    .total_count
                    .cmp(&b.total_count)
                    .then_with(|| a.unlocked_count.cmp(&b.unlocked_count)),
                OverviewSortField::Playtime => a.playtime_minutes.cmp(&b.playtime_minutes),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });

        self.overview_kpis = OverviewKpis {
            owned_str: owned_count.to_string(),
            scanned_str: format!("{} / {}", scanned_count, owned_count),
            with_unlocked_str: with_unlocked_count.to_string(),
            completed_str: completed_count.to_string(),
            total_unlocked_str: total_unlocked_sum.to_string(),
            scanned_count,
            owned_count,
        };
        self.overview_kpi_version = (games_version, self.summary_version);
        self.overview_rows = rows;
        self.overview_cache_key = Some(key);
    }

    fn ensure_detail_filter(&mut self) {
        let key = DetailCacheKey {
            detail_version: self.detail_version,
            filter: self.detail_filter,
            sort_field: self.detail_sort,
            sort_dir: self.detail_sort_dir,
            search_query: self.detail_search_query.clone(),
        };
        if self.detail_cache_key.as_ref() == Some(&key) {
            return;
        }

        let q = self.detail_search_query.trim().to_ascii_lowercase();
        let mut indices: Vec<usize> = self
            .active_items
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                let f_ok = match self.detail_filter {
                    DetailFilter::All => true,
                    DetailFilter::Unlocked => a.unlocked,
                    DetailFilter::Locked => !a.unlocked,
                    DetailFilter::Hidden => a.hidden,
                };
                if !f_ok {
                    return false;
                }
                if !q.is_empty() {
                    let in_name = a.name.to_ascii_lowercase().contains(&q);
                    let desc_visible =
                        !a.hidden || a.unlocked || self.reveal_hidden_all || self.revealed_keys.contains(&a.key);
                    let in_desc = desc_visible && a.description.to_ascii_lowercase().contains(&q);
                    if !in_name && !in_desc {
                        return false;
                    }
                }
                true
            })
            .map(|(i, _)| i)
            .collect();

        let desc = self.detail_sort_dir == SortDirection::Desc;
        indices.sort_by(|&ia, &ib| {
            let a = &self.active_items[ia];
            let b = &self.active_items[ib];
            let ord = match self.detail_sort {
                DetailSortField::Default => a.sort_order.cmp(&b.sort_order),
                DetailSortField::UnlockDate => {
                    let ta = a.unlocked_at.unwrap_or(0);
                    let tb = b.unlocked_at.unwrap_or(0);
                    tb.cmp(&ta).then_with(|| a.sort_order.cmp(&b.sort_order))
                }
                DetailSortField::Rarity => {
                    let ra = a.rarity_pct.unwrap_or(999.0);
                    let rb = b.rarity_pct.unwrap_or(999.0);
                    ra.total_cmp(&rb).then_with(|| a.sort_order.cmp(&b.sort_order))
                }
                DetailSortField::MostCommon => {
                    let ra = a.rarity_pct.unwrap_or(-1.0);
                    let rb = b.rarity_pct.unwrap_or(-1.0);
                    rb.total_cmp(&ra).then_with(|| a.sort_order.cmp(&b.sort_order))
                }
                DetailSortField::Name => a
                    .name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase()),
            };
            if desc {
                ord.reverse()
            } else {
                ord
            }
        });

        self.detail_filtered_indices = indices;
        self.detail_cache_key = Some(key);
    }
}

fn compute_detail_stats(
    items: &[DisplayAchievement],
    summary: Option<&AchievementGameSummary>,
    playtime_minutes: u32,
) -> DetailHeaderStats {
    let total = items.len() as u32;
    let unlocked = items.iter().filter(|a| a.unlocked).count() as u32;
    let remaining = total.saturating_sub(unlocked);
    let hidden = items.iter().filter(|a| a.hidden).count() as u32;
    let pct = if total > 0 {
        ((unlocked as f64 / total as f64) * 100.0).round() as u32
    } else {
        0
    };
    let fraction = if total > 0 {
        (unlocked as f32 / total as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let synced_str = summary
        .and_then(|s| s.last_synced_at.as_deref())
        .and_then(|raw| DateTime::parse_from_rfc3339(raw).ok())
        .map(|dt| format!("Updated {}", dt.format("%b %d, %Y %H:%M UTC")))
        .unwrap_or_default();

    let rarest_unlocked = items
        .iter()
        .filter(|a| a.unlocked && a.rarity_pct.is_some())
        .min_by(|a, b| {
            a.rarity_pct
                .unwrap_or(100.0)
                .total_cmp(&b.rarity_pct.unwrap_or(100.0))
        });

    let (rarest_label, rarest_pick) = if let Some(r) = rarest_unlocked {
        ("RAREST UNLOCKED", Some(r))
    } else {
        let rarest_any = items
            .iter()
            .filter(|a| a.rarity_pct.is_some())
            .min_by(|a, b| {
                a.rarity_pct
                    .unwrap_or(100.0)
                    .total_cmp(&b.rarity_pct.unwrap_or(100.0))
            });
        ("RAREST IN GAME", rarest_any)
    };

    DetailHeaderStats {
        pct,
        fraction,
        unlocked_str: format!("{} / {}", unlocked, total),
        unlocked_num_str: unlocked.to_string(),
        locked_num_str: remaining.to_string(),
        hidden_num_str: hidden.to_string(),
        remaining_str: format!("{} remaining", remaining),
        subtitle_str: if total > 0 {
            format!("{} of {} achievements unlocked", unlocked, total)
        } else {
            "No achievements found".to_string()
        },
        playtime_str: if playtime_minutes > 0 {
            format!("{:.1} hrs played", playtime_minutes as f64 / 60.0)
        } else {
            String::new()
        },
        synced_str,
        filter_all_label: format!("All ({})", total),
        filter_unlocked_label: format!("Unlocked ({})", unlocked),
        filter_locked_label: format!("Locked ({})", remaining),
        filter_hidden_label: format!("Hidden ({})", hidden),
        rarest_label,
        rarest_name: rarest_pick.map(|r| r.name.clone()),
        rarest_pct_str: rarest_pick.and_then(|r| r.rarity_pct.map(|p| format!("{:.1}%", p))),
    }
}

pub struct AchievementsState {
    pub steam: PlatformAchievementState,
    pub gog: PlatformAchievementState,
    pub scanning_platform: Option<AchievementPlatform>,
    pub scan_progress: Option<AchievementScanProgress>,
    pub textures: HashMap<String, TextureHandle>,
    pub pending_icons: HashSet<String>,
    pub failed_icons: HashSet<String>,
}

impl Default for AchievementsState {
    fn default() -> Self {
        Self {
            steam: PlatformAchievementState::new(AchievementPlatform::Steam),
            gog: PlatformAchievementState::new(AchievementPlatform::Gog),
            scanning_platform: None,
            scan_progress: None,
            textures: HashMap::new(),
            pending_icons: HashSet::new(),
            failed_icons: HashSet::new(),
        }
    }
}

impl AchievementsState {
    pub fn for_platform_mut(&mut self, platform: AchievementPlatform) -> &mut PlatformAchievementState {
        match platform {
            AchievementPlatform::Steam => &mut self.steam,
            AchievementPlatform::Gog => &mut self.gog,
        }
    }

    pub fn for_platform(&self, platform: AchievementPlatform) -> &PlatformAchievementState {
        match platform {
            AchievementPlatform::Steam => &self.steam,
            AchievementPlatform::Gog => &self.gog,
        }
    }

    pub fn clear_detail_textures(&mut self) {
        self.textures.clear();
        self.pending_icons.clear();
        self.failed_icons.clear();
    }

    pub fn insert_decoded_icon(
        &mut self,
        ctx: &egui::Context,
        url: String,
        img: Option<egui::ColorImage>,
    ) {
        self.pending_icons.remove(&url);
        if let Some(color_img) = img {
            let tex = ctx.load_texture(format!("ach_icon_{}", url), color_img, TextureOptions::LINEAR);
            self.textures.insert(url, tex);
        } else {
            self.failed_icons.insert(url);
        }
    }
}

pub enum AchievementsAction {
    OpenGame {
        game: SelectedAchievementGame,
        force_refresh: bool,
    },
    BackToOverview(AchievementPlatform),
    ScanAll {
        platform: AchievementPlatform,
        rescan_existing: bool,
    },
    CancelScan,
    OpenExternal(String),
    OpenSettings,
    RequestIcon(String),
}

pub fn render_achievements_screen(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut AchievementsState,
    platform: AchievementPlatform,
    games: &[GameRecord],
    games_version: u64,
    search_query: &str,
) -> Vec<AchievementsAction> {
    let has_active_game = state.for_platform(platform).active_game.is_some();
    if has_active_game {
        render_game_dashboard(ui, theme, state, platform)
    } else {
        render_platform_overview(ui, theme, state, platform, games, games_version, search_query)
    }
}

fn render_platform_overview(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut AchievementsState,
    platform: AchievementPlatform,
    games: &[GameRecord],
    games_version: u64,
    search_query: &str,
) -> Vec<AchievementsAction> {
    let p = &theme.palette;
    let mut actions = Vec::new();
    let is_scanning_this = state.scanning_platform == Some(platform);
    let any_scan_active = state.scanning_platform.is_some();
    let scan_progress = state.scan_progress.clone();

    let ps = state.for_platform_mut(platform);
    ps.ensure_overview(games, games_version, search_query);

    ui.spacing_mut().item_spacing.y = 12.0;

    // 1. Live Scan Progress Banner (if scanning this platform)
    if is_scanning_this {
        if let Some(ref prog) = scan_progress {
            card_frame(theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 8.0;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} {}", icons::TROPHY, prog.message))
                            .font(font_semibold(12.5))
                            .color(p.text_primary),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if pill_button_colored(
                            ui,
                            theme,
                            &format!("{} Cancel", icons::X),
                            p.danger_text,
                            true,
                        )
                        .clicked()
                        {
                            actions.push(AchievementsAction::CancelScan);
                        }
                    });
                });
                let frac = if prog.total > 0 {
                    (prog.current as f32 / prog.total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                linear_progress_bar(ui, theme, "ach_scan_prog", frac, p.cyan, p.violet, 6.0);
            });
        }
    }

    // 2. KPI Summary Row (4 cards)
    {
        let avail = ui.available_width();
        let gap = 12.0;
        let card_w = ((avail - gap * 3.0) / 4.0).max(140.0);
        let kpis = &ps.overview_kpis;
        let store_accent = match platform {
            AchievementPlatform::Steam => p.steam_text,
            AchievementPlatform::Gog => p.violet_text,
        };
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            kpi_card(
                ui,
                theme,
                card_w,
                if platform == AchievementPlatform::Steam {
                    "STEAM OWNED"
                } else {
                    "GOG OWNED"
                },
                &kpis.owned_str,
                &kpis.scanned_str,
                "scanned",
                store_accent,
            );
            kpi_card(
                ui,
                theme,
                card_w,
                "WITH ≥1 UNLOCKED",
                &kpis.with_unlocked_str,
                "games started",
                "",
                p.cyan_text,
            );
            kpi_card(
                ui,
                theme,
                card_w,
                "100% COMPLETED",
                &kpis.completed_str,
                "perfected",
                "",
                p.emerald_text,
            );
            kpi_card(
                ui,
                theme,
                card_w,
                "TOTAL UNLOCKED",
                &kpis.total_unlocked_str,
                "achievements earned",
                "",
                p.amber_text,
            );
        });
    }

    // 3. Main Owned Games Card
    Frame::new()
        .fill(p.bg_card)
        .stroke(theme.card_stroke())
        .shadow(theme.soft_card_shadow())
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 0.0;

            // Toolbar
            Frame::new()
                .fill(p.bg_toolbar)
                .corner_radius(CornerRadius {
                    nw: 14,
                    ne: 14,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let narrow = ui.available_width() < 920.0;
                    let title = match platform {
                        AchievementPlatform::Steam => "Steam Achievements",
                        AchievementPlatform::Gog => "GOG Achievements",
                    };
                    let visible_count = ps.overview_rows.len();

                    if narrow {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.label(
                                    RichText::new(title)
                                        .font(font_semibold(14.5))
                                        .color(p.text_primary),
                                );
                                badge(ui, &visible_count.to_string(), p.cyan_bg, p.cyan_text, None);
                            });
                            render_overview_controls(
                                ui,
                                theme,
                                ps,
                                platform,
                                is_scanning_this,
                                any_scan_active,
                                false,
                                &mut actions,
                            );
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.label(
                                RichText::new(title)
                                    .font(font_semibold(14.5))
                                    .color(p.text_primary),
                            );
                            badge(ui, &visible_count.to_string(), p.cyan_bg, p.cyan_text, None);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                render_overview_controls(
                                    ui,
                                    theme,
                                    ps,
                                    platform,
                                    is_scanning_this,
                                    any_scan_active,
                                    true,
                                    &mut actions,
                                );
                            });
                        });
                    }
                });

            // Header bar
            let table_w = ui.available_width();
            Frame::new()
                .fill(p.bg_table_header)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(vec2(table_w, 32.0), Sense::hover());
                    ui.painter().line_segment(
                        [pos2(hdr_rect.left(), hdr_rect.top()), pos2(hdr_rect.right(), hdr_rect.top())],
                        Stroke::new(1.0_f32, p.border_subtle),
                    );
                    ui.painter().line_segment(
                        [pos2(hdr_rect.left(), hdr_rect.bottom()), pos2(hdr_rect.right(), hdr_rect.bottom())],
                        Stroke::new(1.0_f32, p.border_subtle),
                    );
                    let cols = compute_overview_cols(hdr_rect.left(), table_w);
                    let labels = [
                        ("GAME", Align::LEFT),
                        ("ACHIEVEMENT PROGRESS", Align::LEFT),
                        ("STATUS", Align::RIGHT),
                    ];
                    for (i, (lbl, align)) in labels.iter().enumerate() {
                        let r = Rect::from_min_size(
                            pos2(cols.x[i], hdr_rect.top()),
                            vec2(cols.w[i], hdr_rect.height()),
                        );
                        let layout = if *align == Align::RIGHT {
                            Layout::right_to_left(Align::Center)
                        } else {
                            Layout::left_to_right(Align::Center)
                        };
                        let mut cell = ui.new_child(UiBuilder::new().max_rect(r).layout(layout));
                        cell.shrink_clip_rect(r);
                        cell.label(
                            RichText::new(*lbl)
                                .font(font_semibold(10.0))
                                .color(p.text_muted),
                        );
                    }
                });

            // Empty states
            if ps.overview_rows.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(48.0);
                    ui.label(RichText::new(icons::TROPHY).size(32.0).color(p.text_muted));
                    ui.add_space(8.0);
                    if ps.overview_kpis.owned_count == 0 {
                        ui.label(
                            RichText::new(if platform == AchievementPlatform::Steam {
                                "No owned Steam games indexed yet"
                            } else {
                                "No owned GOG games indexed yet"
                            })
                            .size(16.0)
                            .strong()
                            .color(p.text_primary),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Connect your account in Settings and run Sync Library to populate your owned games.",
                            )
                            .size(13.0)
                            .color(p.text_secondary),
                        );
                        ui.add_space(14.0);
                        if gradient_pill_button(
                            ui,
                            theme,
                            &format!("{} Open Settings", icons::GEAR),
                            true,
                        )
                        .clicked()
                        {
                            actions.push(AchievementsAction::OpenSettings);
                        }
                    } else if ps.status_filter != OverviewStatusFilter::All
                        && ps.status_filter != OverviewStatusFilter::NotScanned
                        && ps.overview_kpis.scanned_count == 0
                    {
                        ui.label(
                            RichText::new("No games scanned for achievements yet")
                                .size(16.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Run Scan All to populate achievement counts across your owned library, or switch the Status filter back to All Owned to browse and open games on demand.",
                            )
                            .size(13.0)
                            .color(p.text_secondary),
                        );
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            let pad = ((ui.available_width() - 280.0) * 0.5).max(0.0);
                            ui.add_space(pad);
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if gradient_pill_button(
                                ui,
                                theme,
                                &format!("{} Scan All", icons::MAGNIFYING_GLASS),
                                !any_scan_active,
                            )
                            .clicked()
                            {
                                actions.push(AchievementsAction::ScanAll {
                                    platform,
                                    rescan_existing: false,
                                });
                            }
                            if pill_button(ui, theme, "Show All Owned", true).clicked() {
                                ps.status_filter = OverviewStatusFilter::All;
                            }
                        });
                    } else {
                        ui.label(
                            RichText::new("No games match the current achievement filters")
                                .size(16.0)
                                .strong()
                                .color(p.text_primary),
                        );
                        ui.add_space(12.0);
                        if gradient_pill_button(
                            ui,
                            theme,
                            &format!("{} Reset Filters", icons::ARROW_COUNTER_CLOCKWISE),
                            true,
                        )
                        .clicked()
                        {
                            ps.status_filter = OverviewStatusFilter::All;
                        }
                    }
                });
                return;
            }

            // Virtualized overview list
            const OVERVIEW_ROW_H: f32 = 64.0;
            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 0,
                    top: 1,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    let scroll_bounds = ui.available_rect_before_wrap();
                    let scroll_h = scroll_bounds.height().max(100.0);
                    let total_rows = ps.overview_rows.len();
                    ScrollArea::vertical()
                        .id_salt(("ach_overview_scroll", platform))
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show_rows(ui, OVERVIEW_ROW_H, total_rows, |ui, range| {
                            ui.set_clip_rect(ui.clip_rect().intersect(scroll_bounds));
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let row_w = ui.available_width();
                            for idx in range {
                                let row = &ps.overview_rows[idx];
                                let is_last = idx + 1 == total_rows;
                                ui.push_id((platform, idx, &row.title), |ui| {
                                    if render_overview_row(
                                        ui,
                                        theme,
                                        platform,
                                        row,
                                        row_w,
                                        OVERVIEW_ROW_H,
                                        is_last,
                                    ) {
                                        if let Some(ref gid) = row.game_id {
                                            actions.push(AchievementsAction::OpenGame {
                                                game: SelectedAchievementGame {
                                                    platform,
                                                    game_id: gid.clone(),
                                                    title: row.title.clone(),
                                                    store_url: row.store_url.clone(),
                                                    playtime_minutes: row.playtime_minutes,
                                                },
                                                force_refresh: false,
                                            });
                                        }
                                    }
                                });
                            }
                        });
                });
        });

    actions
}

#[allow(clippy::too_many_arguments)]
fn render_overview_controls(
    ui: &mut Ui,
    theme: &ComputedTheme,
    ps: &mut PlatformAchievementState,
    platform: AchievementPlatform,
    is_scanning_this: bool,
    any_scan_active: bool,
    right_to_left: bool,
    actions: &mut Vec<AchievementsAction>,
) {
    ui.spacing_mut().item_spacing.x = 6.0;

    let draw_scan_buttons = |ui: &mut Ui, actions: &mut Vec<AchievementsAction>| {
        if is_scanning_this {
            if pill_button_colored(
                ui,
                theme,
                &format!("{} Cancel Scan", icons::X),
                theme.palette.danger_text,
                true,
            )
            .clicked()
            {
                actions.push(AchievementsAction::CancelScan);
            }
        } else {
            if pill_button(
                ui,
                theme,
                &format!("{} Rescan All", icons::ARROWS_CLOCKWISE),
                !any_scan_active && ps.overview_kpis.owned_count > 0,
            )
            .on_hover_text("Re-fetch achievements for every owned game on this platform")
            .clicked()
            {
                actions.push(AchievementsAction::ScanAll {
                    platform,
                    rescan_existing: true,
                });
            }
            if gradient_pill_button(
                ui,
                theme,
                &format!("{} Scan All", icons::MAGNIFYING_GLASS),
                !any_scan_active && ps.overview_kpis.owned_count > 0,
            )
            .on_hover_text("Scan unscanned owned games to populate achievement summaries")
            .clicked()
            {
                actions.push(AchievementsAction::ScanAll {
                    platform,
                    rescan_existing: false,
                });
            }
        }
    };

    let draw_sort_dir = |ui: &mut Ui, dir: &mut SortDirection| {
        if filter_pill(
            ui,
            theme,
            label_sort_dir(*dir),
            false,
            false,
            "Toggle ascending / descending sort",
        )
        .clicked()
        {
            *dir = match *dir {
                SortDirection::Asc => SortDirection::Desc,
                SortDirection::Desc => SortDirection::Asc,
            };
        }
    };

    let draw_sort = |ui: &mut Ui, sort_field: &mut OverviewSortField| {
        let popup_id = ui.make_persistent_id(("ach_overview_sort", platform));
        let is_open = ui.memory(|m| m.is_popup_open(popup_id));
        let trigger = pill_dropdown_trigger(ui, theme, sort_field.label(), is_open);
        if trigger.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        egui::popup_below_widget(
            ui,
            popup_id,
            &trigger,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui| {
                ui.set_min_width(176.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for &opt in OverviewSortField::options_for(platform) {
                    if dropdown_menu_item(ui, theme, None, opt.label(), *sort_field == opt)
                        .clicked()
                    {
                        *sort_field = opt;
                    }
                }
            },
        );
    };

    let draw_status = |ui: &mut Ui, status_filter: &mut OverviewStatusFilter| {
        let popup_id = ui.make_persistent_id(("ach_overview_status", platform));
        let is_open = ui.memory(|m| m.is_popup_open(popup_id));
        let trigger = pill_dropdown_trigger(ui, theme, status_filter.label(), is_open);
        if trigger.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        egui::popup_below_widget(
            ui,
            popup_id,
            &trigger,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui| {
                ui.set_min_width(204.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for opt in OverviewStatusFilter::ALL {
                    if dropdown_menu_item(ui, theme, None, opt.label(), *status_filter == opt)
                        .clicked()
                    {
                        *status_filter = opt;
                    }
                }
            },
        );
    };

    if right_to_left {
        draw_scan_buttons(ui, actions);
        draw_sort_dir(ui, &mut ps.sort_dir);
        draw_sort(ui, &mut ps.sort_field);
        draw_status(ui, &mut ps.status_filter);
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            draw_status(ui, &mut ps.status_filter);
            draw_sort(ui, &mut ps.sort_field);
            draw_sort_dir(ui, &mut ps.sort_dir);
            draw_scan_buttons(ui, actions);
        });
    }
}

#[derive(Clone, Copy)]
struct OverviewCols {
    x: [f32; 3],
    w: [f32; 3],
}

fn compute_overview_cols(left_x: f32, total_w: f32) -> OverviewCols {
    const PAD: f32 = 16.0;
    const GAP: f32 = 16.0;
    let inner = (total_w - PAD * 2.0 - GAP * 2.0).max(460.0);
    let w_status = (inner * 0.18).clamp(118.0, 170.0);
    let w_prog = (inner * 0.34).clamp(180.0, 320.0);
    let w_game = (inner - w_status - w_prog).max(160.0);
    OverviewCols {
        x: [left_x + PAD, left_x + PAD + w_game + GAP, left_x + PAD + w_game + GAP + w_prog + GAP],
        w: [w_game, w_prog, w_status],
    }
}

fn render_overview_row(
    ui: &mut Ui,
    theme: &ComputedTheme,
    platform: AchievementPlatform,
    row: &OverviewGameRow,
    row_w: f32,
    row_h: f32,
    is_last: bool,
) -> bool {
    let p = &theme.palette;
    let clickable = row.game_id.is_some();
    let (rect, resp) = ui.allocate_exact_size(
        vec2(row_w, row_h),
        if clickable { Sense::click() } else { Sense::hover() },
    );
    if !ui.is_rect_visible(rect) {
        return false;
    }

    let hovered = clickable && (resp.hovered() || ui.rect_contains_pointer(rect));
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), hovered, 0.14);
    if hover_t > 0.01 {
        ui.painter().rect_filled(
            rect.shrink2(vec2(8.0, 3.0)),
            CornerRadius::same(10),
            with_alpha_scale(p.bg_row_hover, hover_t),
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if !is_last {
        ui.painter().line_segment(
            [pos2(rect.left() + 16.0, rect.bottom()), pos2(rect.right() - 16.0, rect.bottom())],
            Stroke::new(1.0_f32, p.border_subtle),
        );
    }

    let cols = compute_overview_cols(rect.left(), row_w);
    let y_top = rect.top() + 11.0;
    let y_h = (row_h - 22.0).max(24.0);

    // Col 0: Game Title & Meta
    let r0 = Rect::from_min_size(pos2(cols.x[0], y_top), vec2(cols.w[0], y_h));
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r0)
                .layout(Layout::top_down(Align::LEFT)),
        );
        cell.shrink_clip_rect(r0);
        cell.spacing_mut().item_spacing.y = 4.0;
        cell.add(
            egui::Label::new(
                RichText::new(&row.title)
                    .font(font_semibold(13.0))
                    .color(if clickable { p.text_primary } else { p.text_muted }),
            )
            .truncate(),
        );
        cell.add(
            egui::Label::new(RichText::new(&row.subtitle).size(11.0).color(p.text_muted)).truncate(),
        );
    }

    // Col 1: Achievement Progress Bar & Ratio
    let r1 = Rect::from_min_size(pos2(cols.x[1], rect.top()), vec2(cols.w[1], row_h));
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r1)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(r1);
        cell.spacing_mut().item_spacing.x = 10.0;

        if row.status == AchievementSyncStatus::Ok && row.total_count > 0 {
            let bar_w = (cols.w[1] - 92.0).max(70.0);
            cell.allocate_ui(vec2(bar_w, 12.0), |ui| {
                let (c1, c2) = if row.pct >= 100 {
                    (p.emerald, p.cyan)
                } else if platform == AchievementPlatform::Steam {
                    (p.cyan, p.steam_text)
                } else {
                    (p.violet, p.cyan)
                };
                linear_progress_bar(
                    ui,
                    theme,
                    row.game_id.as_deref().unwrap_or(&row.title),
                    row.fraction,
                    c1,
                    c2,
                    6.0,
                );
            });
            cell.label(
                RichText::new(&row.ratio_str)
                    .font(font_mono_medium(12.0))
                    .color(p.text_primary),
            );
        } else {
            let hint = match row.status {
                AchievementSyncStatus::NotScanned => "Click game to load on demand",
                AchievementSyncStatus::NoAchievements => "No achievements supported",
                AchievementSyncStatus::Unsupported => "Unsupported on this store",
                AchievementSyncStatus::Error => "Fetch error — click to retry",
                AchievementSyncStatus::Ok => "0 achievements",
            };
            let lbl = cell.label(RichText::new(hint).size(11.5).color(p.text_muted));
            if let Some(ref err) = row.error_msg {
                lbl.on_hover_text(err);
            }
        }
    }

    // Col 2: Status Badge & Open Arrow
    let r2 = Rect::from_min_size(pos2(cols.x[2], rect.top()), vec2(cols.w[2], row_h));
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r2)
                .layout(Layout::right_to_left(Align::Center)),
        );
        cell.shrink_clip_rect(r2);
        cell.spacing_mut().item_spacing.x = 8.0;

        if clickable {
            cell.label(
                RichText::new(icons::CARET_RIGHT)
                    .size(13.5)
                    .color(lerp_color(p.text_muted, p.cyan_text, hover_t)),
            );
        }

        match row.status {
            AchievementSyncStatus::Ok if row.total_count > 0 && row.pct >= 100 => {
                badge(
                    &mut cell,
                    "100%",
                    p.emerald_bg,
                    p.emerald_text,
                    Some(p.emerald_border),
                );
            }
            AchievementSyncStatus::Ok if row.total_count > 0 && row.unlocked_count > 0 => {
                badge(&mut cell, &row.pct_str, p.cyan_bg, p.cyan_text, None);
            }
            AchievementSyncStatus::Ok => {
                badge(&mut cell, "0%", p.bg_badge_neutral, p.text_muted, None);
            }
            AchievementSyncStatus::NoAchievements => {
                badge(&mut cell, "None", p.bg_badge_neutral, p.text_muted, None);
            }
            AchievementSyncStatus::Error => {
                badge(&mut cell, "Error", p.amber_bg, p.amber_text, None);
            }
            _ => {
                badge(&mut cell, "Unscanned", p.bg_badge_neutral, p.text_muted, None);
            }
        }
    }

    clickable && resp.clicked()
}

fn render_game_dashboard(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut AchievementsState,
    platform: AchievementPlatform,
) -> Vec<AchievementsAction> {
    let p = &theme.palette;
    let mut actions = Vec::new();

    let (active_game, loading_detail, detail_error, status_opt) = {
        let ps = state.for_platform_mut(platform);
        ps.ensure_detail_filter();
        (
            ps.active_game.clone().expect("checked active_game"),
            ps.loading_detail,
            ps.detail_error.clone(),
            ps.active_summary.as_ref().map(|s| s.status),
        )
    };

    ui.spacing_mut().item_spacing.y = 12.0;

    // 1. Breadcrumb / Back & Action Bar
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let back_label = match platform {
            AchievementPlatform::Steam => format!("{} Back to Steam Achievements", icons::ARROW_LEFT),
            AchievementPlatform::Gog => format!("{} Back to GOG Achievements", icons::ARROW_LEFT),
        };
        if pill_button(ui, theme, &back_label, true).clicked() {
            actions.push(AchievementsAction::BackToOverview(platform));
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if let Some(ref url) = active_game.store_url {
                if pill_button(
                    ui,
                    theme,
                    &format!(
                        "{} {} Store",
                        icons::ARROW_SQUARE_OUT,
                        platform.label()
                    ),
                    true,
                )
                .clicked()
                {
                    actions.push(AchievementsAction::OpenExternal(url.clone()));
                }
            }
            if gradient_pill_button(
                ui,
                theme,
                if loading_detail {
                    "Refreshing..."
                } else {
                    "Refresh"
                },
                !loading_detail,
            )
            .clicked()
            {
                actions.push(AchievementsAction::OpenGame {
                    game: active_game.clone(),
                    force_refresh: true,
                });
            }
        });
    });

    // 2. Compact Fixed-Height Hero Bento Row (never stretches vertically)
    {
        const HERO_CARD_H: f32 = 134.0;
        const HERO_INNER_H: f32 = HERO_CARD_H - 32.0; // card_frame has 16px margin top & bottom
        let ps = state.for_platform(platform);
        let stats = &ps.detail_stats;
        let avail = ui.available_width();
        let gap = 12.0;
        let two_col = avail >= 860.0;
        let (left_w, right_w) = if two_col {
            let rw = ((avail - gap) * 0.36).clamp(270.0, 360.0);
            let lw = (avail - gap - rw).max(320.0);
            (lw, (avail - gap - lw).max(240.0))
        } else {
            (avail, avail)
        };
        let (c1, c2) = match platform {
            AchievementPlatform::Steam => (p.cyan, p.steam_text),
            AchievementPlatform::Gog => (p.violet, p.cyan),
        };

        let draw_left_hero = |ui: &mut Ui, width: f32| {
            card_frame(theme).show(ui, |ui| {
                let inner_w = (width - 32.0).max(220.0);
                ui.set_min_size(vec2(inner_w, HERO_INNER_H));
                ui.set_max_size(vec2(inner_w, HERO_INNER_H));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 18.0;
                    radial_ring_gauge(
                        ui,
                        theme,
                        &active_game.game_id,
                        stats.pct,
                        c1,
                        c2,
                        "Unlocked",
                    );

                    let right_col_w = (inner_w - 100.0).max(160.0);
                    ui.allocate_ui_with_layout(
                        vec2(right_col_w, HERO_INNER_H),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.spacing_mut().item_spacing.y = 6.0;
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&active_game.title)
                                            .font(font_semibold(18.0))
                                            .color(p.text_primary),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&active_game.title);
                                match platform {
                                    AchievementPlatform::Steam => {
                                        badge(ui, "Steam", p.steam_bg, p.steam_text, None);
                                    }
                                    AchievementPlatform::Gog => {
                                        badge(ui, "GOG", p.violet_bg, p.violet_text, None);
                                    }
                                }
                                if stats.pct >= 100 && !ps.active_items.is_empty() {
                                    badge(
                                        ui,
                                        "100% Complete",
                                        p.emerald_bg,
                                        p.emerald_text,
                                        Some(p.emerald_border),
                                    );
                                }
                            });

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                ui.label(
                                    RichText::new(&stats.subtitle_str)
                                        .size(12.5)
                                        .color(p.text_secondary),
                                );
                                if !ps.active_items.is_empty() {
                                    ui.label(
                                        RichText::new(&stats.remaining_str)
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                }
                            });

                            // Sleek completion bar across the hero card
                            let bar_w = (right_col_w - 8.0).max(120.0);
                            ui.allocate_ui(vec2(bar_w, 8.0), |ui| {
                                linear_progress_bar(
                                    ui,
                                    theme,
                                    "ach_hero_bar",
                                    stats.fraction,
                                    if stats.pct >= 100 { p.emerald } else { c1 },
                                    c2,
                                    6.0,
                                );
                            });

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 12.0;
                                if !stats.playtime_str.is_empty() {
                                    ui.label(
                                        RichText::new(&stats.playtime_str)
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                }
                                if !stats.synced_str.is_empty() {
                                    ui.label(
                                        RichText::new(&stats.synced_str)
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                }
                            });
                        },
                    );
                });
            });
        };

        let draw_right_spotlight = |ui: &mut Ui, width: f32| {
            card_frame(theme).show(ui, |ui| {
                let inner_w = (width - 32.0).max(180.0);
                ui.set_min_size(vec2(inner_w, HERO_INNER_H));
                ui.set_max_size(vec2(inner_w, HERO_INNER_H));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;

                    // Top: 3 crisp tabular counters (Unlocked / Locked / Hidden)
                    let stat_w = ((inner_w - 16.0) / 3.0).max(52.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        mini_stat_col(ui, theme, stat_w, "UNLOCKED", &stats.unlocked_num_str, p.emerald_text);
                        mini_stat_col(ui, theme, stat_w, "LOCKED", &stats.locked_num_str, p.text_primary);
                        mini_stat_col(ui, theme, stat_w, "HIDDEN", &stats.hidden_num_str, p.violet_text);
                    });

                    // Bottom: Rarest Unlocked / Rarest in Game compact inset strip
                    Frame::new()
                        .fill(p.bg_inset)
                        .stroke(Stroke::new(1.0_f32, p.border_subtle))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(12, 8))
                        .show(ui, |ui| {
                            let inset_inner_w = (inner_w - 26.0).max(120.0);
                            ui.set_min_width(inset_inner_w);
                            ui.set_max_width(inset_inner_w);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(
                                        RichText::new(icons::TROPHY)
                                            .size(11.0)
                                            .color(p.magenta_text),
                                    );
                                    ui.label(
                                        RichText::new(stats.rarest_label)
                                            .font(font_semibold(9.5))
                                            .color(p.magenta_text),
                                    );
                                    if let Some(ref pct_s) = stats.rarest_pct_str {
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            ui.label(
                                                RichText::new(pct_s)
                                                    .font(font_mono_medium(10.5))
                                                    .color(p.cyan_text),
                                            )
                                            .on_hover_text("Global player unlock percentage");
                                        });
                                    }
                                });
                                if let Some(ref rname) = stats.rarest_name {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(rname)
                                                .font(font_semibold(12.5))
                                                .color(p.text_primary),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(rname);
                                } else {
                                    ui.label(
                                        RichText::new("No rarity data available")
                                            .size(11.5)
                                            .color(p.text_muted),
                                    );
                                }
                            });
                        });
                });
            });
        };

        if two_col {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                draw_left_hero(ui, left_w);
                draw_right_spotlight(ui, right_w);
            });
        } else {
            draw_left_hero(ui, left_w);
            draw_right_spotlight(ui, right_w);
        }
    }

    // Error notice banner (non-blocking; keeps cached items visible if any)
    if let Some(ref err) = detail_error {
        inset_frame(theme).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
                ui.label(RichText::new(icons::WARNING).size(14.0).color(p.amber_text));
                ui.label(RichText::new(err).size(12.5).color(p.amber_text));
            });
        });
    }

    // 3. Achievements List Card (occupies all remaining vertical height cleanly)
    Frame::new()
        .fill(p.bg_card)
        .stroke(theme.card_stroke())
        .shadow(theme.soft_card_shadow())
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 0.0;

            // Toolbar with live count pills
            Frame::new()
                .fill(p.bg_toolbar)
                .corner_radius(CornerRadius {
                    nw: 14,
                    ne: 14,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(Margin::symmetric(16, 11))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let ps = state.for_platform_mut(platform);
                    let all_lbl = ps.detail_stats.filter_all_label.clone();
                    let unl_lbl = ps.detail_stats.filter_unlocked_label.clone();
                    let lck_lbl = ps.detail_stats.filter_locked_label.clone();
                    let hid_lbl = ps.detail_stats.filter_hidden_label.clone();
                    let narrow = ui.available_width() < 860.0;

                    let draw_filters = |ui: &mut Ui, ps: &mut PlatformAchievementState| {
                        for (opt, lbl) in [
                            (DetailFilter::All, all_lbl.as_str()),
                            (DetailFilter::Unlocked, unl_lbl.as_str()),
                            (DetailFilter::Locked, lck_lbl.as_str()),
                            (DetailFilter::Hidden, hid_lbl.as_str()),
                        ] {
                            let pill_text = if lbl.is_empty() { opt.label() } else { lbl };
                            if filter_pill(
                                ui,
                                theme,
                                pill_text,
                                ps.detail_filter == opt,
                                false,
                                "Filter achievements",
                            )
                            .clicked()
                            {
                                ps.detail_filter = opt;
                            }
                        }

                        if filter_pill(
                            ui,
                            theme,
                            label_reveal_secrets(),
                            ps.reveal_hidden_all,
                            true,
                            "Show descriptions of locked hidden achievements",
                        )
                        .clicked()
                        {
                            ps.reveal_hidden_all = !ps.reveal_hidden_all;
                            ps.detail_version = ps.detail_version.wrapping_add(1);
                        }
                    };

                    let draw_sort_controls =
                        |ui: &mut Ui, ps: &mut PlatformAchievementState, rtl: bool| {
                            let draw_dir = |ui: &mut Ui, dir: &mut SortDirection| {
                                if filter_pill(
                                    ui,
                                    theme,
                                    label_sort_dir(*dir),
                                    false,
                                    false,
                                    "Toggle sort direction",
                                )
                                .clicked()
                                {
                                    *dir = match *dir {
                                        SortDirection::Asc => SortDirection::Desc,
                                        SortDirection::Desc => SortDirection::Asc,
                                    };
                                }
                            };
                            let draw_combo = |ui: &mut Ui, sort: &mut DetailSortField| {
                                let popup_id = ui.make_persistent_id(("ach_detail_sort", platform));
                                let is_open = ui.memory(|m| m.is_popup_open(popup_id));
                                let trigger =
                                    pill_dropdown_trigger(ui, theme, sort.label(), is_open);
                                if trigger.clicked() {
                                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                                }
                                egui::popup_below_widget(
                                    ui,
                                    popup_id,
                                    &trigger,
                                    egui::PopupCloseBehavior::CloseOnClick,
                                    |ui| {
                                        ui.set_min_width(184.0);
                                        ui.spacing_mut().item_spacing.y = 2.0;
                                        for opt in DetailSortField::ALL {
                                            if dropdown_menu_item(
                                                ui,
                                                theme,
                                                None,
                                                opt.label(),
                                                *sort == opt,
                                            )
                                            .clicked()
                                            {
                                                *sort = opt;
                                            }
                                        }
                                    },
                                );
                            };
                            if rtl {
                                draw_dir(ui, &mut ps.detail_sort_dir);
                                draw_combo(ui, &mut ps.detail_sort);
                            } else {
                                draw_combo(ui, &mut ps.detail_sort);
                                draw_dir(ui, &mut ps.detail_sort_dir);
                            }
                        };

                    if narrow {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                                draw_filters(ui, ps);
                            });
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                draw_sort_controls(ui, ps, false);
                            });
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            draw_filters(ui, ps);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                draw_sort_controls(ui, ps, true);
                            });
                        });
                    }
                });

            // Pixel-aligned Column Header Bar
            let table_w = ui.available_width();
            Frame::new()
                .fill(p.bg_table_header)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(vec2(table_w, 30.0), Sense::hover());
                    ui.painter().line_segment(
                        [pos2(hdr_rect.left(), hdr_rect.top()), pos2(hdr_rect.right(), hdr_rect.top())],
                        Stroke::new(1.0_f32, p.border_subtle),
                    );
                    ui.painter().line_segment(
                        [pos2(hdr_rect.left(), hdr_rect.bottom()), pos2(hdr_rect.right(), hdr_rect.bottom())],
                        Stroke::new(1.0_f32, p.border_subtle),
                    );
                    let cols = compute_detail_cols(hdr_rect.left(), table_w);
                    let headers = [
                        ("ACHIEVEMENT", Align::LEFT),
                        ("GLOBAL RARITY", Align::LEFT),
                        ("STATUS", Align::RIGHT),
                    ];
                    for (i, (lbl, align)) in headers.iter().enumerate() {
                        let r = Rect::from_min_size(
                            pos2(cols.x[i], hdr_rect.top()),
                            vec2(cols.w[i], hdr_rect.height()),
                        );
                        let layout = if *align == Align::RIGHT {
                            Layout::right_to_left(Align::Center)
                        } else {
                            Layout::left_to_right(Align::Center)
                        };
                        let mut cell = ui.new_child(UiBuilder::new().max_rect(r).layout(layout));
                        cell.shrink_clip_rect(r);
                        cell.label(
                            RichText::new(*lbl)
                                .font(font_semibold(10.0))
                                .color(p.text_muted),
                        );
                    }
                });

            let ps_ref = state.for_platform(platform);
            let total_items = ps_ref.active_items.len();
            let filtered_len = ps_ref.detail_filtered_indices.len();

            if loading_detail && total_items == 0 {
                ui.vertical_centered(|ui| {
                    ui.add_space(54.0);
                    ui.spinner();
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new(format!(
                            "Loading {} achievements for {}...",
                            platform.label(),
                            active_game.title
                        ))
                        .size(13.5)
                        .color(p.text_secondary),
                    );
                });
                return;
            }

            if filtered_len == 0 {
                ui.vertical_centered(|ui| {
                    ui.add_space(48.0);
                    ui.label(RichText::new(icons::TROPHY).size(32.0).color(p.text_muted));
                    ui.add_space(8.0);
                    let heading = if total_items == 0 {
                        match status_opt {
                            Some(AchievementSyncStatus::NoAchievements) => {
                                "This game has no achievements on this store"
                            }
                            Some(AchievementSyncStatus::Error) => {
                                "Could not load achievements"
                            }
                            _ => "No achievements available",
                        }
                    } else {
                        "No achievements match the current filter"
                    };
                    ui.label(
                        RichText::new(heading)
                            .size(15.5)
                            .strong()
                            .color(p.text_primary),
                    );
                    if total_items > 0 {
                        ui.add_space(12.0);
                        if gradient_pill_button(
                            ui,
                            theme,
                            &format!("{} Show All", icons::ARROW_COUNTER_CLOCKWISE),
                            true,
                        )
                        .clicked()
                        {
                            let ps = state.for_platform_mut(platform);
                            ps.detail_filter = DetailFilter::All;
                            ps.detail_search_query.clear();
                        }
                    }
                });
                return;
            }

            // Virtualized achievement rows
            const ACH_ROW_H: f32 = 76.0;
            let mut icons_to_request: Vec<String> = Vec::new();
            let mut key_to_reveal: Option<String> = None;

            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 0,
                    top: 2,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    let scroll_bounds = ui.available_rect_before_wrap();
                    let scroll_h = scroll_bounds.height().max(120.0);
                    let ps = match platform {
                        AchievementPlatform::Steam => &state.steam,
                        AchievementPlatform::Gog => &state.gog,
                    };
                    ScrollArea::vertical()
                        .id_salt(("ach_detail_scroll", platform, &active_game.game_id))
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show_rows(ui, ACH_ROW_H, filtered_len, |ui, range| {
                            ui.set_clip_rect(ui.clip_rect().intersect(scroll_bounds));
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let row_w = ui.available_width();
                            for vis_idx in range {
                                let item = &ps.active_items[ps.detail_filtered_indices[vis_idx]];
                                let is_last = vis_idx + 1 == filtered_len;
                                let masked = item.hidden
                                    && !item.unlocked
                                    && !item.description.is_empty()
                                    && !ps.reveal_hidden_all
                                    && !ps.revealed_keys.contains(&item.key);
                                let tex = item
                                    .icon_url
                                    .as_ref()
                                    .and_then(|u| state.textures.get(u));
                                if tex.is_none() {
                                    if let Some(ref url) = item.icon_url {
                                        if !state.pending_icons.contains(url)
                                            && !state.failed_icons.contains(url)
                                        {
                                            icons_to_request.push(url.clone());
                                        }
                                    }
                                }
                                ui.push_id(&item.key, |ui| {
                                    if render_achievement_row(
                                        ui,
                                        theme,
                                        platform,
                                        item,
                                        tex,
                                        masked,
                                        row_w,
                                        ACH_ROW_H,
                                        is_last,
                                    ) {
                                        key_to_reveal = Some(item.key.clone());
                                    }
                                });
                            }
                        });
                });

            if let Some(k) = key_to_reveal {
                let ps = state.for_platform_mut(platform);
                ps.revealed_keys.insert(k);
                ps.detail_version = ps.detail_version.wrapping_add(1);
            }
            for url in icons_to_request {
                if state.pending_icons.insert(url.clone()) {
                    actions.push(AchievementsAction::RequestIcon(url));
                }
            }
        });

    actions
}

#[derive(Clone, Copy)]
struct DetailCols {
    x: [f32; 3],
    w: [f32; 3],
}

fn compute_detail_cols(left_x: f32, total_w: f32) -> DetailCols {
    const PAD: f32 = 16.0;
    const GAP: f32 = 16.0;
    let inner = (total_w - PAD * 2.0 - GAP * 2.0).max(460.0);
    let w_status = (inner * 0.17).clamp(112.0, 152.0);
    let w_rarity = (inner * 0.21).clamp(138.0, 200.0);
    let w_ach = (inner - w_status - w_rarity).max(200.0);
    DetailCols {
        x: [
            left_x + PAD,
            left_x + PAD + w_ach + GAP,
            left_x + PAD + w_ach + GAP + w_rarity + GAP,
        ],
        w: [w_ach, w_rarity, w_status],
    }
}

fn mini_stat_col(
    ui: &mut Ui,
    theme: &ComputedTheme,
    width: f32,
    label: &str,
    value: &str,
    color: egui::Color32,
) {
    ui.allocate_ui_with_layout(vec2(width, 38.0), Layout::top_down(Align::LEFT), |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(
            RichText::new(label)
                .font(font_semibold(9.5))
                .color(theme.palette.text_muted),
        );
        ui.label(
            RichText::new(value)
                .font(font_mono_medium(17.0))
                .color(color),
        );
    });
}

#[allow(clippy::too_many_arguments)]
fn render_achievement_row(
    ui: &mut Ui,
    theme: &ComputedTheme,
    platform: AchievementPlatform,
    item: &DisplayAchievement,
    tex: Option<&TextureHandle>,
    masked: bool,
    row_w: f32,
    row_h: f32,
    is_last: bool,
) -> bool {
    let p = &theme.palette;
    let (rect, resp) = ui.allocate_exact_size(
        vec2(row_w, row_h),
        if masked { Sense::click() } else { Sense::hover() },
    );
    if !ui.is_rect_visible(rect) {
        return false;
    }

    let hovered = resp.hovered() || ui.rect_contains_pointer(rect);
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(resp.id.with("hover"), hovered, 0.14);
    let pill_rect = rect.shrink2(vec2(8.0, 3.0));
    if item.unlocked {
        let base_tint = with_alpha_scale(p.emerald_bg, 0.22);
        let bg = lerp_color(base_tint, p.bg_row_hover, hover_t * 0.7);
        ui.painter()
            .rect_filled(pill_rect, CornerRadius::same(10), bg);
        // Subtle emerald left indicator bar for unlocked achievements
        let bar = Rect::from_min_size(
            pos2(pill_rect.left() + 2.0, pill_rect.top() + 10.0),
            vec2(3.0, (pill_rect.height() - 20.0).max(16.0)),
        );
        ui.painter()
            .rect_filled(bar, CornerRadius::same(2), p.emerald);
    } else if hover_t > 0.01 {
        ui.painter().rect_filled(
            pill_rect,
            CornerRadius::same(10),
            with_alpha_scale(p.bg_row_hover, hover_t),
        );
    }
    if masked && hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if !is_last {
        ui.painter().line_segment(
            [pos2(rect.left() + 16.0, rect.bottom()), pos2(rect.right() - 16.0, rect.bottom())],
            Stroke::new(1.0_f32, p.border_subtle),
        );
    }

    let cols = compute_detail_cols(rect.left(), row_w);

    // Col 0: 48x48 Icon + Title + Description
    let icon_rect = Rect::from_min_size(
        pos2(cols.x[0] + 4.0, rect.center().y - 24.0),
        vec2(48.0, 48.0),
    );
    if let Some(t) = tex {
        let img = egui::Image::new(t)
            .fit_to_exact_size(vec2(48.0, 48.0))
            .corner_radius(CornerRadius::same(9))
            .tint(if item.unlocked {
                egui::Color32::WHITE
            } else {
                egui::Color32::from_rgba_unmultiplied(165, 165, 178, 185)
            });
        ui.put(icon_rect, img);
    } else {
        ui.painter().rect_filled(
            icon_rect,
            CornerRadius::same(9),
            if item.unlocked { p.emerald_bg } else { p.bg_inset },
        );
        ui.painter().text(
            icon_rect.center(),
            egui::Align2::CENTER_CENTER,
            if item.unlocked { icons::TROPHY } else { icons::LOCK },
            egui::FontId::proportional(20.0),
            if item.unlocked { p.emerald_text } else { p.text_muted },
        );
    }
    ui.painter().rect_stroke(
        icon_rect,
        CornerRadius::same(9),
        Stroke::new(
            1.0_f32,
            if item.unlocked {
                p.emerald_border
            } else {
                p.border_subtle
            },
        ),
        egui::StrokeKind::Inside,
    );

    let text_left = icon_rect.right() + 14.0;
    let text_w = (cols.x[0] + cols.w[0] - text_left).max(120.0);
    let text_rect = Rect::from_min_size(
        pos2(text_left, rect.top() + 13.0),
        vec2(text_w, (row_h - 26.0).max(36.0)),
    );
    {
        let mut tcell = ui.new_child(
            UiBuilder::new()
                .max_rect(text_rect)
                .layout(Layout::top_down(Align::LEFT)),
        );
        tcell.shrink_clip_rect(text_rect);
        tcell.spacing_mut().item_spacing.y = 4.0;

        tcell.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add(
                egui::Label::new(
                    RichText::new(&item.name)
                        .font(font_semibold(13.5))
                        .color(if item.unlocked {
                            p.text_primary
                        } else {
                            p.text_secondary
                        }),
                )
                .truncate(),
            )
            .on_hover_text(&item.name);
            if item.hidden {
                badge(ui, "Hidden", p.violet_bg, p.violet_text, None);
            }
        });

        let desc_text = if masked {
            "Hidden achievement — click row to reveal description"
        } else if item.description.is_empty() {
            if item.hidden && platform == AchievementPlatform::Steam {
                "Description hidden by Steam"
            } else {
                "No description provided"
            }
        } else {
            item.description.as_str()
        };
        tcell.add(
            egui::Label::new(
                RichText::new(desc_text)
                    .size(12.0)
                    .color(if masked { p.violet_text } else { p.text_muted }),
            )
            .truncate(),
        )
        .on_hover_text(desc_text);
    }

    // Col 1: Global Rarity pill + subtle rarity meter bar
    let r1 = Rect::from_min_size(
        pos2(cols.x[1], rect.top() + 15.0),
        vec2(cols.w[1], (row_h - 30.0).max(32.0)),
    );
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r1)
                .layout(Layout::top_down(Align::LEFT)),
        );
        cell.shrink_clip_rect(r1);
        cell.spacing_mut().item_spacing.y = 6.0;

        if !item.rarity_str.is_empty() {
            let (bg, fg, bar_col) = match item.rarity_tier {
                RarityTier::UltraRare => (p.magenta_bg, p.magenta_text, p.magenta),
                RarityTier::Rare => (p.cyan_bg, p.cyan_text, p.cyan),
                RarityTier::Uncommon => (p.violet_bg, p.violet_text, p.violet),
                _ => (p.bg_badge_neutral, p.text_secondary, p.text_muted),
            };
            badge(&mut cell, &item.rarity_str, bg, fg, None);
            if let Some(pct_val) = item.rarity_pct {
                let bar_w = (cols.w[1] - 12.0).clamp(60.0, 140.0);
                let (brect, _) = cell.allocate_exact_size(vec2(bar_w, 4.0), Sense::hover());
                cell.painter()
                    .rect_filled(brect, CornerRadius::same(2), p.bg_track);
                let fill_w = (brect.width() * (pct_val / 100.0).clamp(0.03, 1.0)).max(3.0);
                cell.painter().rect_filled(
                    Rect::from_min_size(brect.min, vec2(fill_w, brect.height())),
                    CornerRadius::same(2),
                    bar_col,
                );
            }
        } else {
            cell.label(RichText::new("—").size(12.0).color(p.text_muted));
        }
    }

    // Col 2: Status (Unlocked date or Locked)
    let r2 = Rect::from_min_size(pos2(cols.x[2], rect.top()), vec2(cols.w[2], row_h));
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r2)
                .layout(Layout::right_to_left(Align::Center)),
        );
        cell.shrink_clip_rect(r2);
        if item.unlocked {
            badge(
                &mut cell,
                &item.unlock_date_str,
                p.emerald_bg,
                p.emerald_text,
                Some(p.emerald_border),
            );
        } else {
            badge(&mut cell, "Locked", p.bg_badge_neutral, p.text_muted, None);
        }
    }

    masked && resp.clicked()
}

#[allow(clippy::too_many_arguments)]
fn kpi_card(
    ui: &mut Ui,
    theme: &ComputedTheme,
    width: f32,
    label: &str,
    value: &str,
    sub1: &str,
    sub2: &str,
    accent: egui::Color32,
) {
    let p = &theme.palette;
    card_frame(theme).show(ui, |ui| {
        ui.set_min_size(vec2((width - 32.0).max(100.0), 74.0));
        ui.set_max_size(vec2((width - 32.0).max(100.0), 74.0));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(
                RichText::new(label)
                    .font(font_semibold(10.0))
                    .color(p.text_muted),
            );
            ui.label(
                RichText::new(value)
                    .font(font_mono_medium(20.0))
                    .color(accent),
            );
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                ui.label(
                    RichText::new(sub1)
                        .font(font_medium(11.0))
                        .color(p.text_secondary),
                );
                if !sub2.is_empty() {
                    ui.label(RichText::new(sub2).size(11.0).color(p.text_muted));
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_record(platform: AchievementPlatform, game_id: &str, idx: u32, name: &str) -> AchievementRecord {
        AchievementRecord {
            platform,
            game_id: game_id.to_string(),
            achievement_key: format!("ACH_{}", idx),
            sort_order: idx,
            name: name.to_string(),
            description: format!("Description for {}", name),
            hidden: false,
            unlocked: idx.is_multiple_of(2),
            unlocked_at: None,
            rarity_pct: Some(25.0),
            icon_unlocked_url: None,
            icon_locked_url: None,
        }
    }

    #[test]
    fn detail_search_is_isolated_and_reset_on_game_switch_for_steam_and_gog() {
        for platform in [AchievementPlatform::Steam, AchievementPlatform::Gog] {
            let mut ps = PlatformAchievementState::new(platform);
            ps.open_game(SelectedAchievementGame {
                platform,
                game_id: "601150".to_string(),
                title: "Devil May Cry 5".to_string(),
                store_url: None,
                playtime_minutes: 120,
            });
            ps.apply_detail_data(
                "601150",
                None,
                vec![
                    mk_record(platform, "601150", 0, "Let's Rock!"),
                    mk_record(platform, "601150", 1, "Dance with the Devil"),
                    mk_record(platform, "601150", 2, "Reunion"),
                ],
                true,
                None,
            );

            // Opening a game starts with an empty detail search and shows all achievements.
            ps.ensure_detail_filter();
            assert_eq!(ps.detail_filtered_indices.len(), 3);

            // Searching inside the game filters only that game's achievements.
            ps.detail_search_query = "devil".to_string();
            ps.ensure_detail_filter();
            assert_eq!(ps.detail_filtered_indices.len(), 1);

            // Opening a different game resets detail_search_query so all achievements appear.
            ps.open_game(SelectedAchievementGame {
                platform,
                game_id: "631510".to_string(),
                title: "Devil May Cry HD Collection".to_string(),
                store_url: None,
                playtime_minutes: 60,
            });
            assert!(ps.detail_search_query.is_empty());
            ps.apply_detail_data(
                "631510",
                None,
                vec![
                    mk_record(platform, "631510", 0, "Every Knee Will Bend"),
                    mk_record(platform, "631510", 1, "Blue Devil"),
                ],
                true,
                None,
            );
            ps.ensure_detail_filter();
            assert_eq!(ps.detail_filtered_indices.len(), 2);

            // Closing the game also clears detail_search_query.
            ps.detail_search_query = "blue".to_string();
            ps.close_game();
            assert!(ps.detail_search_query.is_empty());
        }
    }
}
