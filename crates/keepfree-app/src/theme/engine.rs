use crate::theme::color_math::{
    best_text_on, composite_over, contrast_ratio, ensure_contrast, is_light_color, mix, parse_hex,
    shift_tone, Rgb,
};
use crate::theme::presets::{ThemeState, DEFAULT_CUSTOM_THEME, THEME_PRESETS};
use egui::{Color32, CornerRadius, Shadow, Stroke, Visuals};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

#[derive(Debug, Clone)]
pub struct ThemeContrastReport {
    pub mode: ThemeMode,
    pub primary_on_card: f64,
    #[allow(dead_code)]
    pub secondary_on_card: f64,
    pub accent_text_on_card: f64,
    pub text_on_accent: f64,
    pub warning: Option<String>,
}

// Semantic palette tokens retained for theme presets and future UI surfaces.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub bg_canvas: Color32,
    pub bg_panel: Color32,
    pub bg_sidebar: Color32,
    pub bg_card: Color32,
    pub bg_card_elevated: Color32,
    pub bg_card_hover: Color32,
    pub bg_inset: Color32,
    pub bg_input: Color32,
    pub bg_toolbar: Color32,
    pub bg_table_header: Color32,
    pub bg_hover_subtle: Color32,
    pub bg_row_hover: Color32,
    pub bg_badge_neutral: Color32,
    pub bg_track: Color32,
    pub ring_track: Color32,
    pub bg_backdrop: Color32,
    pub bg_glow_1: Color32,
    pub bg_glow_2: Color32,

    pub border: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub border_cyan: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub text_on_accent: Color32,
    pub badge_on_accent_bg: Color32,

    pub cyan: Color32,
    pub cyan_2: Color32,
    pub cyan_hover_1: Color32,
    pub cyan_hover_2: Color32,
    pub cyan_text: Color32,
    pub cyan_bg: Color32,

    pub magenta: Color32,
    pub magenta_text: Color32,
    pub magenta_bg: Color32,
    pub magenta_border: Color32,
    pub text_on_magenta: Color32,

    pub violet: Color32,
    pub violet_text: Color32,
    pub violet_bg: Color32,
    pub violet_border: Color32,

    pub emerald: Color32,
    pub emerald_text: Color32,
    pub emerald_bg: Color32,
    pub emerald_border: Color32,

    pub amber: Color32,
    pub amber_text: Color32,
    pub amber_bg: Color32,

    pub steam_bg: Color32,
    pub steam_text: Color32,

    pub gog_owned_bg: Color32,
    pub gog_owned_text: Color32,
    pub gog_owned_border: Color32,

    pub danger_text: Color32,
    pub danger_border: Color32,
}

#[derive(Debug, Clone)]
pub struct ComputedTheme {
    pub mode: ThemeMode,
    pub show_strokes: bool,
    pub palette: ThemePalette,
    pub contrast: ThemeContrastReport,
}

impl ComputedTheme {
    pub fn stroke(&self, color: Color32) -> Stroke {
        if self.show_strokes {
            Stroke::new(1.0_f32, color)
        } else {
            Stroke::NONE
        }
    }

    pub fn card_stroke(&self) -> Stroke {
        self.stroke(self.palette.border)
    }

    pub fn card_shadow(&self) -> Shadow {
        if self.mode == ThemeMode::Light {
            Shadow {
                offset: [0, 6],
                blur: 22,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(15, 23, 42, 18),
            }
        } else {
            Shadow {
                offset: [0, 10],
                blur: 28,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 96),
            }
        }
    }

    /// Subtle diffused elevation shadow for bento and content cards.
    pub fn soft_card_shadow(&self) -> Shadow {
        if self.mode == ThemeMode::Light {
            Shadow {
                offset: [0, 2],
                blur: 12,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(15, 23, 42, 12),
            }
        } else {
            Shadow {
                offset: [0, 4],
                blur: 16,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 56),
            }
        }
    }

    /// Apply computed tokens to egui's global `Visuals` while preserving the 8pt spacing grid
    /// and typography scale configured by `theme::apply_theme`.
    pub fn apply_to_egui(&self, ctx: &egui::Context) {
        let p = &self.palette;
        ctx.style_mut(|style| {
            let mut visuals = if self.mode == ThemeMode::Light {
                Visuals::light()
            } else {
                Visuals::dark()
            };

            visuals.override_text_color = Some(p.text_primary);
            visuals.hyperlink_color = p.cyan;
            visuals.panel_fill = p.bg_panel;
            visuals.window_fill = p.bg_card;
            visuals.extreme_bg_color = p.bg_canvas;
            visuals.faint_bg_color = p.bg_panel;
            visuals.code_bg_color = p.bg_inset;
            visuals.window_stroke = Stroke::new(1.0_f32, p.border);
            visuals.window_corner_radius = CornerRadius::same(14);
            visuals.menu_corner_radius = CornerRadius::same(11);
            visuals.window_shadow = self.card_shadow();
            visuals.popup_shadow = self.card_shadow();

            visuals.selection.bg_fill = p.cyan_bg;
            visuals.selection.stroke = Stroke::new(1.0_f32, p.cyan);

            let control_radius = CornerRadius::same(9);

            visuals.widgets.noninteractive.bg_fill = p.bg_card;
            visuals.widgets.noninteractive.weak_bg_fill = p.bg_panel;
            visuals.widgets.noninteractive.bg_stroke = self.stroke(p.border_subtle);
            visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text_secondary);
            visuals.widgets.noninteractive.corner_radius = control_radius;

            visuals.widgets.inactive.bg_fill = p.bg_card_elevated;
            visuals.widgets.inactive.weak_bg_fill = p.bg_card_elevated;
            visuals.widgets.inactive.bg_stroke = self.stroke(p.border);
            visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
            visuals.widgets.inactive.corner_radius = control_radius;

            visuals.widgets.hovered.bg_fill = p.bg_card_hover;
            visuals.widgets.hovered.weak_bg_fill = p.bg_card_hover;
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.border_strong);
            visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
            visuals.widgets.hovered.corner_radius = control_radius;

            visuals.widgets.active.bg_fill = p.cyan_bg;
            visuals.widgets.active.weak_bg_fill = p.cyan_bg;
            visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, p.cyan);
            visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
            visuals.widgets.active.corner_radius = control_radius;

            visuals.widgets.open.bg_fill = p.bg_card_hover;
            visuals.widgets.open.weak_bg_fill = p.bg_card_hover;
            visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, p.cyan);
            visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, p.text_primary);
            visuals.widgets.open.corner_radius = control_radius;

            style.visuals = visuals;
        });
    }
}

fn must_hex(hex: &str, fallback: &str) -> Rgb {
    parse_hex(hex)
        .or_else(|| parse_hex(fallback))
        .unwrap_or(Rgb::new(25, 32, 71))
}

struct BasePalette {
    canvas: Rgb,
    surface: Rgb,
    accent: Rgb,
    accent_secondary: Rgb,
    text_primary: Option<Rgb>,
    text_secondary: Option<Rgb>,
    text_muted: Option<Rgb>,
    card_elevated: Option<Rgb>,
    card_hover: Option<Rgb>,
    border_tint: Option<Rgb>,
    force_manual_text: bool,
}

fn resolve_palette(state: &ThemeState) -> BasePalette {
    if state.active_theme_id == "custom" {
        let c = &state.custom;
        return BasePalette {
            canvas: must_hex(&c.canvas, DEFAULT_CUSTOM_THEME.canvas),
            surface: must_hex(&c.surface, DEFAULT_CUSTOM_THEME.surface),
            accent: must_hex(&c.accent, DEFAULT_CUSTOM_THEME.accent),
            accent_secondary: must_hex(&c.accent_secondary, DEFAULT_CUSTOM_THEME.accent_secondary),
            text_primary: if c.auto_text {
                None
            } else {
                Some(must_hex(&c.custom_text, DEFAULT_CUSTOM_THEME.custom_text))
            },
            text_secondary: None,
            text_muted: None,
            card_elevated: None,
            card_hover: None,
            border_tint: None,
            force_manual_text: !c.auto_text,
        };
    }

    let preset = THEME_PRESETS
        .iter()
        .find(|p| p.id == state.active_theme_id)
        .unwrap_or(&THEME_PRESETS[0]);
    let pc = preset.colors;
    BasePalette {
        canvas: must_hex(pc.canvas, "#060816"),
        surface: must_hex(pc.surface, "#192047"),
        accent: must_hex(pc.accent, "#00d8ff"),
        accent_secondary: must_hex(pc.accent_secondary, "#9d4edd"),
        text_primary: pc.text_primary.and_then(parse_hex),
        text_secondary: pc.text_secondary.and_then(parse_hex),
        text_muted: pc.text_muted.and_then(parse_hex),
        card_elevated: pc.card_elevated.and_then(parse_hex),
        card_hover: pc.card_hover.and_then(parse_hex),
        border_tint: pc.border_tint.and_then(parse_hex),
        force_manual_text: false,
    }
}

pub fn compute_theme(state: &ThemeState) -> ComputedTheme {
    let p = resolve_palette(state);
    let light = is_light_color(p.surface);
    let mode = if light {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };

    let same_polarity_canvas = is_light_color(p.canvas) == light;
    let inset_target = if same_polarity_canvas {
        p.canvas
    } else if light {
        shift_tone(p.surface, -0.06)
    } else {
        shift_tone(p.surface, -0.35)
    };

    let card_elevated = p.card_elevated.unwrap_or_else(|| {
        if light {
            shift_tone(p.surface, 0.04)
        } else {
            shift_tone(p.surface, 0.07)
        }
    });
    let card_hover = p.card_hover.unwrap_or_else(|| {
        if light {
            shift_tone(p.surface, -0.04)
        } else {
            shift_tone(p.surface, 0.12)
        }
    });

    let inset = if same_polarity_canvas {
        mix(p.surface, inset_target, if light { 0.62 } else { 0.55 })
    } else if light {
        shift_tone(p.surface, -0.05)
    } else {
        shift_tone(p.surface, -0.32)
    };

    let input_bg = if same_polarity_canvas {
        mix(p.surface, inset_target, if light { 0.45 } else { 0.62 })
    } else if light {
        shift_tone(p.surface, -0.035)
    } else {
        shift_tone(p.surface, -0.38)
    };

    let toolbar_bg = if same_polarity_canvas {
        mix(p.surface, inset_target, if light { 0.42 } else { 0.48 })
    } else if light {
        shift_tone(p.surface, -0.03)
    } else {
        shift_tone(p.surface, -0.24)
    };

    let table_header_bg = if same_polarity_canvas {
        mix(p.surface, inset_target, if light { 0.55 } else { 0.35 })
    } else if light {
        shift_tone(p.surface, -0.045)
    } else {
        shift_tone(p.surface, -0.20)
    };

    let border_tint = p.border_tint.unwrap_or(if light {
        Rgb::new(30, 41, 59)
    } else {
        Rgb::new(148, 163, 210)
    });

    let default_ink = if light {
        Rgb::new(15, 23, 42)
    } else {
        Rgb::new(243, 246, 255)
    };

    let text_primary = if p.force_manual_text {
        p.text_primary.unwrap_or(default_ink)
    } else {
        ensure_contrast(p.text_primary.unwrap_or(default_ink), p.surface, 7.0)
    };

    let raw_secondary = p
        .text_secondary
        .unwrap_or_else(|| mix(text_primary, p.surface, if light { 0.28 } else { 0.26 }));
    let text_secondary = ensure_contrast(raw_secondary, p.surface, 4.6);

    let raw_muted = p
        .text_muted
        .unwrap_or_else(|| mix(text_primary, p.surface, if light { 0.45 } else { 0.44 }));
    let text_muted = ensure_contrast(raw_muted, p.surface, 3.3);

    let accent = p.accent;
    let accent_2 = if light {
        shift_tone(accent, -0.14)
    } else {
        shift_tone(accent, 0.14)
    };
    let accent_hover_1 = if light {
        shift_tone(accent, -0.08)
    } else {
        shift_tone(accent, 0.16)
    };
    let accent_hover_2 = if light {
        shift_tone(accent_2, -0.08)
    } else {
        shift_tone(accent_2, 0.16)
    };
    let text_on_accent = best_text_on(accent);
    let badge_on_accent_bg = if is_light_color(accent) {
        Color32::from_rgba_unmultiplied(9, 18, 36, 46)
    } else {
        Color32::from_rgba_unmultiplied(255, 255, 255, 56)
    };

    let accent_bg_alpha = if light { 0.13 } else { 0.16 };
    let accent_badge_comp = composite_over(accent, accent_bg_alpha, p.surface);
    let accent_text = ensure_contrast(
        ensure_contrast(accent, accent_badge_comp, 4.6),
        p.surface,
        4.6,
    );

    let violet = p.accent_secondary;
    let violet_bg_alpha = if light { 0.13 } else { 0.20 };
    let violet_comp = composite_over(violet, violet_bg_alpha, p.surface);
    let violet_text = ensure_contrast(
        ensure_contrast(
            if light {
                shift_tone(violet, -0.15)
            } else {
                shift_tone(violet, 0.25)
            },
            violet_comp,
            4.6,
        ),
        p.surface,
        4.6,
    );

    let emerald_raw = if light {
        Rgb::new(5, 150, 105)
    } else {
        Rgb::new(16, 229, 160)
    };
    let emerald_alpha = if light { 0.13 } else { 0.16 };
    let emerald_text = ensure_contrast(
        ensure_contrast(
            emerald_raw,
            composite_over(emerald_raw, emerald_alpha, p.surface),
            4.6,
        ),
        p.surface,
        4.6,
    );

    let amber_raw = if light {
        Rgb::new(217, 119, 6)
    } else {
        Rgb::new(255, 176, 32)
    };
    let amber_alpha = if light { 0.15 } else { 0.17 };
    let amber_text = ensure_contrast(
        ensure_contrast(
            amber_raw,
            composite_over(amber_raw, amber_alpha, p.surface),
            4.6,
        ),
        p.surface,
        4.6,
    );

    let magenta_raw = if light {
        Rgb::new(225, 29, 104)
    } else {
        Rgb::new(255, 46, 126)
    };
    let magenta_alpha = if light { 0.12 } else { 0.17 };
    let magenta_text = ensure_contrast(
        ensure_contrast(
            if light {
                shift_tone(magenta_raw, -0.12)
            } else {
                Rgb::new(255, 122, 176)
            },
            composite_over(magenta_raw, magenta_alpha, p.surface),
            4.6,
        ),
        p.surface,
        4.6,
    );
    let text_on_magenta = best_text_on(magenta_raw);

    let steam_raw = if light {
        Rgb::new(2, 119, 189)
    } else {
        Rgb::new(0, 149, 255)
    };
    let steam_alpha = if light { 0.13 } else { 0.18 };
    let steam_text = ensure_contrast(
        if light {
            steam_raw
        } else {
            Rgb::new(96, 197, 255)
        },
        composite_over(steam_raw, steam_alpha, p.surface),
        4.6,
    );

    let gog_owned_alpha = if light { 0.16 } else { 0.24 };
    let gog_owned_comp = composite_over(violet, gog_owned_alpha, p.surface);
    let gog_owned_text = ensure_contrast(
        if light {
            shift_tone(violet, -0.20)
        } else {
            Rgb::new(224, 179, 255)
        },
        gog_owned_comp,
        4.6,
    );

    let danger_text = ensure_contrast(
        if light {
            Rgb::new(220, 38, 38)
        } else {
            Rgb::new(251, 113, 133)
        },
        p.surface,
        4.6,
    );

    let primary_on_card = contrast_ratio(text_primary, p.surface);
    let secondary_on_card = contrast_ratio(text_secondary, p.surface);
    let accent_text_on_card = contrast_ratio(accent_text, p.surface);
    let text_on_accent_ratio = contrast_ratio(text_on_accent, accent);

    let warning = if primary_on_card < 4.5 {
        Some(format!(
            "Low text contrast ({:.1}:1). Turn on Auto-Contrast Guard or pick a clearer text color.",
            primary_on_card
        ))
    } else {
        None
    };

    let is_keepfree_dark = state.active_theme_id == "keepfree-dark";
    let panel_bg = if is_keepfree_dark {
        Color32::from_rgb(0x15, 0x18, 0x21)
    } else if same_polarity_canvas {
        mix(p.canvas, p.surface, 0.50).to_color32()
    } else {
        p.surface.to_color32()
    };

    let palette = ThemePalette {
        bg_canvas: p.canvas.to_color32(),
        bg_panel: panel_bg,
        bg_sidebar: panel_bg,
        bg_card: p.surface.to_color32(),
        bg_card_elevated: card_elevated.to_color32(),
        bg_card_hover: card_hover.to_color32(),
        bg_inset: inset.to_color32(),
        bg_input: input_bg.to_color32(),
        bg_toolbar: toolbar_bg.to_color32(),
        bg_table_header: table_header_bg.to_color32(),
        bg_hover_subtle: if light {
            Color32::from_rgba_unmultiplied(15, 23, 42, 14)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 13)
        },
        bg_row_hover: if light {
            accent.with_alpha(0.05)
        } else {
            Color32::from_rgba_unmultiplied(
                ((accent.r as u16 + 255) / 2) as u8,
                ((accent.g as u16 + 255) / 2) as u8,
                ((accent.b as u16 + 255) / 2) as u8,
                14,
            )
        },
        bg_badge_neutral: mix(p.surface, default_ink, if light { 0.07 } else { 0.09 }).to_color32(),
        bg_track: mix(p.surface, default_ink, if light { 0.11 } else { 0.12 }).to_color32(),
        ring_track: mix(p.surface, default_ink, if light { 0.11 } else { 0.10 }).to_color32(),
        bg_backdrop: if light {
            Color32::from_rgba_unmultiplied(15, 23, 42, 115)
        } else {
            Color32::from_rgba_unmultiplied(5, 8, 22, 195)
        },
        bg_glow_1: accent.with_alpha(if light { 0.08 } else { 0.07 }),
        bg_glow_2: violet.with_alpha(if light { 0.07 } else { 0.08 }),

        border: if is_keepfree_dark {
            Color32::from_white_alpha(12)
        } else {
            border_tint.with_alpha(if light { 0.13 } else { 0.16 })
        },
        border_subtle: if is_keepfree_dark {
            Color32::from_white_alpha(8)
        } else {
            border_tint.with_alpha(if light { 0.08 } else { 0.10 })
        },
        border_strong: if is_keepfree_dark {
            Color32::from_white_alpha(28)
        } else {
            border_tint.with_alpha(if light { 0.24 } else { 0.30 })
        },
        border_cyan: accent.with_alpha(if light { 0.45 } else { 0.50 }),

        text_primary: text_primary.to_color32(),
        text_secondary: text_secondary.to_color32(),
        text_muted: text_muted.to_color32(),
        text_on_accent: text_on_accent.to_color32(),
        badge_on_accent_bg,

        cyan: accent.to_color32(),
        cyan_2: accent_2.to_color32(),
        cyan_hover_1: accent_hover_1.to_color32(),
        cyan_hover_2: accent_hover_2.to_color32(),
        cyan_text: accent_text.to_color32(),
        cyan_bg: accent.with_alpha(accent_bg_alpha as f32),

        magenta: magenta_raw.to_color32(),
        magenta_text: magenta_text.to_color32(),
        magenta_bg: magenta_raw.with_alpha(magenta_alpha as f32),
        magenta_border: magenta_raw.with_alpha(if light { 0.35 } else { 0.45 }),
        text_on_magenta: text_on_magenta.to_color32(),

        violet: violet.to_color32(),
        violet_text: violet_text.to_color32(),
        violet_bg: violet.with_alpha(violet_bg_alpha as f32),
        violet_border: violet.with_alpha(if light { 0.35 } else { 0.45 }),

        emerald: emerald_raw.to_color32(),
        emerald_text: emerald_text.to_color32(),
        emerald_bg: emerald_raw.with_alpha(emerald_alpha as f32),
        emerald_border: emerald_raw.with_alpha(if light { 0.35 } else { 0.38 }),

        amber: amber_raw.to_color32(),
        amber_text: amber_text.to_color32(),
        amber_bg: amber_raw.with_alpha(amber_alpha as f32),

        steam_bg: steam_raw.with_alpha(steam_alpha as f32),
        steam_text: steam_text.to_color32(),

        gog_owned_bg: violet.with_alpha(gog_owned_alpha as f32),
        gog_owned_text: gog_owned_text.to_color32(),
        gog_owned_border: violet.with_alpha(if light { 0.32 } else { 0.38 }),

        danger_text: danger_text.to_color32(),
        danger_border: magenta_raw.with_alpha(if light { 0.45 } else { 0.60 }),
    };

    ComputedTheme {
        mode,
        show_strokes: state.show_strokes,
        palette,
        contrast: ThemeContrastReport {
            mode,
            primary_on_card,
            secondary_on_card,
            accent_text_on_card,
            text_on_accent: text_on_accent_ratio,
            warning,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::presets::DEFAULT_THEME_STATE;

    #[test]
    fn all_presets_pass_wcag_contrast() {
        for preset in THEME_PRESETS {
            let mut state = DEFAULT_THEME_STATE();
            state.active_theme_id = preset.id.to_string();
            let computed = compute_theme(&state);
            assert!(
                computed.contrast.primary_on_card >= 4.5,
                "preset {} failed primary contrast: {}",
                preset.id,
                computed.contrast.primary_on_card
            );
            assert!(
                computed.contrast.secondary_on_card >= 4.5,
                "preset {} failed secondary contrast: {}",
                preset.id,
                computed.contrast.secondary_on_card
            );
            assert!(
                computed.contrast.accent_text_on_card >= 4.5,
                "preset {} failed accent contrast: {}",
                preset.id,
                computed.contrast.accent_text_on_card
            );
            assert!(
                computed.contrast.warning.is_none(),
                "preset {} should not warn",
                preset.id
            );
        }
    }
}
