use crate::theme::color_math::{normalize_hex, parse_hex, rgb_to_hex, Rgb};
use crate::theme::{
    font_semibold, ComputedTheme, ThemeCategory, ThemeMode, ThemePreset, ThemeState,
    DEFAULT_CUSTOM_THEME, THEME_PRESETS,
};
use crate::ui::modals::modal_shell;
use crate::ui::widgets::{
    badge, gradient_pill_button, lerp_color, mini_action_pill, pill_button, toggle_switch,
};
use egui::{vec2, CornerRadius, Frame, Margin, RichText, Sense, Stroke, StrokeKind, Ui};
use egui_phosphor::regular as icons;

/// Returns `true` if `theme_state` changed and needs recomputing/persisting.
pub fn render_theme_modal(
    ctx: &egui::Context,
    theme: &ComputedTheme,
    open: &mut bool,
    theme_state: &mut ThemeState,
    snapshot: &mut Option<ThemeState>,
) -> bool {
    if !*open {
        return false;
    }

    if snapshot.is_none() {
        *snapshot = Some(theme_state.clone());
    }

    let p = &theme.palette;
    let can_revert = snapshot.as_ref().is_some_and(|s| s != theme_state);
    let mut ctx_bundle = (theme_state, false, false, false);

    let closed_by_shell = modal_shell(
        ctx,
        theme,
        "theme_modal",
        icons::PALETTE,
        "Appearance & Themes",
        720.0,
        true,
        &mut ctx_bundle,
        |ui, (theme_state, changed, _, _)| {
            let body_w = ui.available_width();
            ui.spacing_mut().item_spacing.y = 8.0;

            // 1. Display Preference: Card & Button Strokes
            Frame::new()
                .fill(p.bg_inset)
                .stroke(theme.stroke(p.border))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    let row_w = (body_w - 28.0).max(180.0);
                    ui.set_min_width(row_w);
                    ui.set_max_width(row_w);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((row_w - 54.0).max(120.0));
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new("Card & Button Strokes")
                                    .size(13.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            ui.label(
                                RichText::new(
                                    "Show or hide 1px outline borders on cards, panels, pills, and buttons",
                                )
                                .size(11.5)
                                .color(p.text_muted),
                            );
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if toggle_switch(ui, theme, &mut theme_state.show_strokes).changed() {
                                *changed = true;
                            }
                        });
                    });
                });

            ui.add_space(8.0);

            // 2. Dark Themes
            section_heading(ui, theme, icons::MOON, "DARK THEMES");
            if render_preset_grid(ui, theme, theme_state, ThemeCategory::Dark, body_w) {
                *changed = true;
            }

            ui.add_space(8.0);

            // 3. Light Themes
            section_heading(ui, theme, icons::SUN, "LIGHT THEMES");
            if render_preset_grid(ui, theme, theme_state, ThemeCategory::Light, body_w) {
                *changed = true;
            }

            ui.add_space(8.0);

            // 4. Custom Theme Builder
            let is_custom = theme_state.active_theme_id == "custom";
            egui::CollapsingHeader::new(
                RichText::new("Custom Theme Builder")
                    .size(13.0)
                    .strong()
                    .color(p.text_primary),
            )
            .id_salt("custom_theme_builder")
            .default_open(is_custom)
            .show(ui, |ui| {
                ui.add_space(4.0);
                let builder_w = ui.available_width();
                let panel_border = if is_custom {
                    Stroke::new(1.5_f32, p.cyan)
                } else {
                    theme.card_stroke()
                };

                Frame::new()
                    .fill(p.bg_inset)
                    .stroke(panel_border)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(14))
                    .show(ui, |ui| {
                        let inner_w = (builder_w - 28.0).max(180.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 12.0;

                        // Toolbar: Seed Presets & Reset
                        render_builder_toolbar(ui, theme, theme_state, changed, inner_w);

                        // Responsive 2x2 (or 1x4 on narrow widths) Color Pickers
                        render_color_grid(ui, theme, theme_state, changed, inner_w);

                        // Optional Custom Text Color when Auto-Contrast is off
                        if !theme_state.custom.auto_text {
                            let single_w = if inner_w >= 440.0 {
                                (inner_w - 10.0) * 0.5
                            } else {
                                inner_w
                            };
                            if color_field_card(
                                ui,
                                theme,
                                single_w,
                                "Custom Primary Text",
                                &mut theme_state.custom.custom_text,
                                DEFAULT_CUSTOM_THEME.custom_text,
                            ) {
                                theme_state.active_theme_id = "custom".to_string();
                                *changed = true;
                            }
                        }

                        ui.separator();

                        // Auto-Contrast Guard toggle (consistent right-aligned switch)
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((inner_w - 54.0).max(120.0));
                                ui.spacing_mut().item_spacing.y = 2.0;
                                ui.label(
                                    RichText::new("Auto-Contrast Guard")
                                        .size(12.5)
                                        .strong()
                                        .color(p.text_primary),
                                );
                                ui.label(
                                    RichText::new(
                                        "Automatically picks readable text, borders, inputs & badges",
                                    )
                                    .size(11.5)
                                    .color(p.text_muted),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if toggle_switch(ui, theme, &mut theme_state.custom.auto_text)
                                        .changed()
                                    {
                                        theme_state.active_theme_id = "custom".to_string();
                                        *changed = true;
                                    }
                                },
                            );
                        });

                        // Live WCAG Contrast Health Check
                        render_contrast_bar(ui, theme, theme_state, changed, inner_w);

                        // Live Component Preview
                        render_live_preview(ui, theme, theme_state, changed, is_custom, inner_w);
                    });
            });
        },
        |ui, (theme_state, _, done_clicked, revert_clicked)| {
            let footer_w = ui.available_width();
            let active_name = active_theme_label(&theme_state.active_theme_id);
            ui.horizontal(|ui| {
                if footer_w >= 340.0 {
                    ui.label(
                        RichText::new(format!("Active: {}", active_name))
                            .size(11.5)
                            .color(p.text_muted),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if gradient_pill_button(ui, theme, "Done", true).clicked() {
                        *done_clicked = true;
                    }
                    if pill_button(ui, theme, "Revert", can_revert).clicked() {
                        *revert_clicked = true;
                    }
                });
            });
        },
    );

    let (theme_state, mut changed, done_clicked, revert_clicked) = ctx_bundle;
    if revert_clicked {
        if let Some(orig) = snapshot.take() {
            *theme_state = orig;
            changed = true;
        }
        *open = false;
    } else if closed_by_shell || done_clicked {
        *snapshot = None;
        *open = false;
    }

    changed
}

fn active_theme_label(id: &str) -> &'static str {
    if id == "custom" {
        return "Custom Theme";
    }
    THEME_PRESETS
        .iter()
        .find(|p| p.id == id)
        .map(|p| p.name)
        .unwrap_or("Custom Theme")
}

fn section_heading(ui: &mut Ui, theme: &ComputedTheme, icon: &str, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(icon).size(11.5).color(theme.palette.text_muted));
        ui.label(
            RichText::new(title)
                .size(11.0)
                .strong()
                .color(theme.palette.text_muted),
        );
    });
}

fn render_preset_grid(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut ThemeState,
    category: ThemeCategory,
    avail_w: f32,
) -> bool {
    let presets: Vec<&ThemePreset> = THEME_PRESETS
        .iter()
        .filter(|p| p.category == category)
        .collect();
    if presets.is_empty() {
        return false;
    }

    let gap = 10.0;
    let cols = match presets.len() {
        4 => {
            if avail_w >= 420.0 {
                2
            } else {
                1
            }
        }
        3 => {
            if avail_w >= 560.0 {
                3
            } else if avail_w >= 380.0 {
                2
            } else {
                1
            }
        }
        _ => ((avail_w / 210.0).floor() as usize).clamp(1, 3),
    };

    let card_w = ((avail_w - gap * (cols - 1) as f32) / cols as f32).max(140.0);
    let card_h = if card_w < 230.0 { 104.0 } else { 94.0 };
    let mut changed = false;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = gap;
        for row in presets.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for preset in row {
                    ui.push_id(preset.id, |ui| {
                        if render_preset_card(
                            ui,
                            theme,
                            preset,
                            state.active_theme_id == preset.id,
                            card_w,
                            card_h,
                        ) {
                            state.active_theme_id = preset.id.to_string();
                            changed = true;
                        }
                    });
                }
            });
        }
    });

    changed
}

fn render_preset_card(
    ui: &mut Ui,
    theme: &ComputedTheme,
    preset: &ThemePreset,
    active: bool,
    width: f32,
    height: f32,
) -> bool {
    let p = &theme.palette;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::empty());
    let card_id = ui.make_persistent_id(("preset_card", preset.id));

    // Read previous-frame hover state via pointer hit on full card rect for smooth background paint
    let hovered_now = ui.rect_contains_pointer(rect);
    let hover_t = ui
        .ctx()
        .animate_bool_with_time(card_id.with("hover"), hovered_now, 0.14);

    if ui.is_rect_visible(rect) {
        let fill = lerp_color(p.bg_inset, p.bg_card_hover, hover_t);
        let stroke = if active {
            Stroke::new(2.0_f32, p.cyan)
        } else if theme.show_strokes || hover_t > 0.01 {
            let base = if theme.show_strokes {
                p.border
            } else {
                egui::Color32::TRANSPARENT
            };
            Stroke::new(1.0_f32, lerp_color(base, p.border_strong, hover_t))
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, CornerRadius::same(12), fill, stroke, StrokeKind::Inside);

        let inner = rect.shrink2(vec2(14.0, 12.0));
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        child.spacing_mut().item_spacing.y = 6.0;

        // Top row: Preset name + active indicator
        child.horizontal(|ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(preset.name)
                        .font(font_semibold(13.0))
                        .color(p.text_primary),
                )
                .selectable(false),
            );
            if active {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    badge(ui, icons::CHECK, p.cyan, p.text_on_accent, None);
                });
            }
        });

        // 4 color swatches
        child.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for hex in [
                preset.colors.canvas,
                preset.colors.surface,
                preset.colors.accent,
                preset.colors.accent_secondary,
            ] {
                let col = parse_hex(hex)
                    .unwrap_or(Rgb::new(128, 128, 128))
                    .to_color32();
                let (sr, _) = ui.allocate_exact_size(vec2(20.0, 12.0), Sense::empty());
                ui.painter().rect(
                    sr,
                    CornerRadius::same(4),
                    col,
                    Stroke::new(1.0_f32, p.border),
                    StrokeKind::Inside,
                );
            }
        });

        // Description
        child.add(
            egui::Label::new(
                RichText::new(preset.description)
                    .size(11.0)
                    .color(p.text_muted),
            )
            .wrap()
            .selectable(false),
        );
    }

    // Register click interaction AFTER child content so the entire card (including text & swatches) is clickable
    let resp = ui.interact(rect, card_id, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.clicked()
}

fn render_builder_toolbar(
    ui: &mut Ui,
    theme: &ComputedTheme,
    theme_state: &mut ThemeState,
    changed: &mut bool,
    inner_w: f32,
) {
    let p = &theme.palette;
    let render_pills = |ui: &mut Ui, theme_state: &mut ThemeState, changed: &mut bool| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        if mini_action_pill(ui, theme, "Start from Dark", false).clicked() {
            if let Some(dark_p) = THEME_PRESETS
                .iter()
                .find(|pr| pr.category == ThemeCategory::Dark)
            {
                seed_custom_from(theme_state, dark_p);
                *changed = true;
            }
        }
        if mini_action_pill(ui, theme, "Start from Light", false).clicked() {
            if let Some(light_p) = THEME_PRESETS
                .iter()
                .find(|pr| pr.category == ThemeCategory::Light)
            {
                seed_custom_from(theme_state, light_p);
                *changed = true;
            }
        }
        if mini_action_pill(
            ui,
            theme,
            &format!("{} Reset", icons::ARROW_COUNTER_CLOCKWISE),
            false,
        )
        .clicked()
        {
            theme_state.active_theme_id = "custom".to_string();
            theme_state.custom = DEFAULT_CUSTOM_THEME.to_owned_colors();
            *changed = true;
        }
    };

    if inner_w >= 460.0 {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Seed palette or fine-tune hex colors")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if mini_action_pill(
                    ui,
                    theme,
                    &format!("{} Reset", icons::ARROW_COUNTER_CLOCKWISE),
                    false,
                )
                .clicked()
                {
                    theme_state.active_theme_id = "custom".to_string();
                    theme_state.custom = DEFAULT_CUSTOM_THEME.to_owned_colors();
                    *changed = true;
                }
                if mini_action_pill(ui, theme, "Start from Light", false).clicked() {
                    if let Some(light_p) = THEME_PRESETS
                        .iter()
                        .find(|pr| pr.category == ThemeCategory::Light)
                    {
                        seed_custom_from(theme_state, light_p);
                        *changed = true;
                    }
                }
                if mini_action_pill(ui, theme, "Start from Dark", false).clicked() {
                    if let Some(dark_p) = THEME_PRESETS
                        .iter()
                        .find(|pr| pr.category == ThemeCategory::Dark)
                    {
                        seed_custom_from(theme_state, dark_p);
                        *changed = true;
                    }
                }
            });
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.label(
                RichText::new("Seed palette or fine-tune hex colors")
                    .size(11.5)
                    .color(p.text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                render_pills(ui, theme_state, changed);
            });
        });
    }
}

fn render_color_grid(
    ui: &mut Ui,
    theme: &ComputedTheme,
    theme_state: &mut ThemeState,
    changed: &mut bool,
    inner_w: f32,
) {
    let gap = 10.0;
    let two_cols = inner_w >= 420.0;
    let col_w = if two_cols {
        (inner_w - gap) * 0.5
    } else {
        inner_w
    };

    if two_cols {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = gap;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if color_field_card(
                    ui,
                    theme,
                    col_w,
                    "Canvas Background",
                    &mut theme_state.custom.canvas,
                    DEFAULT_CUSTOM_THEME.canvas,
                ) {
                    theme_state.active_theme_id = "custom".to_string();
                    *changed = true;
                }
                if color_field_card(
                    ui,
                    theme,
                    col_w,
                    "Card / Panel Surface",
                    &mut theme_state.custom.surface,
                    DEFAULT_CUSTOM_THEME.surface,
                ) {
                    theme_state.active_theme_id = "custom".to_string();
                    *changed = true;
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                if color_field_card(
                    ui,
                    theme,
                    col_w,
                    "Primary Accent",
                    &mut theme_state.custom.accent,
                    DEFAULT_CUSTOM_THEME.accent,
                ) {
                    theme_state.active_theme_id = "custom".to_string();
                    *changed = true;
                }
                if color_field_card(
                    ui,
                    theme,
                    col_w,
                    "Secondary Accent",
                    &mut theme_state.custom.accent_secondary,
                    DEFAULT_CUSTOM_THEME.accent_secondary,
                ) {
                    theme_state.active_theme_id = "custom".to_string();
                    *changed = true;
                }
            });
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for (label, value, fallback) in [
                (
                    "Canvas Background",
                    &mut theme_state.custom.canvas,
                    DEFAULT_CUSTOM_THEME.canvas,
                ),
                (
                    "Card / Panel Surface",
                    &mut theme_state.custom.surface,
                    DEFAULT_CUSTOM_THEME.surface,
                ),
                (
                    "Primary Accent",
                    &mut theme_state.custom.accent,
                    DEFAULT_CUSTOM_THEME.accent,
                ),
                (
                    "Secondary Accent",
                    &mut theme_state.custom.accent_secondary,
                    DEFAULT_CUSTOM_THEME.accent_secondary,
                ),
            ] {
                if color_field_card(ui, theme, col_w, label, value, fallback) {
                    theme_state.active_theme_id = "custom".to_string();
                    *changed = true;
                }
            }
        });
    }
}

fn color_field_card(
    ui: &mut Ui,
    theme: &ComputedTheme,
    width: f32,
    label: &str,
    hex_value: &mut String,
    fallback: &str,
) -> bool {
    let p = &theme.palette;
    let mut changed = false;

    Frame::new()
        .fill(p.bg_card)
        .stroke(theme.stroke(p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let content_w = (width - 20.0).max(100.0);
            ui.set_min_width(content_w);
            ui.set_max_width(content_w);
            ui.spacing_mut().item_spacing.y = 6.0;

            ui.label(
                RichText::new(label)
                    .size(11.5)
                    .strong()
                    .color(p.text_secondary),
            );

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let rgb = parse_hex(hex_value)
                    .or_else(|| parse_hex(fallback))
                    .unwrap_or(Rgb::new(0, 216, 255));
                let mut srgb = rgb.to_array();
                if ui.color_edit_button_srgb(&mut srgb).changed() {
                    *hex_value = rgb_to_hex(Rgb::new(srgb[0], srgb[1], srgb[2]));
                    changed = true;
                }

                let edit_w = (content_w - 48.0).max(68.0);
                let edit = ui.add(
                    egui::TextEdit::singleline(hex_value)
                        .font(egui::TextStyle::Monospace)
                        .desired_width(edit_w)
                        .margin(Margin::symmetric(8, 5))
                        .char_limit(7)
                        .background_color(p.bg_input),
                );
                if edit.changed() {
                    changed = true;
                }
                if edit.lost_focus() {
                    let norm = normalize_hex(hex_value, fallback);
                    if norm != *hex_value {
                        *hex_value = norm;
                        changed = true;
                    }
                }
            });
        });

    changed
}

fn render_contrast_bar(
    ui: &mut Ui,
    theme: &ComputedTheme,
    theme_state: &mut ThemeState,
    changed: &mut bool,
    inner_w: f32,
) {
    let p = &theme.palette;
    let c = &theme.contrast;
    let warn_border = if c.warning.is_some() {
        p.amber
    } else {
        p.emerald_border
    };

    Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, warn_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            let content_w = (inner_w - 24.0).max(140.0);
            ui.set_min_width(content_w);
            ui.set_max_width(content_w);

            let status_text = |ui: &mut Ui| {
                if let Some(ref w) = c.warning {
                    ui.label(
                        RichText::new(format!("{} {}", icons::WARNING, w))
                            .size(11.5)
                            .color(p.amber_text),
                    );
                } else {
                    let surface_kind = if c.mode == ThemeMode::Light {
                        "Light"
                    } else {
                        "Dark"
                    };
                    ui.label(
                        RichText::new(format!(
                            "{} Contrast verified ({} surface)",
                            icons::SHIELD_CHECK,
                            surface_kind
                        ))
                        .size(11.5)
                        .color(p.emerald_text),
                    );
                }
            };

            if content_w >= 480.0 && c.warning.is_none() {
                ui.horizontal(|ui| {
                    status_text(ui);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        contrast_chip(ui, theme, "Btn", c.text_on_accent);
                        contrast_chip(ui, theme, "Accent", c.accent_text_on_card);
                        contrast_chip(ui, theme, "Text", c.primary_on_card);
                    });
                });
            } else {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    status_text(ui);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                        contrast_chip(ui, theme, "Text", c.primary_on_card);
                        contrast_chip(ui, theme, "Accent", c.accent_text_on_card);
                        contrast_chip(ui, theme, "Btn", c.text_on_accent);
                        if c.warning.is_some()
                            && mini_action_pill(ui, theme, "Auto-Fix", false).clicked()
                        {
                            theme_state.custom.auto_text = true;
                            theme_state.active_theme_id = "custom".to_string();
                            *changed = true;
                        }
                    });
                });
            }
        });
}

fn render_live_preview(
    ui: &mut Ui,
    theme: &ComputedTheme,
    theme_state: &mut ThemeState,
    changed: &mut bool,
    is_custom: bool,
    inner_w: f32,
) {
    let p = &theme.palette;

    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.label(
            RichText::new("LIVE PREVIEW")
                .size(10.0)
                .strong()
                .color(p.text_muted),
        );

        Frame::new()
            .fill(p.bg_card)
            .stroke(theme.card_stroke())
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 10))
            .show(ui, |ui| {
                let content_w = (inner_w - 24.0).max(140.0);
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);

                let preview_info = |ui: &mut Ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                            ui.label(
                                RichText::new("Hollow Knight")
                                    .size(13.0)
                                    .strong()
                                    .color(p.text_primary),
                            );
                            badge(
                                ui,
                                "Exact",
                                p.emerald_bg,
                                p.emerald_text,
                                Some(p.emerald_border),
                            );
                            badge(
                                ui,
                                "Owned on GOG",
                                p.gog_owned_bg,
                                p.gog_owned_text,
                                Some(p.gog_owned_border),
                            );
                            badge(
                                ui,
                                "-50%",
                                p.magenta_bg,
                                p.magenta_text,
                                Some(p.magenta_border),
                            );
                        });
                        ui.label(
                            RichText::new("AppID 367520 · 2017 · 48.5 hrs")
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                };

                let cta_label = if is_custom {
                    "Custom Active"
                } else {
                    "Use Custom"
                };

                if content_w >= 440.0 {
                    ui.horizontal(|ui| {
                        preview_info(ui);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if gradient_pill_button(ui, theme, cta_label, !is_custom).clicked()
                                && !is_custom
                            {
                                theme_state.active_theme_id = "custom".to_string();
                                *changed = true;
                            }
                        });
                    });
                } else {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 8.0;
                        preview_info(ui);
                        if gradient_pill_button(ui, theme, cta_label, !is_custom).clicked()
                            && !is_custom
                        {
                            theme_state.active_theme_id = "custom".to_string();
                            *changed = true;
                        }
                    });
                }
            });
    });
}

fn contrast_chip(ui: &mut Ui, theme: &ComputedTheme, name: &str, ratio: f64) {
    let pass = ratio >= 4.5;
    let p = &theme.palette;
    let (bg, fg) = if pass {
        (p.bg_badge_neutral, p.text_secondary)
    } else {
        (p.magenta_bg, p.magenta_text)
    };
    badge(ui, &format!("{} {:.1}:1", name, ratio), bg, fg, None);
}

fn seed_custom_from(state: &mut ThemeState, preset: &ThemePreset) {
    state.active_theme_id = "custom".to_string();
    state.custom.canvas = preset.colors.canvas.to_string();
    state.custom.surface = preset.colors.surface.to_string();
    state.custom.accent = preset.colors.accent.to_string();
    state.custom.accent_secondary = preset.colors.accent_secondary.to_string();
    state.custom.auto_text = true;
    state.custom.custom_text = preset
        .colors
        .text_primary
        .unwrap_or(if preset.category == ThemeCategory::Light {
            "#0f172a"
        } else {
            "#f3f6ff"
        })
        .to_string();
}
