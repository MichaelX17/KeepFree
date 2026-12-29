use crate::app::{FilterTab, MemoizedStats};
use crate::theme::{font_mono_medium, font_semibold, ComputedTheme};
use crate::ui::widgets::{inset_frame, linear_progress_bar, nav_sidebar_item, section_label};
use egui::{vec2, CornerRadius, RichText, ScrollArea, TextureHandle, Ui};
use egui_phosphor::regular as icons;

pub fn render_sidebar(
    ui: &mut Ui,
    theme: &ComputedTheme,
    logo: Option<&TextureHandle>,
    active_tab: &mut FilterTab,
    stats: &MemoizedStats,
) {
    let p = &theme.palette;

    ui.vertical(|ui| {
        ui.set_min_height(ui.available_height());

        // Brand header (separated by soft whitespace rather than a hard divider)
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            if let Some(tex) = logo {
                let img = egui::Image::new(tex)
                    .fit_to_exact_size(vec2(34.0, 34.0))
                    .corner_radius(CornerRadius::same(9));
                ui.add(img);
            } else {
                let (rect, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(9), p.cyan);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                ui.label(
                    RichText::new("KeepFree")
                        .font(font_semibold(15.0))
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new("Steam → GOG DRM-Free")
                        .size(11.0)
                        .color(p.text_muted),
                );
            });
        });

        ui.add_space(16.0);

        // Reserve space at bottom for the DRM-Free Goal card
        let footer_reserve = 104.0;
        let nav_height = (ui.available_height() - footer_reserve).max(120.0);

        ScrollArea::vertical()
            .id_salt("sidebar_nav_scroll")
            .max_height(nav_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;

                    section_label(ui, theme, "Migration");
                    ui.add_space(2.0);
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::SHOPPING_BAG,
                        "To Buy on GOG",
                        stats.tab_counts.to_buy,
                        *active_tab == FilterTab::ToBuy,
                        None,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::ToBuy;
                    }
                    let review_accent = (stats.tab_counts.needs_review > 0)
                        .then_some((p.amber_bg, p.amber_text));
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::WARNING,
                        "Needs Review",
                        stats.tab_counts.needs_review,
                        *active_tab == FilterTab::NeedsReview,
                        review_accent,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::NeedsReview;
                    }
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::PROHIBIT,
                        "Skipped",
                        stats.tab_counts.skipped,
                        *active_tab == FilterTab::Skipped,
                        None,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::Skipped;
                    }

                    ui.add_space(12.0);
                    section_label(ui, theme, "Steam Library");
                    ui.add_space(2.0);
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::STACK,
                        "All Games",
                        stats.tab_counts.all,
                        *active_tab == FilterTab::All,
                        None,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::All;
                    }
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::CHECK_CIRCLE,
                        "GOG — Owned",
                        stats.tab_counts.gog_owned,
                        *active_tab == FilterTab::GogOwned,
                        None,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::GogOwned;
                    }
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::HEART,
                        "GOG — Wishlist",
                        stats.tab_counts.gog_wishlist,
                        *active_tab == FilterTab::GogWishlist,
                        None,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::GogWishlist;
                    }
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::SHIELD_SLASH,
                        "Steam-Only Owned",
                        stats.tab_counts.non_gog_owned,
                        *active_tab == FilterTab::NonGogOwned,
                        None,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::NonGogOwned;
                    }
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::SHIELD_SLASH,
                        "Steam-Only WL",
                        stats.tab_counts.non_gog_wishlist,
                        *active_tab == FilterTab::NonGogWishlist,
                        None,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::NonGogWishlist;
                    }

                    ui.add_space(12.0);
                    section_label(ui, theme, "GOG Account");
                    ui.add_space(2.0);
                    let purple = Some((p.violet_bg, p.violet_text));
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::GAME_CONTROLLER,
                        "Owned on GOG",
                        stats.tab_counts.owned_on_gog,
                        *active_tab == FilterTab::OwnedOnGog,
                        purple,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::OwnedOnGog;
                    }
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::SPARKLE,
                        "GOG.com Wishlist",
                        stats.tab_counts.gog_user_wishlist,
                        *active_tab == FilterTab::GogUserWishlist,
                        purple,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::GogUserWishlist;
                    }

                    ui.add_space(12.0);
                    section_label(ui, theme, "Achievements");
                    ui.add_space(2.0);
                    let steam_accent = Some((p.steam_bg, p.steam_text));
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::TROPHY,
                        "Steam Achievements",
                        stats.owned_steam_count,
                        *active_tab == FilterTab::SteamAchievements,
                        steam_accent,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::SteamAchievements;
                    }
                    if nav_sidebar_item(
                        ui,
                        theme,
                        icons::TROPHY,
                        "GOG Achievements",
                        stats.owned_on_gog_total,
                        *active_tab == FilterTab::GogAchievements,
                        purple,
                    )
                    .clicked()
                    {
                        *active_tab = FilterTab::GogAchievements;
                    }
                });

            ui.add_space(10.0);

            // Bottom DRM-Free Goal widget
            inset_frame(theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("DRM-Free Goal")
                            .font(font_semibold(11.5))
                            .color(p.text_primary),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(&stats.migration_pct_str)
                                .font(font_mono_medium(11.5))
                                .color(p.cyan_text),
                        );
                    });
                });
                ui.add_space(6.0);
                let frac = if stats.active_gog_pool_len > 0 {
                    let raw = stats.migrated as f32 / stats.active_gog_pool_len as f32;
                    if stats.migrated > 0 {
                        raw.max(0.03)
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                linear_progress_bar(ui, theme, "sidebar_goal", frac, p.violet, p.cyan, 6.0);
                ui.add_space(6.0);
                ui.label(
                    RichText::new(&stats.sidebar_goal_sub_str)
                        .size(11.0)
                        .color(p.text_muted),
                );
            });
        });
}
