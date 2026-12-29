use crate::app::MemoizedStats;
use crate::theme::{font_mono_medium, font_semibold, ComputedTheme};
use crate::ui::widgets::{card_frame, legend_dot, mini_action_pill, radial_ring_gauge};
use egui::{RichText, Ui};

pub enum BentoAction {
    FilterOnSale,
    FilterNotOnGogWishlist,
}

pub fn render_bento(
    ui: &mut Ui,
    theme: &ComputedTheme,
    stats: &MemoizedStats,
) -> Option<BentoAction> {
    let mut action: Option<BentoAction> = None;
    let avail = ui.available_width();
    let cols = if avail < 1120.0 { 2 } else { 4 };
    let gap = 12.0;

    if cols == 4 {
        let total_w = avail - gap * 3.0;
        let weights = [1.22_f32, 1.14, 1.22, 1.0];
        let wsum: f32 = weights.iter().sum();
        let widths = weights.map(|w| (total_w * w / wsum).max(160.0));

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            render_card_migration(ui, theme, stats, widths[0]);
            render_card_coverage(ui, theme, stats, widths[1]);
            if let Some(a) = render_card_budget(ui, theme, stats, widths[2]) {
                action = Some(a);
            }
            render_card_totals(ui, theme, stats, widths[3]);
        });
    } else {
        let card_w = ((avail - gap) * 0.5).max(180.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = gap;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                render_card_migration(ui, theme, stats, card_w);
                render_card_coverage(ui, theme, stats, card_w);
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if let Some(a) = render_card_budget(ui, theme, stats, card_w) {
                    action = Some(a);
                }
                render_card_totals(ui, theme, stats, card_w);
            });
        });
    }

    action
}

const CARD_HEIGHT: f32 = 126.0;

fn render_card_migration(ui: &mut Ui, theme: &ComputedTheme, stats: &MemoizedStats, width: f32) {
    let p = &theme.palette;
    card_frame(theme).show(ui, |ui| {
        let inner_w = (width - 32.0).max(140.0);
        ui.set_min_size(egui::vec2(inner_w, CARD_HEIGHT - 32.0));
        ui.set_max_size(egui::vec2(inner_w, CARD_HEIGHT - 32.0));
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            radial_ring_gauge(ui, theme, "migration", stats.migration_pct, p.cyan, p.violet, "Owned");
            let legend_w = (inner_w - 82.0 - 14.0).clamp(110.0, 200.0);
            ui.allocate_ui_with_layout(
                egui::vec2(legend_w, CARD_HEIGHT - 32.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("MIGRATION PROGRESS")
                            .font(font_semibold(10.0))
                            .color(p.text_muted),
                    );
                    ui.add_space(2.0);
                    legend_row(ui, theme, p.cyan, "Owned on GOG", &stats.migrated_str, None);
                    legend_row(
                        ui,
                        theme,
                        p.magenta,
                        "Left to Buy",
                        &stats.left_to_buy_str,
                        None,
                    );
                },
            );
        });
    });
}

fn render_card_coverage(ui: &mut Ui, theme: &ComputedTheme, stats: &MemoizedStats, width: f32) {
    let p = &theme.palette;
    card_frame(theme).show(ui, |ui| {
        let inner_w = (width - 32.0).max(140.0);
        ui.set_min_size(egui::vec2(inner_w, CARD_HEIGHT - 32.0));
        ui.set_max_size(egui::vec2(inner_w, CARD_HEIGHT - 32.0));
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 14.0;
            radial_ring_gauge(
                ui,
                theme,
                "coverage",
                stats.gog_coverage_pct,
                p.magenta,
                p.cyan,
                "On GOG",
            );
            let legend_w = (inner_w - 82.0 - 14.0).clamp(110.0, 200.0);
            ui.allocate_ui_with_layout(
                egui::vec2(legend_w, CARD_HEIGHT - 32.0),
                egui::Layout::top_down(egui::Align::LEFT),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("GOG COVERAGE")
                            .font(font_semibold(10.0))
                            .color(p.text_muted),
                    );
                    ui.add_space(2.0);
                    legend_row(
                        ui,
                        theme,
                        p.emerald,
                        "GOG Available",
                        &stats.active_gog_pool_str,
                        None,
                    );
                    legend_row(
                        ui,
                        theme,
                        p.text_muted,
                        "Steam-Only",
                        &stats.non_gog_str,
                        None,
                    );
                },
            );
        });
    });
}

fn render_card_budget(
    ui: &mut Ui,
    theme: &ComputedTheme,
    stats: &MemoizedStats,
    width: f32,
) -> Option<BentoAction> {
    let p = &theme.palette;
    let mut action = None;
    card_frame(theme).show(ui, |ui| {
        ui.set_min_size(egui::vec2(width - 32.0, CARD_HEIGHT - 32.0));
        ui.set_max_size(egui::vec2(width - 32.0, CARD_HEIGHT - 32.0));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(
                RichText::new("EST. GOG PURCHASE COST")
                    .font(font_semibold(10.0))
                    .color(p.text_muted),
            );
            ui.label(
                RichText::new(&stats.budget_price_str)
                    .font(font_mono_medium(21.0))
                    .color(p.text_primary),
            );
            ui.label(RichText::new(&stats.budget_meta_str).size(11.0).color(p.text_secondary));

            if stats.on_sale_count > 0 || stats.not_on_gog_wl_count > 0 {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if stats.on_sale_count > 0
                        && mini_action_pill(ui, theme, &stats.on_sale_pill_str, true).clicked()
                    {
                        action = Some(BentoAction::FilterOnSale);
                    }
                    if stats.not_on_gog_wl_count > 0
                        && mini_action_pill(ui, theme, &stats.not_on_wl_pill_str, false).clicked()
                    {
                        action = Some(BentoAction::FilterNotOnGogWishlist);
                    }
                });
            }
        });
    });
    action
}

fn render_card_totals(ui: &mut Ui, theme: &ComputedTheme, stats: &MemoizedStats, width: f32) {
    let p = &theme.palette;
    card_frame(theme).show(ui, |ui| {
        ui.set_min_size(egui::vec2(width - 32.0, CARD_HEIGHT - 32.0));
        ui.set_max_size(egui::vec2(width - 32.0, CARD_HEIGHT - 32.0));
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.label(
                RichText::new("TOTAL INDEXED")
                    .font(font_semibold(10.0))
                    .color(p.text_muted),
            );
            ui.label(
                RichText::new(&stats.total_all_str)
                    .font(font_mono_medium(21.0))
                    .color(p.text_primary),
            );
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Steam Owned / WL").size(11.0).color(p.text_secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(&stats.steam_owned_wl_str)
                            .font(font_mono_medium(11.0))
                            .color(p.text_primary),
                    );
                });
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("GOG Owned Total").size(11.0).color(p.text_secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(&stats.owned_on_gog_total_str)
                            .font(font_mono_medium(11.0))
                            .color(p.violet_text),
                    );
                });
            });
        });
    });
}

fn legend_row(
    ui: &mut Ui,
    theme: &ComputedTheme,
    dot_color: egui::Color32,
    label: &str,
    value: &str,
    value_color: Option<egui::Color32>,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        legend_dot(ui, dot_color);
        ui.label(
            RichText::new(label)
                .size(11.5)
                .color(theme.palette.text_secondary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(
                RichText::new(value)
                    .font(font_mono_medium(11.5))
                    .color(value_color.unwrap_or(theme.palette.text_primary)),
            );
        });
    });
}
