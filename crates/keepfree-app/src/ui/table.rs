use crate::app::{FilterTab, SortDirection, SortField};
use crate::currency::format_price;
use crate::theme::{font_mono_medium, font_semibold, ComputedTheme};
use crate::ui::widgets::{
    badge, badge_fixed, dropdown_menu_item, filter_pill, gradient_pill_button, lerp_color,
    pill_button, pill_dropdown_trigger, row_action_button, with_alpha_scale, ActionTone,
};
use egui::{
    pos2, vec2, Align, CornerRadius, Frame, Layout, Margin, Rect, RichText, ScrollArea, Sense,
    Stroke, Ui, UiBuilder,
};
use egui_phosphor::regular as icons;
use keepfree_core::models::{GameRecord, MatchStatus};
use std::sync::OnceLock;

fn static_on_sale_label() -> &'static str {
    static L: OnceLock<String> = OnceLock::new();
    L.get_or_init(|| format!("{} On Sale", icons::FLAME))
}

fn static_not_on_wl_label() -> &'static str {
    static L: OnceLock<String> = OnceLock::new();
    L.get_or_init(|| format!("{} Not on GOG WL", icons::HEART_BREAK))
}

fn static_hide_owned_label() -> &'static str {
    static L: OnceLock<String> = OnceLock::new();
    L.get_or_init(|| format!("{} Hide GOG Owned", icons::EYE_SLASH))
}

fn static_sort_dir_label(dir: SortDirection) -> &'static str {
    static ASC: OnceLock<String> = OnceLock::new();
    static DESC: OnceLock<String> = OnceLock::new();
    match dir {
        SortDirection::Asc => ASC.get_or_init(|| format!("{} Asc", icons::ARROW_UP)),
        SortDirection::Desc => DESC.get_or_init(|| format!("{} Desc", icons::ARROW_DOWN)),
    }
}

pub enum RowAction {
    MatchOverride(u32, Option<MatchStatus>),
    ToggleOwnedOnGog(u32, bool),
    ToggleSkipped(u32, bool),
    EditGame(Box<GameRecord>),
    OpenExternal(String),
    OpenSettings,
    OpenPaste,
    TriggerSync,
    ResetFilters,
}

pub struct TableFilters<'a> {
    pub active_tab: FilterTab,
    pub only_on_sale: &'a mut bool,
    pub only_not_on_gog_wishlist: &'a mut bool,
    pub hide_owned_on_gog: &'a mut bool,
    pub sort_field: &'a mut SortField,
    pub sort_dir: &'a mut SortDirection,
}

const ROW_HEIGHT: f32 = 66.0;
const H_PAD: f32 = 16.0;
const COL_GAP: f32 = 12.0;

/// Exact X-offset & width for each of the 5 columns so header and every row align pixel-for-pixel.
#[derive(Clone, Copy)]
struct TableColumns {
    x: [f32; 5],
    w: [f32; 5],
}

fn compute_columns(left_x: f32, total_width: f32) -> TableColumns {
    let inner_w = (total_width - H_PAD * 2.0 - COL_GAP * 4.0).max(560.0);

    // Responsive proportional sizing with sensible clamps for Source, Price, and Actions
    let w_source = (inner_w * 0.11).clamp(96.0, 126.0);
    let w_price = (inner_w * 0.18).clamp(132.0, 224.0);
    let w_actions = (inner_w * 0.19).clamp(184.0, 228.0);
    let remaining = (inner_w - w_source - w_price - w_actions).max(200.0);
    let w_game = remaining * 0.56;
    let w_match = remaining * 0.44;

    let w = [w_game, w_source, w_match, w_price, w_actions];
    let mut x = [0.0; 5];
    let mut cursor = left_x + H_PAD;
    for i in 0..5 {
        x[i] = cursor;
        cursor += w[i] + COL_GAP;
    }
    TableColumns { x, w }
}

pub fn render_table_card(
    ui: &mut Ui,
    theme: &ComputedTheme,
    games: &[GameRecord],
    filtered_indices: &[usize],
    selected_appid: Option<u32>,
    filters: &mut TableFilters<'_>,
) -> Option<RowAction> {
    let p = &theme.palette;
    let mut action: Option<RowAction> = None;

    Frame::new()
        .fill(p.bg_card)
        .stroke(theme.card_stroke())
        .shadow(theme.soft_card_shadow())
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            ui.spacing_mut().item_spacing.y = 0.0;

            // 1. Toolbar (responsive wrapping)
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
                    let narrow = ui.available_width() < 860.0;
                    if narrow {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            render_toolbar_title(ui, theme, filters.active_tab, filtered_indices.len());
                            render_toolbar_controls(ui, theme, filters, false);
                        });
                    } else {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            render_toolbar_title(ui, theme, filters.active_tab, filtered_indices.len());
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                render_toolbar_controls(ui, theme, filters, true);
                            });
                        });
                    }
                });

            // 2. Column header bar (pixel-aligned with rows)
            let table_w = ui.available_width();
            let content_w = table_w.max(560.0);

            Frame::new()
                .fill(p.bg_table_header)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    let (hdr_rect, _) =
                        ui.allocate_exact_size(vec2(table_w, 32.0), egui::Sense::hover());
                    ui.painter().line_segment(
                        [
                            pos2(hdr_rect.left(), hdr_rect.top()),
                            pos2(hdr_rect.right(), hdr_rect.top()),
                        ],
                        Stroke::new(1.0_f32, p.border_subtle),
                    );
                    ui.painter().line_segment(
                        [
                            pos2(hdr_rect.left(), hdr_rect.bottom()),
                            pos2(hdr_rect.right(), hdr_rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, p.border_subtle),
                    );
                    let cols = compute_columns(hdr_rect.left(), content_w);

                    let price_header = match filters.active_tab {
                        FilterTab::NonGogOwned | FilterTab::NonGogWishlist => "STEAM PRICE",
                        FilterTab::GogWishlist
                        | FilterTab::All
                        | FilterTab::ToBuy
                        | FilterTab::NeedsReview => "PRICE",
                        _ => "GOG PRICE",
                    };
                    let headers = [
                        ("GAME", Align::LEFT),
                        ("SOURCE", Align::LEFT),
                        ("GOG MATCH", Align::LEFT),
                        (price_header, Align::LEFT),
                        ("ACTIONS", Align::RIGHT),
                    ];
                    for (i, (label, align)) in headers.iter().enumerate() {
                        let col_rect = Rect::from_min_size(
                            pos2(cols.x[i], hdr_rect.top()),
                            vec2(cols.w[i], hdr_rect.height()),
                        );
                        let layout = if *align == Align::RIGHT {
                            Layout::right_to_left(Align::Center)
                        } else {
                            Layout::left_to_right(Align::Center)
                        };
                        let mut cell = ui.new_child(UiBuilder::new().max_rect(col_rect).layout(layout));
                        cell.shrink_clip_rect(col_rect);
                        cell.label(
                            RichText::new(*label)
                                .font(font_semibold(10.0))
                                .color(p.text_muted),
                        );
                    }
                });

            // 3. Empty state or Virtualized rows
            if filtered_indices.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(48.0);
                    ui.label(RichText::new(icons::BOOKS).size(32.0).color(p.text_muted));
                    ui.add_space(8.0);
                    let empty_title = if games.is_empty() {
                        "No games indexed yet"
                    } else {
                        "No games match the current filter"
                    };
                    ui.label(
                        RichText::new(empty_title)
                            .size(16.0)
                            .strong()
                            .color(p.text_primary),
                    );
                    ui.add_space(6.0);
                    let empty_sub = if games.is_empty() {
                        "Connect your Steam or GOG account in Settings, paste your Steam library, or run a local sync to start tracking DRM-free matches."
                    } else {
                        "Clear your search query or reset active filters to view your indexed games."
                    };
                    ui.allocate_ui(vec2(520.0_f32.min(ui.available_width() - 32.0), 0.0), |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new(empty_sub).size(13.0).color(p.text_secondary));
                        });
                    });
                    ui.add_space(16.0);
                    ui.horizontal(|ui| {
                        let btn_row_w = if games.is_empty() { 380.0 } else { 140.0 };
                        let pad = ((ui.available_width() - btn_row_w) * 0.5).max(0.0);
                        ui.add_space(pad);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if games.is_empty() {
                            if gradient_pill_button(
                                ui,
                                theme,
                                &format!("{} Open Settings", icons::GEAR),
                                true,
                            )
                            .clicked()
                            {
                                action = Some(RowAction::OpenSettings);
                            }
                            if pill_button(
                                ui,
                                theme,
                                &format!("{} Paste Library", icons::CLIPBOARD_TEXT),
                                true,
                            )
                            .clicked()
                            {
                                action = Some(RowAction::OpenPaste);
                            }
                            if pill_button(
                                ui,
                                theme,
                                &format!("{} Sync Now", icons::ARROWS_CLOCKWISE),
                                true,
                            )
                            .clicked()
                            {
                                action = Some(RowAction::TriggerSync);
                            }
                        } else if gradient_pill_button(
                            ui,
                            theme,
                            &format!("{} Reset Filters", icons::ARROW_COUNTER_CLOCKWISE),
                            true,
                        )
                        .clicked()
                        {
                            action = Some(RowAction::ResetFilters);
                        }
                    });
                });
                return;
            }

            // Reserve 1px top + 10px bottom inset and clamp clip rect strictly inside the scroll bounds
            // so egui's default clip_rect_margin never lets scrolled rows bleed into the header or rounded bottom corners.
            Frame::new()
                .inner_margin(Margin {
                    left: 0,
                    right: 0,
                    top: 1,
                    bottom: 10,
                })
                .show(ui, |ui| {
                    let scroll_bounds = ui.available_rect_before_wrap();
                    let scroll_h = scroll_bounds.height().max(80.0);
                    let total_rows = filtered_indices.len();
                    ScrollArea::vertical()
                        .id_salt("games_virtual_scroll")
                        .max_height(scroll_h)
                        .auto_shrink([false, false])
                        .show_rows(ui, ROW_HEIGHT, total_rows, |ui, row_range| {
                            ui.set_clip_rect(ui.clip_rect().intersect(scroll_bounds));
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let row_w = ui.available_width();
                            for vis_idx in row_range {
                                let game = &games[filtered_indices[vis_idx]];
                                let is_selected = selected_appid == Some(game.steam_appid);
                                let is_last = vis_idx + 1 == total_rows;
                                ui.push_id(game.steam_appid, |ui| {
                                    if let Some(a) = render_game_row(
                                        ui,
                                        theme,
                                        game,
                                        filters.active_tab,
                                        row_w,
                                        is_selected,
                                        is_last,
                                    ) {
                                        action = Some(a);
                                    }
                                });
                            }
                        });
                });
        });

    action
}

fn render_toolbar_title(ui: &mut Ui, theme: &ComputedTheme, tab: FilterTab, count: usize) {
    let p = &theme.palette;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            RichText::new(tab.title())
                .font(font_semibold(14.5))
                .color(p.text_primary),
        );
        badge(ui, &count.to_string(), p.cyan_bg, p.cyan_text, None);
    });
}

fn render_toolbar_controls(
    ui: &mut Ui,
    theme: &ComputedTheme,
    filters: &mut TableFilters<'_>,
    right_to_left: bool,
) {
    ui.spacing_mut().item_spacing.x = 6.0;

    let draw_sort_dir = |ui: &mut Ui, sort_dir: &mut SortDirection| {
        if filter_pill(
            ui,
            theme,
            static_sort_dir_label(*sort_dir),
            false,
            false,
            "Toggle ascending / descending sort",
        )
        .clicked()
        {
            *sort_dir = match *sort_dir {
                SortDirection::Asc => SortDirection::Desc,
                SortDirection::Desc => SortDirection::Asc,
            };
        }
    };

    let draw_sort_combo = |ui: &mut Ui, sort_field: &mut SortField| {
        let popup_id = ui.make_persistent_id("table_sort_popup");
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
                ui.set_min_width(182.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                for opt in SortField::ALL {
                    if dropdown_menu_item(ui, theme, None, opt.label(), *sort_field == opt)
                        .clicked()
                    {
                        *sort_field = opt;
                    }
                }
            },
        );
    };

    let sale_tooltip = match filters.active_tab {
        FilterTab::NonGogOwned | FilterTab::NonGogWishlist => {
            "Show only games currently discounted on Steam"
        }
        FilterTab::GogWishlist | FilterTab::All | FilterTab::NeedsReview => {
            "Show only games currently discounted on GOG or Steam"
        }
        _ => "Show only games currently discounted on GOG",
    };

    let draw_pills = |ui: &mut Ui,
                      only_on_sale: &mut bool,
                      only_not_on_gog_wishlist: &mut bool,
                      hide_owned_on_gog: &mut bool| {
        if filter_pill(
            ui,
            theme,
            static_on_sale_label(),
            *only_on_sale,
            false,
            sale_tooltip,
        )
        .clicked()
        {
            *only_on_sale = !*only_on_sale;
        }
        if filter_pill(
            ui,
            theme,
            static_not_on_wl_label(),
            *only_not_on_gog_wishlist,
            true,
            "Show only games not yet on your GOG.com Wishlist",
        )
        .clicked()
        {
            *only_not_on_gog_wishlist = !*only_not_on_gog_wishlist;
        }
        if filter_pill(
            ui,
            theme,
            static_hide_owned_label(),
            *hide_owned_on_gog,
            false,
            "Hide games already owned on GOG",
        )
        .clicked()
        {
            *hide_owned_on_gog = !*hide_owned_on_gog;
        }
    };

    if right_to_left {
        draw_sort_dir(ui, filters.sort_dir);
        draw_sort_combo(ui, filters.sort_field);
        if filter_pill(
            ui,
            theme,
            static_hide_owned_label(),
            *filters.hide_owned_on_gog,
            false,
            "Hide games already owned on GOG",
        )
        .clicked()
        {
            *filters.hide_owned_on_gog = !*filters.hide_owned_on_gog;
        }
        if filter_pill(
            ui,
            theme,
            static_not_on_wl_label(),
            *filters.only_not_on_gog_wishlist,
            true,
            "Show only games not yet on your GOG.com Wishlist",
        )
        .clicked()
        {
            *filters.only_not_on_gog_wishlist = !*filters.only_not_on_gog_wishlist;
        }
        if filter_pill(
            ui,
            theme,
            static_on_sale_label(),
            *filters.only_on_sale,
            false,
            sale_tooltip,
        )
        .clicked()
        {
            *filters.only_on_sale = !*filters.only_on_sale;
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            draw_pills(
                ui,
                filters.only_on_sale,
                filters.only_not_on_gog_wishlist,
                filters.hide_owned_on_gog,
            );
            draw_sort_combo(ui, filters.sort_field);
            draw_sort_dir(ui, filters.sort_dir);
        });
    }
}

fn render_game_row(
    ui: &mut Ui,
    theme: &ComputedTheme,
    g: &GameRecord,
    active_tab: FilterTab,
    row_w: f32,
    is_selected: bool,
    is_last: bool,
) -> Option<RowAction> {
    let p = &theme.palette;
    let mut action: Option<RowAction> = None;

    let (row_rect, row_resp) = ui.allocate_exact_size(vec2(row_w, ROW_HEIGHT), Sense::click());

    if !ui.is_rect_visible(row_rect) {
        return None;
    }

    let row_hovered = row_resp.hovered() || ui.rect_contains_pointer(row_rect);
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(row_resp.id.with("hover"), row_hovered, 0.14);
    let sel_t = ui
        .ctx()
        .animate_bool_with_time(row_resp.id.with("sel"), is_selected, 0.16);

    let bg = lerp_color(
        with_alpha_scale(p.bg_row_hover, hover_t),
        with_alpha_scale(p.cyan_bg, 0.85),
        sel_t,
    );
    if bg.a() > 0 {
        let hover_rect = row_rect.shrink2(vec2(8.0, 3.0));
        ui.painter()
            .rect_filled(hover_rect, CornerRadius::same(10), bg);
        if sel_t > 0.02 {
            let bar_rect = Rect::from_center_size(
                pos2(hover_rect.left() + 2.5, hover_rect.center().y),
                vec2(3.0, 28.0 * sel_t),
            );
            ui.painter()
                .rect_filled(bar_rect, CornerRadius::same(2), with_alpha_scale(p.cyan, sel_t));
        }
    }
    if !is_last {
        ui.painter().line_segment(
            [
                pos2(row_rect.left() + 16.0, row_rect.bottom()),
                pos2(row_rect.right() - 16.0, row_rect.bottom()),
            ],
            Stroke::new(1.0_f32, p.border_subtle),
        );
    }

    let cols = compute_columns(row_rect.left(), row_w);
    let y_top = row_rect.top() + 10.0;
    let y_h = (ROW_HEIGHT - 20.0).max(24.0);
    let title_color = if g.skipped {
        p.text_muted
    } else {
        p.text_primary
    };

    // Col 0: Game title + inline status pills (tightly paired with title, never floating into Source)
    let r0 = Rect::from_min_size(pos2(cols.x[0], y_top), vec2(cols.w[0], y_h));
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r0)
                .layout(Layout::top_down(Align::LEFT)),
        );
        cell.shrink_clip_rect(r0);
        cell.spacing_mut().item_spacing.y = 4.0;

        let badges_est_w: f32 = if g.skipped { 64.0 } else { 0.0 };
        let title_max_w = if badges_est_w > 0.0 {
            (cols.w[0] - badges_est_w - 12.0).max(110.0)
        } else {
            cols.w[0]
        };

        cell.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.scope(|ui| {
                ui.set_max_width(title_max_w);
                ui.add(
                    egui::Label::new(
                        RichText::new(&g.title)
                            .font(font_semibold(13.0))
                            .color(title_color),
                    )
                    .truncate(),
                )
                .on_hover_text(&g.title);
            });
            if g.skipped {
                badge(ui, "Skipped", p.bg_badge_neutral, p.text_muted, None);
            }
        });

        let mut meta_parts = Vec::new();
        match g.steam_source.as_str() {
            "gog_wishlist" => meta_parts.push("GOG.com Wishlist".to_string()),
            "gog_owned" => meta_parts.push("GOG Library".to_string()),
            _ => meta_parts.push(format!("AppID {}", g.steam_appid)),
        }
        if let Some(yr) = g.steam_release_year {
            meta_parts.push(yr.to_string());
        }
        if g.playtime_minutes > 0 {
            meta_parts.push(format!("{:.1} hrs", g.playtime_minutes as f64 / 60.0));
        }
        let meta_joined = meta_parts.join(" · ");
        cell.add(
            egui::Label::new(
                RichText::new(&meta_joined)
                    .size(11.0)
                    .color(p.text_muted),
            )
            .truncate(),
        )
        .on_hover_text(&meta_joined);
    }

    // Col 1: Normalized Source badges (uniform fixed-width pills, vertically centered)
    let r1 = Rect::from_min_size(pos2(cols.x[1], row_rect.top()), vec2(cols.w[1], ROW_HEIGHT));
    {
        let mut source_badges: Vec<(&'static str, egui::Color32, egui::Color32)> =
            Vec::with_capacity(2);
        if g.owned_on_steam {
            source_badges.push(("Steam Owned", p.steam_bg, p.steam_text));
        } else if g.on_wishlist {
            source_badges.push(("Steam WL", p.cyan_bg, p.cyan_text));
        }
        if g.owned_on_gog {
            source_badges.push(("GOG Owned", p.gog_owned_bg, p.gog_owned_text));
        } else if g.on_gog_wishlist {
            source_badges.push(("GOG WL", p.violet_bg, p.violet_text));
        }
        if source_badges.is_empty() {
            source_badges.push(("GOG Only", p.violet_bg, p.violet_text));
        }

        const BADGE_H: f32 = 22.0;
        const BADGE_GAP: f32 = 4.0;
        let pill_w = 92.0_f32.min(r1.width());
        let total_h = BADGE_H * source_badges.len() as f32
            + BADGE_GAP * source_badges.len().saturating_sub(1) as f32;
        let mut y = r1.center().y - total_h * 0.5;

        for (label, bg, fg) in source_badges {
            let slot = Rect::from_min_size(pos2(r1.left(), y), vec2(r1.width(), BADGE_H));
            let mut cell = ui.new_child(
                UiBuilder::new()
                    .max_rect(slot)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            cell.shrink_clip_rect(slot);
            badge_fixed(&mut cell, label, pill_w, bg, fg, None);
            y += BADGE_H + BADGE_GAP;
        }
    }

    // Col 2: GOG Match status + alt title + match reason
    let r2 = Rect::from_min_size(pos2(cols.x[2], y_top), vec2(cols.w[2], y_h));
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r2)
                .layout(Layout::top_down(Align::LEFT)),
        );
        cell.shrink_clip_rect(r2);
        cell.spacing_mut().item_spacing.y = 4.0;

        cell.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            match g.match_status {
                MatchStatus::Exact => {
                    badge(ui, "Exact", p.emerald_bg, p.emerald_text, None);
                }
                MatchStatus::EditionOrBundle => {
                    badge(ui, "Edition / Bundle", p.cyan_bg, p.cyan_text, None);
                }
                MatchStatus::NeedsReview => {
                    badge(ui, "Needs Review", p.amber_bg, p.amber_text, None);
                }
                MatchStatus::Unavailable => {
                    badge(ui, "Unavailable", p.bg_badge_neutral, p.text_muted, None);
                }
            }
            if g.gog_coming_soon {
                badge(ui, "Coming Soon", p.violet_bg, p.violet_text, None);
            }
            if let Some(ref gt) = g.gog_title {
                if !gt.eq_ignore_ascii_case(&g.title) {
                    let extra = match g.gog_release_year {
                        Some(y) => format!("{} ({})", gt, y),
                        None => gt.clone(),
                    };
                    ui.add(
                        egui::Label::new(RichText::new(&extra).size(11.5).color(p.text_secondary))
                            .truncate(),
                    )
                    .on_hover_text(&extra);
                }
            }
        });
        if let Some(ref reason) = g.match_reason {
            cell.add(
                egui::Label::new(RichText::new(reason).size(11.0).color(p.text_muted)).truncate(),
            )
            .on_hover_text(reason);
        }
    }

    // Col 3: Contextual Price (GOG and/or Steam for Steam-Only & Steam Wishlist games)
    let r3 = Rect::from_min_size(pos2(cols.x[3], row_rect.top()), vec2(cols.w[3], ROW_HEIGHT));
    render_price_cell(ui, theme, g, active_tab, r3);

    // Col 4: Row actions (right-aligned & vertically centered; neutral icons fade in on row hover)
    let r4 = Rect::from_min_size(pos2(cols.x[4], row_rect.top()), vec2(cols.w[4], ROW_HEIGHT));
    {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(r4)
                .layout(Layout::right_to_left(Align::Center)),
        );
        cell.shrink_clip_rect(r4);
        cell.spacing_mut().item_spacing.x = 4.0;

        if let Some(ref url) = g.gog_url {
            if row_action_button(
                &mut cell,
                theme,
                icons::ARROW_SQUARE_OUT,
                "Open GOG Store page",
                ActionTone::Neutral,
                hover_t,
            )
            .clicked()
            {
                action = Some(RowAction::OpenExternal(url.clone()));
            }
        }

        if row_action_button(
            &mut cell,
            theme,
            icons::SLIDERS_HORIZONTAL,
            "Inspect & edit GOG match",
            ActionTone::Neutral,
            hover_t,
        )
        .clicked()
        {
            action = Some(RowAction::EditGame(Box::new(g.clone())));
        }

        if row_action_button(
            &mut cell,
            theme,
            icons::PROHIBIT,
            if g.skipped {
                "Restore to migration list"
            } else {
                "Skip / Won't re-buy on GOG"
            },
            if g.skipped {
                ActionTone::SkipActive
            } else {
                ActionTone::Neutral
            },
            hover_t,
        )
        .clicked()
        {
            action = Some(RowAction::ToggleSkipped(g.steam_appid, g.skipped));
        }

        if row_action_button(
            &mut cell,
            theme,
            icons::GAME_CONTROLLER,
            if g.owned_on_gog {
                "Unmark Owned on GOG"
            } else {
                "Mark as Owned on GOG"
            },
            if g.owned_on_gog {
                ActionTone::OwnedActive
            } else {
                ActionTone::Neutral
            },
            hover_t,
        )
        .clicked()
        {
            action = Some(RowAction::ToggleOwnedOnGog(g.steam_appid, g.owned_on_gog));
        }

        if g.match_status == MatchStatus::NeedsReview {
            if row_action_button(
                &mut cell,
                theme,
                icons::X,
                "Reject match (mark Unavailable)",
                ActionTone::Reject,
                hover_t,
            )
            .clicked()
            {
                action = Some(RowAction::MatchOverride(
                    g.steam_appid,
                    Some(MatchStatus::Unavailable),
                ));
            }
            if row_action_button(
                &mut cell,
                theme,
                icons::CHECK,
                "Confirm GOG match",
                ActionTone::Confirm,
                hover_t,
            )
            .clicked()
            {
                action = Some(RowAction::MatchOverride(
                    g.steam_appid,
                    Some(MatchStatus::Exact),
                ));
            }
        }
    }

    if action.is_none() && row_resp.clicked() {
        action = Some(RowAction::EditGame(Box::new(g.clone())));
    }

    action
}

fn render_price_cell(
    ui: &mut Ui,
    theme: &ComputedTheme,
    g: &GameRecord,
    active_tab: FilterTab,
    rect: Rect,
) {
    let p = &theme.palette;
    let has_gog = g.gog_coming_soon || g.gog_final_price.is_some();
    let mixed_price_tab = matches!(
        active_tab,
        FilterTab::All | FilterTab::ToBuy | FilterTab::GogWishlist | FilterTab::NeedsReview
    );
    let steam_only_tab = matches!(active_tab, FilterTab::NonGogOwned | FilterTab::NonGogWishlist);
    let allow_steam_here = g.should_show_steam_price() && (steam_only_tab || mixed_price_tab);
    let has_steam = allow_steam_here && (g.steam_is_free || g.steam_final_price.is_some());

    const LINE_H: f32 = 22.0;
    const LINE_GAP: f32 = 4.0;

    if steam_only_tab {
        let top = rect.center().y - LINE_H * 0.5;
        let line_rect = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LINE_H));
        render_steam_price_line(ui, theme, g, line_rect, false);
        return;
    }

    let show_tag = mixed_price_tab;

    if has_gog && has_steam {
        let total_h = LINE_H * 2.0 + LINE_GAP;
        let top = rect.center().y - total_h * 0.5;
        let gog_rect = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LINE_H));
        let stm_rect = Rect::from_min_size(
            pos2(rect.left(), top + LINE_H + LINE_GAP),
            vec2(rect.width(), LINE_H),
        );
        render_gog_price_line(ui, theme, g, gog_rect, show_tag);
        render_steam_price_line(ui, theme, g, stm_rect, show_tag);
        return;
    }

    let top = rect.center().y - LINE_H * 0.5;
    let line_rect = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LINE_H));
    if has_steam {
        render_steam_price_line(ui, theme, g, line_rect, show_tag);
    } else if has_gog {
        render_gog_price_line(ui, theme, g, line_rect, show_tag);
    } else {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(line_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(line_rect);
        cell.label(RichText::new("—").color(p.text_muted));
    }
}

struct PriceLineSlots {
    tag_rect: Option<Rect>,
    price_rect: Rect,
    strike_rect: Option<Rect>,
    badge_rect: Rect,
}

fn compute_price_line_slots(line_rect: Rect, show_tag: bool) -> PriceLineSlots {
    const GAP: f32 = 6.0;
    const TAG_W: f32 = 30.0;
    const BADGE_W: f32 = 52.0;
    const STRIKE_W: f32 = 48.0;

    let mut x = line_rect.left();
    let tag_rect = if show_tag {
        let r = Rect::from_min_size(pos2(x, line_rect.top()), vec2(TAG_W, line_rect.height()));
        x += TAG_W + GAP;
        Some(r)
    } else {
        None
    };

    let avail_after_tag = (line_rect.right() - x).max(80.0);
    let show_strike = avail_after_tag >= 56.0 + GAP + STRIKE_W + GAP + BADGE_W;
    let price_w = if show_strike {
        56.0
    } else {
        (avail_after_tag - BADGE_W - GAP).clamp(46.0, 62.0)
    };

    let price_rect = Rect::from_min_size(pos2(x, line_rect.top()), vec2(price_w, line_rect.height()));
    x += price_w + GAP;

    let strike_rect = if show_strike {
        let r = Rect::from_min_size(pos2(x, line_rect.top()), vec2(STRIKE_W, line_rect.height()));
        x += STRIKE_W + GAP;
        Some(r)
    } else {
        None
    };

    let badge_rect = Rect::from_min_size(pos2(x, line_rect.top()), vec2(BADGE_W, line_rect.height()));

    PriceLineSlots {
        tag_rect,
        price_rect,
        strike_rect,
        badge_rect,
    }
}

fn render_gog_price_line(
    ui: &mut Ui,
    theme: &ComputedTheme,
    g: &GameRecord,
    line_rect: Rect,
    show_tag: bool,
) {
    let p = &theme.palette;
    let slots = compute_price_line_slots(line_rect, show_tag);

    if let Some(tr) = slots.tag_rect {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(tr)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(tr);
        cell.label(
            RichText::new("GOG")
                .font(font_semibold(10.0))
                .color(p.violet_text),
        );
    }

    if g.gog_coming_soon {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(slots.price_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(slots.price_rect);
        cell.label(
            RichText::new("TBA")
                .font(font_mono_medium(12.0))
                .color(p.violet_text),
        );
        return;
    }

    if let Some(final_p) = g.gog_final_price {
        {
            let mut cell = ui.new_child(
                UiBuilder::new()
                    .max_rect(slots.price_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            cell.shrink_clip_rect(slots.price_rect);
            cell.label(
                RichText::new(format_price(final_p, g.gog_currency.as_deref()))
                    .font(font_mono_medium(12.0))
                    .color(p.text_primary),
            );
        }
        if let Some(sr) = slots.strike_rect {
            if let Some(base_p) = g.gog_base_price {
                if base_p > final_p {
                    let mut cell = ui.new_child(
                        UiBuilder::new()
                            .max_rect(sr)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    cell.shrink_clip_rect(sr);
                    cell.label(
                        RichText::new(format_price(base_p, g.gog_currency.as_deref()))
                            .monospace()
                            .size(10.5)
                            .strikethrough()
                            .color(p.text_muted),
                    );
                }
            }
        }
        if let Some(disc) = g.gog_discount_percent {
            if disc > 0 {
                let mut cell = ui.new_child(
                    UiBuilder::new()
                        .max_rect(slots.badge_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                cell.shrink_clip_rect(slots.badge_rect);
                badge_fixed(
                    &mut cell,
                    &format!("-{}%", disc),
                    slots.badge_rect.width(),
                    p.magenta_bg,
                    p.magenta_text,
                    None,
                );
            }
        }
    } else {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(slots.price_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(slots.price_rect);
        cell.label(RichText::new("—").color(p.text_muted));
    }
}

fn render_steam_price_line(
    ui: &mut Ui,
    theme: &ComputedTheme,
    g: &GameRecord,
    line_rect: Rect,
    show_tag: bool,
) {
    let p = &theme.palette;
    let slots = compute_price_line_slots(line_rect, show_tag);

    if let Some(tr) = slots.tag_rect {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(tr)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(tr);
        cell.label(
            RichText::new("STM")
                .font(font_semibold(10.0))
                .color(p.steam_text),
        );
    }

    if g.steam_is_free {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(slots.price_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(slots.price_rect);
        badge(&mut cell, "Free", p.emerald_bg, p.emerald_text, None);
        return;
    }

    if let Some(final_p) = g.steam_final_price {
        {
            let mut cell = ui.new_child(
                UiBuilder::new()
                    .max_rect(slots.price_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            cell.shrink_clip_rect(slots.price_rect);
            let price_resp = cell.label(
                RichText::new(format_price(final_p, g.steam_currency.as_deref()))
                    .font(font_mono_medium(12.0))
                    .color(p.text_primary),
            );
            if let Some(end_ts) = g.steam_discount_end_at {
                if g.steam_discount_percent.unwrap_or(0) > 0 {
                    if let Some(dt) = chrono::DateTime::from_timestamp(end_ts, 0) {
                        price_resp.on_hover_text(format!(
                            "Steam sale ends {}",
                            dt.format("%b %d, %Y %H:%M UTC")
                        ));
                    }
                }
            }
        }
        if let Some(sr) = slots.strike_rect {
            if let Some(base_p) = g.steam_base_price {
                if base_p > final_p {
                    let mut cell = ui.new_child(
                        UiBuilder::new()
                            .max_rect(sr)
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    cell.shrink_clip_rect(sr);
                    cell.label(
                        RichText::new(format_price(base_p, g.steam_currency.as_deref()))
                            .monospace()
                            .size(10.5)
                            .strikethrough()
                            .color(p.text_muted),
                    );
                }
            }
        }
        if let Some(disc) = g.steam_discount_percent {
            if disc > 0 {
                let mut cell = ui.new_child(
                    UiBuilder::new()
                        .max_rect(slots.badge_rect)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                cell.shrink_clip_rect(slots.badge_rect);
                badge_fixed(
                    &mut cell,
                    &format!("-{}%", disc),
                    slots.badge_rect.width(),
                    p.steam_bg,
                    p.steam_text,
                    None,
                );
            }
        }
    } else {
        let mut cell = ui.new_child(
            UiBuilder::new()
                .max_rect(slots.price_rect)
                .layout(Layout::left_to_right(Align::Center)),
        );
        cell.shrink_clip_rect(slots.price_rect);
        cell.label(RichText::new("—").color(p.text_muted));
    }
}
