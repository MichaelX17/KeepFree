use crate::theme::{font_medium, ComputedTheme};
use crate::ui::widgets::{
    circle_icon_button, dropdown_menu_item, dropdown_section_header, gradient_pill_button,
    lerp_color, pill_button,
};
use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use egui_phosphor::regular as icons;
use keepfree_core::models::ExportFormat;
use std::sync::OnceLock;

fn static_export_label() -> &'static str {
    static LABEL: OnceLock<String> = OnceLock::new();
    LABEL.get_or_init(|| format!("{} Export {}", icons::DOWNLOAD_SIMPLE, icons::CARET_DOWN))
}

fn static_paste_label() -> &'static str {
    static LABEL: OnceLock<String> = OnceLock::new();
    LABEL.get_or_init(|| format!("{} Paste", icons::CLIPBOARD_TEXT))
}

fn static_refresh_label() -> &'static str {
    static LABEL: OnceLock<String> = OnceLock::new();
    LABEL.get_or_init(|| format!("{} Refresh Deals", icons::LIGHTNING))
}

fn static_sync_label(syncing: bool) -> &'static str {
    static SYNC: OnceLock<String> = OnceLock::new();
    static SYNCING: OnceLock<String> = OnceLock::new();
    if syncing {
        SYNCING.get_or_init(|| format!("{} Syncing...", icons::ARROWS_CLOCKWISE))
    } else {
        SYNC.get_or_init(|| format!("{} Sync Library", icons::ARROWS_CLOCKWISE))
    }
}

pub enum TopBarAction {
    Sync,
    RefreshDeals,
    OpenPaste,
    ExportDialog(ExportFormat),
    ExportDesktop(ExportFormat),
    OpenTheme,
    OpenSettings,
}

pub fn render_topbar(
    ui: &mut Ui,
    theme: &ComputedTheme,
    search_query: &mut String,
    search_hint: &str,
    syncing: bool,
    has_games: bool,
    focus_search: bool,
) -> Option<TopBarAction> {
    let p = &theme.palette;
    let mut action: Option<TopBarAction> = None;
    let avail_w = ui.available_width();
    let compact = avail_w < 860.0;

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        // Soft recessed search input with animated focus ring & Ctrl+F keycap
        let search_id = ui.make_persistent_id("topbar_search_input");
        let is_focused = ui.memory(|m| m.has_focus(search_id));
        let focus_t = ui
            .ctx()
            .animate_bool_with_time(search_id.with("ring"), is_focused, 0.14);
        let search_stroke = Stroke::new(
            if focus_t > 0.05 { 1.25_f32 } else { 1.0_f32 },
            lerp_color(p.border, p.border_cyan, focus_t),
        );
        Frame::new()
            .fill(p.bg_input)
            .stroke(search_stroke)
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(10, 5))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new(icons::MAGNIFYING_GLASS)
                            .size(14.0)
                            .color(lerp_color(p.text_muted, p.cyan_text, focus_t)),
                    );
                    let reserve = if compact { 340.0 } else { 540.0 };
                    let search_w = (avail_w - reserve).clamp(170.0, 380.0);
                    let te = ui.add(
                        egui::TextEdit::singleline(search_query)
                            .id(search_id)
                            .frame(false)
                            .desired_width(search_w)
                            .hint_text(
                                RichText::new(search_hint)
                                    .color(p.text_muted),
                            ),
                    );
                    if focus_search {
                        te.request_focus();
                    }
                    if !search_query.is_empty() {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(icons::X)
                                        .size(12.5)
                                        .color(p.text_muted),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Clear search")
                            .clicked()
                        {
                            search_query.clear();
                        }
                    } else if !is_focused {
                        Frame::new()
                            .fill(p.bg_badge_neutral)
                            .stroke(Stroke::new(1.0_f32, p.border_subtle))
                            .corner_radius(CornerRadius::same(5))
                            .inner_margin(Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Ctrl+F")
                                        .font(font_medium(10.0))
                                        .color(p.text_secondary),
                                );
                            });
                    }
                });
            });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;

            if circle_icon_button(ui, theme, icons::GEAR, "Settings & Data Sources (Ctrl+,)")
                .clicked()
            {
                action = Some(TopBarAction::OpenSettings);
            }

            if circle_icon_button(
                ui,
                theme,
                icons::PALETTE,
                "Appearance & Themes (Dark / Light / Custom)",
            )
            .clicked()
            {
                action = Some(TopBarAction::OpenTheme);
            }

            // Export popup menu
            let export_id = ui.make_persistent_id("export_menu_popup");
            let export_btn = pill_button(ui, theme, static_export_label(), has_games);
            if export_btn.clicked() {
                ui.memory_mut(|m| m.toggle_popup(export_id));
            }
            egui::popup_below_widget(
                ui,
                export_id,
                &export_btn,
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_min_width(205.0);
                    ui.spacing_mut().item_spacing.y = 2.0;

                    dropdown_section_header(ui, theme, "Save As Dialog");
                    if dropdown_menu_item(
                        ui,
                        theme,
                        Some(icons::FILE_TEXT),
                        "Export Report (.txt)",
                        false,
                    )
                    .clicked()
                    {
                        action = Some(TopBarAction::ExportDialog(ExportFormat::Txt));
                    }
                    if dropdown_menu_item(
                        ui,
                        theme,
                        Some(icons::FILE_CSV),
                        "Export Table (.csv)",
                        false,
                    )
                    .clicked()
                    {
                        action = Some(TopBarAction::ExportDialog(ExportFormat::Csv));
                    }
                    if dropdown_menu_item(
                        ui,
                        theme,
                        Some(icons::FILE_CODE),
                        "Export Data (.json)",
                        false,
                    )
                    .clicked()
                    {
                        action = Some(TopBarAction::ExportDialog(ExportFormat::Json));
                    }

                    ui.add_space(4.0);
                    ui.separator();
                    dropdown_section_header(ui, theme, "One-Click to Desktop");
                    if dropdown_menu_item(
                        ui,
                        theme,
                        Some(icons::FILE_TEXT),
                        "Quick Desktop .txt",
                        false,
                    )
                    .clicked()
                    {
                        action = Some(TopBarAction::ExportDesktop(ExportFormat::Txt));
                    }
                    if dropdown_menu_item(
                        ui,
                        theme,
                        Some(icons::FILE_CSV),
                        "Quick Desktop .csv",
                        false,
                    )
                    .clicked()
                    {
                        action = Some(TopBarAction::ExportDesktop(ExportFormat::Csv));
                    }
                    if dropdown_menu_item(
                        ui,
                        theme,
                        Some(icons::FILE_CODE),
                        "Quick Desktop .json",
                        false,
                    )
                    .clicked()
                    {
                        action = Some(TopBarAction::ExportDesktop(ExportFormat::Json));
                    }
                    ui.add_space(2.0);
                },
            );

            if compact {
                // Overflow menu for secondary actions at narrow widths
                let more_id = ui.make_persistent_id("topbar_more_menu");
                let more_btn = circle_icon_button(ui, theme, icons::DOTS_THREE, "More Actions");
                if more_btn.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(more_id));
                }
                egui::popup_below_widget(
                    ui,
                    more_id,
                    &more_btn,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(180.0);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        if !syncing
                            && has_games
                            && dropdown_menu_item(
                                ui,
                                theme,
                                Some(icons::LIGHTNING),
                                "Refresh Deals",
                                false,
                            )
                            .clicked()
                        {
                            action = Some(TopBarAction::RefreshDeals);
                        }
                        if !syncing
                            && dropdown_menu_item(
                                ui,
                                theme,
                                Some(icons::CLIPBOARD_TEXT),
                                "Paste Steam Library",
                                false,
                            )
                            .clicked()
                        {
                            action = Some(TopBarAction::OpenPaste);
                        }
                    },
                );
            } else {
                if pill_button(ui, theme, static_paste_label(), !syncing).clicked() {
                    action = Some(TopBarAction::OpenPaste);
                }

                if pill_button(ui, theme, static_refresh_label(), !syncing && has_games)
                    .on_hover_text("Fast price & discount refresh for unowned To-Buy games")
                    .clicked()
                {
                    action = Some(TopBarAction::RefreshDeals);
                }
            }

            if gradient_pill_button(ui, theme, static_sync_label(syncing), !syncing)
                .on_hover_text("Sync Steam & GOG libraries (Ctrl+R)")
                .clicked()
            {
                action = Some(TopBarAction::Sync);
            }
        });
    });

    action
}
