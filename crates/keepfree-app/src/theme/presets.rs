use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeCategory {
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomThemeColors {
    pub canvas: String,
    pub surface: String,
    pub accent: String,
    pub accent_secondary: String,
    pub auto_text: bool,
    pub custom_text: String,
}

impl Default for CustomThemeColors {
    fn default() -> Self {
        DEFAULT_CUSTOM_THEME.to_owned_colors()
    }
}

pub struct DefaultCustomSpec {
    pub canvas: &'static str,
    pub surface: &'static str,
    pub accent: &'static str,
    pub accent_secondary: &'static str,
    pub auto_text: bool,
    pub custom_text: &'static str,
}

impl DefaultCustomSpec {
    pub fn to_owned_colors(&self) -> CustomThemeColors {
        CustomThemeColors {
            canvas: self.canvas.to_string(),
            surface: self.surface.to_string(),
            accent: self.accent.to_string(),
            accent_secondary: self.accent_secondary.to_string(),
            auto_text: self.auto_text,
            custom_text: self.custom_text.to_string(),
        }
    }
}

pub const DEFAULT_CUSTOM_THEME: DefaultCustomSpec = DefaultCustomSpec {
    canvas: "#0E1015",
    surface: "#1C202B",
    accent: "#3B82F6",
    accent_secondary: "#8B5CF6",
    auto_text: true,
    custom_text: "#F1F5F9",
};

#[derive(Debug, Clone, Copy)]
pub struct ThemePresetColors {
    pub canvas: &'static str,
    pub surface: &'static str,
    pub accent: &'static str,
    pub accent_secondary: &'static str,
    pub text_primary: Option<&'static str>,
    pub text_secondary: Option<&'static str>,
    pub text_muted: Option<&'static str>,
    pub card_elevated: Option<&'static str>,
    pub card_hover: Option<&'static str>,
    pub border_tint: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct ThemePreset {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub category: ThemeCategory,
    pub colors: ThemePresetColors,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeState {
    pub active_theme_id: String,
    pub show_strokes: bool,
    pub custom: CustomThemeColors,
}

impl Default for ThemeState {
    fn default() -> Self {
        DEFAULT_THEME_STATE()
    }
}

#[allow(non_snake_case)]
pub fn DEFAULT_THEME_STATE() -> ThemeState {
    ThemeState {
        active_theme_id: "keepfree-dark".to_string(),
        show_strokes: true,
        custom: DEFAULT_CUSTOM_THEME.to_owned_colors(),
    }
}

pub const THEME_PRESETS: &[ThemePreset] = &[
    // ==================== DARK THEMES ====================
    ThemePreset {
        id: "keepfree-dark",
        name: "KeepFree Dark",
        description: "4-layer dark slate palette with crisp hairline borders & blue accent",
        category: ThemeCategory::Dark,
        colors: ThemePresetColors {
            canvas: "#0E1015",
            surface: "#1C202B",
            accent: "#3B82F6",
            accent_secondary: "#8B5CF6",
            text_primary: Some("#F1F5F9"),
            text_secondary: Some("#94A3B8"),
            text_muted: Some("#64748B"),
            card_elevated: Some("#242936"),
            card_hover: Some("#2E3444"),
            border_tint: Some("#FFFFFF"),
        },
    },
    ThemePreset {
        id: "midnight-neon",
        name: "Midnight Neon",
        description: "Signature deep navy with electric cyan & violet accents",
        category: ThemeCategory::Dark,
        colors: ThemePresetColors {
            canvas: "#060816",
            surface: "#192047",
            accent: "#00d8ff",
            accent_secondary: "#9d4edd",
            text_primary: Some("#f3f6ff"),
            text_secondary: Some("#adbce0"),
            text_muted: Some("#8697c4"),
            card_elevated: Some("#232c5c"),
            card_hover: Some("#2b3670"),
            border_tint: Some("#829eff"),
        },
    },
    ThemePreset {
        id: "obsidian-slate",
        name: "Obsidian Slate",
        description: "Clean neutral dark charcoal with crisp sky-blue highlights",
        category: ThemeCategory::Dark,
        colors: ThemePresetColors {
            canvas: "#090b10",
            surface: "#141821",
            accent: "#38bdf8",
            accent_secondary: "#818cf8",
            text_primary: None,
            text_secondary: None,
            text_muted: None,
            card_elevated: None,
            card_hover: None,
            border_tint: Some("#94a3b8"),
        },
    },
    ThemePreset {
        id: "synthwave-dusk",
        name: "Synthwave Dusk",
        description: "Deep twilight plum with neon rose & amethyst accents",
        category: ThemeCategory::Dark,
        colors: ThemePresetColors {
            canvas: "#10091c",
            surface: "#1d1333",
            accent: "#f472b6",
            accent_secondary: "#a855f7",
            text_primary: None,
            text_secondary: None,
            text_muted: None,
            card_elevated: None,
            card_hover: None,
            border_tint: Some("#c084fc"),
        },
    },
    // ==================== LIGHT THEMES ====================
    ThemePreset {
        id: "daylight-frost",
        name: "Daylight Frost",
        description: "Crisp white cards on cool frost canvas with sapphire accents",
        category: ThemeCategory::Light,
        colors: ThemePresetColors {
            canvas: "#eef2f8",
            surface: "#ffffff",
            accent: "#0284c7",
            accent_secondary: "#7c3aed",
            text_primary: None,
            text_secondary: None,
            text_muted: None,
            card_elevated: None,
            card_hover: None,
            border_tint: Some("#475569"),
        },
    },
    ThemePreset {
        id: "warm-paper",
        name: "Warm Paper",
        description: "Soft alabaster surfaces with warm terracotta & plum accents",
        category: ThemeCategory::Light,
        colors: ThemePresetColors {
            canvas: "#f3eee5",
            surface: "#fffdf9",
            accent: "#c2410c",
            accent_secondary: "#7c3aed",
            text_primary: None,
            text_secondary: None,
            text_muted: None,
            card_elevated: None,
            card_hover: None,
            border_tint: Some("#78716c"),
        },
    },
    ThemePreset {
        id: "mint-breeze",
        name: "Mint Breeze",
        description: "Airy sage-tinted backdrop with high-contrast teal accents",
        category: ThemeCategory::Light,
        colors: ThemePresetColors {
            canvas: "#e9f3f0",
            surface: "#ffffff",
            accent: "#0d9488",
            accent_secondary: "#2563eb",
            text_primary: None,
            text_secondary: None,
            text_muted: None,
            card_elevated: None,
            card_hover: None,
            border_tint: Some("#334155"),
        },
    },
];
