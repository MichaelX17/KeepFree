use egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub const fn to_color32(self) -> Color32 {
        Color32::from_rgb(self.r, self.g, self.b)
    }

    pub fn with_alpha(self, alpha: f32) -> Color32 {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        Color32::from_rgba_unmultiplied(self.r, self.g, self.b, a)
    }

    pub fn to_array(self) -> [u8; 3] {
        [self.r, self.g, self.b]
    }
}

fn clamp_byte(n: f64) -> u8 {
    n.clamp(0.0, 255.0).round() as u8
}

pub fn parse_hex(hex: &str) -> Option<Rgb> {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() == 3 && cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&cleaned[0..1], 16).ok()? * 17;
        let g = u8::from_str_radix(&cleaned[1..2], 16).ok()? * 17;
        let b = u8::from_str_radix(&cleaned[2..3], 16).ok()? * 17;
        return Some(Rgb::new(r, g, b));
    }
    if cleaned.len() == 6 && cleaned.bytes().all(|b| b.is_ascii_hexdigit()) {
        let r = u8::from_str_radix(&cleaned[0..2], 16).ok()?;
        let g = u8::from_str_radix(&cleaned[2..4], 16).ok()?;
        let b = u8::from_str_radix(&cleaned[4..6], 16).ok()?;
        return Some(Rgb::new(r, g, b));
    }
    None
}

pub fn rgb_to_hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

pub fn normalize_hex(hex: &str, fallback: &str) -> String {
    parse_hex(hex)
        .map(rgb_to_hex)
        .unwrap_or_else(|| fallback.to_string())
}

pub fn mix(c1: Rgb, c2: Rgb, weight: f64) -> Rgb {
    let w = weight.clamp(0.0, 1.0);
    Rgb::new(
        clamp_byte(c1.r as f64 + (c2.r as f64 - c1.r as f64) * w),
        clamp_byte(c1.g as f64 + (c2.g as f64 - c1.g as f64) * w),
        clamp_byte(c1.b as f64 + (c2.b as f64 - c1.b as f64) * w),
    )
}

/// Alpha-blend a foreground color with alpha over an opaque background.
pub fn composite_over(fg: Rgb, alpha: f64, bg: Rgb) -> Rgb {
    let a = alpha.clamp(0.0, 1.0);
    Rgb::new(
        clamp_byte(fg.r as f64 * a + bg.r as f64 * (1.0 - a)),
        clamp_byte(fg.g as f64 * a + bg.g as f64 * (1.0 - a)),
        clamp_byte(fg.b as f64 * a + bg.b as f64 * (1.0 - a)),
    )
}

/// WCAG 2.1 relative luminance (0 = black, 1 = white).
pub fn relative_luminance(c: Rgb) -> f64 {
    let to_linear = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * to_linear(c.r) + 0.7152 * to_linear(c.g) + 0.0722 * to_linear(c.b)
}

/// WCAG 2.1 contrast ratio between two opaque colors (1.0..=21.0).
pub fn contrast_ratio(c1: Rgb, c2: Rgb) -> f64 {
    let l1 = relative_luminance(c1);
    let l2 = relative_luminance(c2);
    let lighter = l1.max(l2);
    let darker = l1.min(l2);
    (lighter + 0.05) / (darker + 0.05)
}

pub fn is_light_color(rgb: Rgb) -> bool {
    relative_luminance(rgb) > 0.34
}

pub const INK_DARK: Rgb = Rgb::new(9, 18, 36);
pub const INK_LIGHT: Rgb = Rgb::new(248, 250, 255);
pub const PURE_WHITE: Rgb = Rgb::new(255, 255, 255);
pub const PURE_BLACK: Rgb = Rgb::new(5, 8, 18);

pub fn best_text_on(bg: Rgb) -> Rgb {
    if contrast_ratio(INK_DARK, bg) >= contrast_ratio(PURE_WHITE, bg) {
        INK_DARK
    } else {
        PURE_WHITE
    }
}

/// Adjust `fg` toward white or dark ink so it achieves at least `min_ratio` contrast against `bg`.
pub fn ensure_contrast(fg: Rgb, bg: Rgb, min_ratio: f64) -> Rgb {
    if contrast_ratio(fg, bg) >= min_ratio {
        return fg;
    }

    let toward_light = contrast_ratio(PURE_WHITE, bg) >= contrast_ratio(PURE_BLACK, bg);
    let target = if toward_light { INK_LIGHT } else { INK_DARK };

    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    let mut best = target;
    for _ in 0..14 {
        let mid = (lo + hi) / 2.0;
        let candidate = mix(fg, target, mid);
        if contrast_ratio(candidate, bg) >= min_ratio {
            best = candidate;
            hi = mid;
        } else {
            lo = mid;
        }
    }

    if contrast_ratio(best, bg) >= min_ratio {
        return best;
    }

    let extreme = if toward_light { PURE_WHITE } else { PURE_BLACK };
    if contrast_ratio(extreme, bg) > contrast_ratio(best, bg) {
        extreme
    } else {
        best
    }
}

pub fn shift_tone(rgb: Rgb, amount: f64) -> Rgb {
    if amount >= 0.0 {
        mix(rgb, PURE_WHITE, amount)
    } else {
        mix(rgb, PURE_BLACK, -amount)
    }
}
