pub mod color_math;
pub mod engine;
pub mod presets;

pub use engine::{compute_theme, ComputedTheme, ThemeMode};
pub use presets::{
    ThemeCategory, ThemePreset, ThemeState, DEFAULT_CUSTOM_THEME, THEME_PRESETS,
};

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Shadow, Stroke, TextStyle, Visuals,
};

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn font_mono_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("mono_medium".into()))
}

/// Design-system tokens for the custom 4-layer dark surface palette,
/// 8pt spacing grid, consistent rounding, and typography scale.
// Design-system tokens retained for palette completeness across views.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub bg_canvas: Color32,
    pub bg_panel: Color32,
    pub bg_card: Color32,
    pub bg_interactive: Color32,
    pub bg_interactive_hover: Color32,
    pub border_hairline: Color32,
    pub accent: Color32,
    pub accent_bg: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,
    pub control_rounding: u8,
    pub card_rounding: u8,
    pub group_margin: i8,
    pub readable_max_width: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::dark_palette()
    }
}

impl Theme {
    /// Custom 4-layer dark surface palette defined in `AGENTS.md`.
    pub fn dark_palette() -> Self {
        Self {
            bg_canvas: Color32::from_rgb(0x0E, 0x10, 0x15),            // #0E1015
            bg_panel: Color32::from_rgb(0x15, 0x18, 0x21),             // #151821
            bg_card: Color32::from_rgb(0x1C, 0x20, 0x2B),              // #1C202B
            bg_interactive: Color32::from_rgb(0x24, 0x29, 0x36),       // #242936
            bg_interactive_hover: Color32::from_rgb(0x2E, 0x34, 0x44), // #2E3444
            border_hairline: Color32::from_white_alpha(12),
            accent: Color32::from_rgb(0x3B, 0x82, 0xF6),               // #3B82F6
            accent_bg: Color32::from_rgba_premultiplied(0x3B / 4, 0x82 / 4, 0xF6 / 4, 64),
            text_primary: Color32::from_rgb(0xF1, 0xF5, 0xF9),
            text_secondary: Color32::from_rgb(0x94, 0xA3, 0xB8),
            text_muted: Color32::from_rgb(0x64, 0x74, 0x8B),
            control_rounding: 9,
            card_rounding: 14,
            group_margin: 16,
            readable_max_width: 560.0,
        }
    }

    /// Standard card/group container with 12.0 inner margins, 10.0 rounding, and 1px hairline border.
    #[allow(dead_code)]
    pub fn group_frame(&self) -> Frame {
        Frame::new()
            .fill(self.bg_card)
            .stroke(Stroke::new(1.0_f32, self.border_hairline))
            .corner_radius(CornerRadius::same(self.card_rounding))
            .inner_margin(Margin::same(self.group_margin))
    }

    /// Apply the 4-layer surface palette, hairline strokes, rounding, 8pt spacing,
    /// and typography scale to the global `egui::Context`.
    pub fn apply(&self, ctx: &egui::Context) {
        ctx.style_mut(|style| {
            // Typography scale (Plus Jakarta Sans + JetBrains Mono)
            style.text_styles.insert(
                TextStyle::Heading,
                font_semibold(20.0),
            );
            style
                .text_styles
                .insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
            style.text_styles.insert(
                TextStyle::Button,
                font_medium(13.5),
            );
            style.text_styles.insert(
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            );
            style.text_styles.insert(
                TextStyle::Small,
                FontId::new(11.5, FontFamily::Proportional),
            );

            // 8pt spacing grid
            style.spacing.item_spacing = egui::vec2(8.0, 8.0);
            style.spacing.button_padding = egui::vec2(14.0, 7.0);
            style.spacing.window_margin = Margin::same(self.group_margin);
            style.spacing.menu_margin = Margin::same(8);
            style.spacing.indent = 16.0;

            // Custom 4-layer dark visuals (overrides all surface, widget, border & rounding defaults)
            let mut visuals = Visuals::dark();
            visuals.dark_mode = true;
            visuals.override_text_color = Some(self.text_primary);
            visuals.hyperlink_color = self.accent;

            visuals.panel_fill = self.bg_panel;
            visuals.window_fill = self.bg_card;
            visuals.extreme_bg_color = self.bg_canvas;
            visuals.faint_bg_color = self.bg_panel;
            visuals.code_bg_color = self.bg_interactive;

            let hairline = Stroke::new(1.0_f32, self.border_hairline);
            let accent_stroke = Stroke::new(1.0_f32, self.accent);
            let control_radius = CornerRadius::same(self.control_rounding);
            let card_radius = CornerRadius::same(self.card_rounding);

            visuals.window_stroke = hairline;
            visuals.window_corner_radius = card_radius;
            visuals.menu_corner_radius = CornerRadius::same(8);
            visuals.window_shadow = Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(0, 0, 0, 128),
            };
            visuals.popup_shadow = visuals.window_shadow;

            visuals.selection.bg_fill = self.accent_bg;
            visuals.selection.stroke = accent_stroke;

            // Non-interactive chrome & containers
            visuals.widgets.noninteractive.bg_fill = self.bg_card;
            visuals.widgets.noninteractive.weak_bg_fill = self.bg_panel;
            visuals.widgets.noninteractive.bg_stroke = hairline;
            visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, self.text_secondary);
            visuals.widgets.noninteractive.corner_radius = control_radius;

            // Inactive buttons / inputs
            visuals.widgets.inactive.bg_fill = self.bg_interactive;
            visuals.widgets.inactive.weak_bg_fill = self.bg_interactive;
            visuals.widgets.inactive.bg_stroke = hairline;
            visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
            visuals.widgets.inactive.corner_radius = control_radius;

            // Hovered controls
            visuals.widgets.hovered.bg_fill = self.bg_interactive_hover;
            visuals.widgets.hovered.weak_bg_fill = self.bg_interactive_hover;
            visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_white_alpha(36));
            visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
            visuals.widgets.hovered.corner_radius = control_radius;

            // Active / pressed controls
            visuals.widgets.active.bg_fill = self.accent_bg;
            visuals.widgets.active.weak_bg_fill = self.accent_bg;
            visuals.widgets.active.bg_stroke = accent_stroke;
            visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
            visuals.widgets.active.corner_radius = control_radius;

            // Open menus / combo boxes
            visuals.widgets.open.bg_fill = self.bg_interactive_hover;
            visuals.widgets.open.weak_bg_fill = self.bg_interactive_hover;
            visuals.widgets.open.bg_stroke = accent_stroke;
            visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, self.text_primary);
            visuals.widgets.open.corner_radius = control_radius;

            style.visuals = visuals;
        });
    }
}

/// Applies the project's default 4-layer dark design system to the given `egui::Context`.
pub fn apply_theme(ctx: &egui::Context) {
    Theme::default().apply(ctx);
}
