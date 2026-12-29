use crate::theme::{font_medium, font_semibold, ComputedTheme};
use egui::{
    epaint::{Mesh, PathShape, Vertex},
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Frame, Margin, Pos2, Rect, Response,
    RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::f32::consts::TAU;

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let r = (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t).round() as u8;
    let g = (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t).round() as u8;
    let bl = (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t).round() as u8;
    let al = (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(r, g, bl, al)
}

pub fn with_alpha_scale(color: Color32, scale: f32) -> Color32 {
    let a = ((color.a() as f32) * scale.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
}

pub fn card_frame(theme: &ComputedTheme) -> Frame {
    Frame::new()
        .fill(theme.palette.bg_card)
        .stroke(theme.card_stroke())
        .shadow(theme.soft_card_shadow())
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(16))
}

pub fn inset_frame(theme: &ComputedTheme) -> Frame {
    Frame::new()
        .fill(theme.palette.bg_inset)
        .stroke(theme.stroke(theme.palette.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
}

/// Very subtle ambient corner radial wash on the central canvas using `bg_glow_1` & `bg_glow_2`.
pub fn paint_ambient_canvas_glow(painter: &egui::Painter, rect: Rect, theme: &ComputedTheme) {
    let p = &theme.palette;
    let c1 = pos2(rect.left() + rect.width() * 0.14, rect.top() + 36.0);
    let c2 = pos2(rect.right() - rect.width() * 0.12, rect.bottom() - 48.0);
    for &(center, base_col, max_r) in &[
        (c1, p.bg_glow_1, 340.0_f32),
        (c2, p.bg_glow_2, 320.0_f32),
    ] {
        for &(r_frac, a_scale) in &[(1.0, 0.22), (0.68, 0.26), (0.40, 0.30)] {
            painter.circle_filled(center, max_r * r_frac, with_alpha_scale(base_col, a_scale));
        }
    }
}

/// Paint a horizontal gradient rounded rectangle with zero overlapping geometry
/// (safe for both opaque and semi-transparent colors).
pub fn paint_horizontal_gradient_rect(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    left_col: Color32,
    right_col: Color32,
) {
    let r = radius.min(rect.height() * 0.5).min(rect.width() * 0.5);
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    // Build a single non-overlapping triangle-fan rounded-rect mesh with per-vertex X gradient.
    let mut ring: Vec<Pos2> = Vec::with_capacity(40);
    let corner_steps = 8;
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -TAU * 0.25, 0.0),          // top-right
        (pos2(rect.right() - r, rect.bottom() - r), 0.0, TAU * 0.25),        // bottom-right
        (pos2(rect.left() + r, rect.bottom() - r), TAU * 0.25, TAU * 0.5),   // bottom-left
        (pos2(rect.left() + r, rect.top() + r), TAU * 0.5, TAU * 0.75),      // top-left
    ];
    for (center, start_a, end_a) in corners {
        for i in 0..=corner_steps {
            let t = i as f32 / corner_steps as f32;
            let a = start_a + (end_a - start_a) * t;
            ring.push(pos2(center.x + r * a.cos(), center.y + r * a.sin()));
        }
    }

    let mut mesh = Mesh::default();
    let center = rect.center();
    let color_at = |x: f32| {
        let t = ((x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        lerp_color(left_col, right_col, t)
    };

    mesh.vertices.push(Vertex {
        pos: center,
        uv: egui::epaint::WHITE_UV,
        color: color_at(center.x),
    });
    for &pt in &ring {
        mesh.vertices.push(Vertex {
            pos: pt,
            uv: egui::epaint::WHITE_UV,
            color: color_at(pt.x),
        });
    }
    let n = ring.len() as u32;
    for i in 0..n {
        let next = (i + 1) % n;
        mesh.indices.extend_from_slice(&[0, 1 + i, 1 + next]);
    }
    painter.add(Shape::mesh(mesh));
}

pub fn gradient_pill_button(
    ui: &mut Ui,
    theme: &ComputedTheme,
    label: &str,
    enabled: bool,
) -> Response {
    let font = font_semibold(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, theme.palette.text_on_accent);
    let desired = vec2(galley.size().x + 28.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(
        desired,
        if enabled { Sense::click() } else { Sense::hover() },
    );

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(resp.id, enabled && resp.hovered(), 0.14);
        let fill = if !enabled {
            lerp_color(theme.palette.bg_card, theme.palette.cyan, 0.36)
        } else {
            lerp_color(theme.palette.cyan, theme.palette.cyan_hover_1, hover_t)
        };
        let stroke = if resp.has_focus() {
            Stroke::new(2.0_f32, theme.palette.text_primary)
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, CornerRadius::same(9), fill, stroke, StrokeKind::Inside);
        let text_pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, theme.palette.text_on_accent);
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn pill_button(
    ui: &mut Ui,
    theme: &ComputedTheme,
    label: &str,
    enabled: bool,
) -> Response {
    pill_button_colored(ui, theme, label, theme.palette.text_primary, enabled)
}

pub fn pill_button_colored(
    ui: &mut Ui,
    theme: &ComputedTheme,
    label: &str,
    text_color: Color32,
    enabled: bool,
) -> Response {
    let font = font_medium(13.0);
    let fg = if enabled {
        text_color
    } else {
        theme.palette.text_muted
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let desired = vec2(galley.size().x + 24.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(
        desired,
        if enabled { Sense::click() } else { Sense::hover() },
    );

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(resp.id, enabled && resp.hovered(), 0.14);
        let fill = if !enabled {
            theme.palette.bg_card_elevated.linear_multiply(0.65)
        } else {
            lerp_color(theme.palette.bg_card_elevated, theme.palette.bg_card_hover, hover_t)
        };
        let stroke = if resp.has_focus() {
            Stroke::new(1.5_f32, theme.palette.cyan)
        } else if theme.show_strokes || hover_t > 0.01 {
            let base_border = if theme.show_strokes {
                theme.palette.border
            } else {
                Color32::TRANSPARENT
            };
            Stroke::new(1.0_f32, lerp_color(base_border, theme.palette.border_strong, hover_t))
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, CornerRadius::same(9), fill, stroke, StrokeKind::Inside);
        let text_pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }

    if enabled && resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn circle_icon_button(
    ui: &mut Ui,
    theme: &ComputedTheme,
    icon: &str,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
        let fill = lerp_color(theme.palette.bg_card_elevated, theme.palette.bg_card_hover, hover_t);
        let stroke = if resp.has_focus() {
            Stroke::new(1.5_f32, theme.palette.cyan)
        } else if theme.show_strokes || hover_t > 0.01 {
            let base_border = if theme.show_strokes {
                theme.palette.border
            } else {
                Color32::TRANSPARENT
            };
            Stroke::new(1.0_f32, lerp_color(base_border, theme.palette.border_strong, hover_t))
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, CornerRadius::same(9), fill, stroke, StrokeKind::Inside);
        let icon_col = lerp_color(theme.palette.text_secondary, theme.palette.text_primary, hover_t);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon,
            FontId::proportional(15.0),
            icon_col,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

pub fn filter_pill(
    ui: &mut Ui,
    theme: &ComputedTheme,
    label: &str,
    active: bool,
    purple: bool,
    tooltip: &str,
) -> Response {
    let p = &theme.palette;
    let (active_fill, active_fg, active_stroke) = if purple {
        (p.violet_bg, p.violet_text, p.violet_border)
    } else {
        (p.cyan_bg, p.cyan_text, p.border_cyan)
    };

    let measure_fg = if active { active_fg } else { p.text_secondary };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_medium(12.0), measure_fg);
    let desired = vec2(galley.size().x + 22.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
        let active_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("active"), active, 0.16);
        let idle_bg = lerp_color(p.bg_card_elevated, p.bg_card_hover, hover_t);
        let bg = lerp_color(idle_bg, active_fill, active_t);
        let fg = lerp_color(
            lerp_color(p.text_secondary, p.text_primary, hover_t),
            active_fg,
            active_t,
        );
        let idle_border = if theme.show_strokes {
            lerp_color(p.border, p.border_strong, hover_t)
        } else {
            lerp_color(Color32::TRANSPARENT, p.border, hover_t)
        };
        let border_col = lerp_color(idle_border, active_stroke, active_t);
        let stroke = if border_col.a() > 0 {
            Stroke::new(1.0_f32, border_col)
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, CornerRadius::same(15), bg, stroke, StrokeKind::Inside);
        let text_pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

pub fn mini_action_pill(
    ui: &mut Ui,
    theme: &ComputedTheme,
    label: &str,
    is_sale: bool,
) -> Response {
    let p = &theme.palette;
    let (fill, hover_fill, fg, hover_fg, border) = if is_sale {
        (p.magenta_bg, p.magenta, p.magenta_text, p.text_on_magenta, p.magenta_border)
    } else {
        (p.bg_inset, p.bg_card_hover, p.text_secondary, p.text_primary, p.border)
    };
    let galley_measure = ui
        .painter()
        .layout_no_wrap(label.to_string(), font_medium(11.0), fg);
    let desired = vec2(galley_measure.size().x + 18.0, 24.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if ui.is_rect_visible(rect) {
        let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
        let bg = lerp_color(fill, hover_fill, hover_t);
        let text_col = lerp_color(fg, hover_fg, hover_t);
        let stroke = if is_sale {
            Stroke::new(1.0_f32, border)
        } else {
            theme.stroke(lerp_color(border, p.border_strong, hover_t))
        };
        ui.painter()
            .rect(rect, CornerRadius::same(12), bg, stroke, StrokeKind::Inside);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            font_medium(11.0),
            text_col,
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn badge(
    ui: &mut Ui,
    text: &str,
    bg: Color32,
    fg: Color32,
    border: Option<Color32>,
) {
    badge_fixed(ui, text, 0.0, bg, fg, border);
}

pub fn badge_fixed(
    ui: &mut Ui,
    text: &str,
    min_width: f32,
    bg: Color32,
    fg: Color32,
    border: Option<Color32>,
) {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_string(), font_medium(11.0), fg);
    let desired = vec2((galley.size().x + 16.0).max(min_width), 22.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    if ui.is_rect_visible(rect) {
        let stroke = border
            .map(|c| Stroke::new(1.0_f32, c))
            .unwrap_or(Stroke::NONE);
        ui.painter()
            .rect(rect, CornerRadius::same(11), bg, stroke, StrokeKind::Inside);
        let text_pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }
}

#[derive(Clone, Copy)]
pub enum ActionTone {
    Neutral,
    Confirm,
    Reject,
    OwnedActive,
    SkipActive,
}

pub fn row_action_button(
    ui: &mut Ui,
    theme: &ComputedTheme,
    label: &str,
    tooltip: &str,
    tone: ActionTone,
    row_hover_t: f32,
) -> Response {
    let p = &theme.palette;
    let is_persistent = matches!(
        tone,
        ActionTone::OwnedActive | ActionTone::SkipActive | ActionTone::Confirm | ActionTone::Reject
    );
    let (base_bg, base_fg, base_border, hover_bg, hover_fg, hover_border) = match tone {
        ActionTone::Neutral => (
            Color32::TRANSPARENT,
            p.text_secondary,
            Color32::TRANSPARENT,
            p.bg_hover_subtle,
            p.text_primary,
            p.border,
        ),
        ActionTone::Confirm => (
            p.emerald_bg,
            p.emerald_text,
            p.emerald_border,
            p.emerald_bg,
            p.emerald_text,
            p.emerald,
        ),
        ActionTone::Reject => (
            p.magenta_bg,
            p.magenta_text,
            p.magenta_border,
            p.magenta_bg,
            p.magenta_text,
            p.magenta,
        ),
        ActionTone::OwnedActive => (
            p.violet_bg,
            p.violet_text,
            p.violet_border,
            p.violet_bg,
            p.violet_text,
            p.violet,
        ),
        ActionTone::SkipActive => (
            p.magenta_bg,
            p.magenta_text,
            p.magenta_border,
            p.magenta_bg,
            p.magenta_text,
            p.magenta,
        ),
    };

    let galley_m = ui
        .painter()
        .layout_no_wrap(label.to_string(), FontId::proportional(13.0), base_fg);
    let desired = vec2((galley_m.size().x + 12.0).max(28.0), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let vis = if is_persistent {
            1.0
        } else {
            (0.42 + 0.58 * row_hover_t.max(hover_t)).clamp(0.0, 1.0)
        };
        let bg = with_alpha_scale(lerp_color(base_bg, hover_bg, hover_t), vis);
        let fg = with_alpha_scale(lerp_color(base_fg, hover_fg, hover_t), vis);
        let border = with_alpha_scale(lerp_color(base_border, hover_border, hover_t), vis);
        let stroke = if border.a() == 0 {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, border)
        };
        ui.painter()
            .rect(rect, CornerRadius::same(8), bg, stroke, StrokeKind::Inside);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(13.0),
            fg,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp.on_hover_text(tooltip)
}

/// Custom painted 76x76 radial progress ring gauge with smooth animated easing.
pub fn radial_ring_gauge(
    ui: &mut Ui,
    theme: &ComputedTheme,
    id_salt: &str,
    pct: u32,
    from_color: Color32,
    to_color: Color32,
    sub_label: &str,
) {
    let size = 82.0;
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }

    let clamped = pct.min(100);
    let anim_pct = ui.ctx().animate_value_with_time(
        ui.make_persistent_id(("radial_ring", id_salt)),
        clamped as f32,
        0.35,
    );

    let painter = ui.painter();
    let center = rect.center();
    let radius = 33.0;
    let stroke_w = 6.0;

    // Background track ring using closed PathShape at the exact same radius (100% aligned with progress arc)
    let track_steps = 72;
    let mut track_pts = Vec::with_capacity(track_steps);
    for i in 0..track_steps {
        let a = TAU * (i as f32 / track_steps as f32);
        track_pts.push(pos2(center.x + radius * a.cos(), center.y + radius * a.sin()));
    }
    painter.add(Shape::Path(PathShape::closed_line(
        track_pts,
        Stroke::new(stroke_w, theme.palette.ring_track),
    )));

    if anim_pct > 0.25 {
        let steps = ((anim_pct / 100.0) * 64.0).ceil().max(8.0) as usize;
        let start_angle = -TAU * 0.25; // 12 o'clock
        let sweep = TAU * (anim_pct / 100.0);
        let end_angle = start_angle + sweep;

        // Rounded start & end caps drawn flush under the arc
        let start_pt = pos2(
            center.x + radius * start_angle.cos(),
            center.y + radius * start_angle.sin(),
        );
        let end_pt = pos2(
            center.x + radius * end_angle.cos(),
            center.y + radius * end_angle.sin(),
        );
        painter.circle_filled(start_pt, stroke_w * 0.5, from_color);
        painter.circle_filled(end_pt, stroke_w * 0.5, to_color);

        // Smooth anti-aliased gradient arc centered on the exact same radius
        let mut pts = Vec::with_capacity(steps + 1);
        for i in 0..=steps {
            let a = start_angle + sweep * (i as f32 / steps as f32);
            pts.push(pos2(center.x + radius * a.cos(), center.y + radius * a.sin()));
        }
        // Group into small smooth polyline chunks (4 steps each) so PathShape miter-joins cleanly
        let chunk = 4usize;
        let mut idx = 0;
        while idx < steps {
            let end = (idx + chunk).min(steps);
            let mid_t = ((idx + end) as f32 * 0.5) / steps as f32;
            let col = lerp_color(from_color, to_color, mid_t);
            painter.add(Shape::Path(PathShape::line(
                pts[idx..=end].to_vec(),
                Stroke::new(stroke_w, col),
            )));
            idx = end;
        }
    }

    painter.text(
        pos2(center.x, center.y - 6.0),
        Align2::CENTER_CENTER,
        format!("{}%", clamped),
        font_semibold(16.5),
        theme.palette.text_primary,
    );
    painter.text(
        pos2(center.x, center.y + 9.5),
        Align2::CENTER_CENTER,
        sub_label.to_ascii_uppercase(),
        font_medium(8.5),
        theme.palette.text_muted,
    );
}

/// Horizontal rounded gradient progress bar (used by Sidebar DRM-Free Goal and ProgressBanner).
pub fn linear_progress_bar(
    ui: &mut Ui,
    theme: &ComputedTheme,
    id_salt: &str,
    fraction: f32,
    from_color: Color32,
    to_color: Color32,
    height: f32,
) {
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let radius = height * 0.5;
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(radius.ceil() as u8),
        theme.palette.bg_track,
    );

    let target = fraction.clamp(0.0, 1.0);
    let frac = ui.ctx().animate_value_with_time(
        ui.make_persistent_id(("linear_prog", id_salt)),
        target,
        0.28,
    );
    if frac > 0.005 {
        let fill_w = (rect.width() * frac).max(height);
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w.min(rect.width()), height));
        paint_horizontal_gradient_rect(ui.painter(), fill_rect, radius, from_color, to_color);
    }
}

pub fn section_label(ui: &mut Ui, theme: &ComputedTheme, text: &str) {
    ui.label(
        RichText::new(text.to_ascii_uppercase())
            .font(font_semibold(10.0))
            .color(theme.palette.text_muted),
    );
}

pub fn legend_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().circle_filled(rect.center(), 3.5, color);
    }
}

pub fn themed_text_input(
    ui: &mut Ui,
    theme: &ComputedTheme,
    value: &mut String,
    hint: &str,
    password: bool,
) -> Response {
    themed_text_input_width(ui, theme, value, hint, password, ui.available_width())
}

pub fn themed_text_input_width(
    ui: &mut Ui,
    theme: &ComputedTheme,
    value: &mut String,
    hint: &str,
    password: bool,
    width: f32,
) -> Response {
    let p = &theme.palette;
    let id = ui.next_auto_id().with("themed_text_input");
    let is_focused = ui.memory(|m| m.has_focus(id));
    let focus_t = ui
        .ctx()
        .animate_bool_with_time(id.with("focus_ring"), is_focused, 0.14);
    let stroke = Stroke::new(
        if focus_t > 0.05 { 1.25_f32 } else { 1.0_f32 },
        lerp_color(p.border, p.border_cyan, focus_t),
    );
    let inner_w = (width - 22.0).max(80.0);
    Frame::new()
        .fill(p.bg_card_elevated)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(9))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(value)
                    .id(id)
                    .frame(false)
                    .font(FontId::proportional(13.0))
                    .hint_text(
                        RichText::new(hint)
                            .font(FontId::proportional(12.5))
                            .color(p.text_muted),
                    )
                    .password(password)
                    .desired_width(inner_w),
            )
        })
        .inner
}

pub fn nav_sidebar_item(
    ui: &mut Ui,
    theme: &ComputedTheme,
    icon: &str,
    label: &str,
    count: usize,
    active: bool,
    badge_accent: Option<(Color32, Color32)>,
) -> Response {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let p = &theme.palette;
        let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
        let active_t = ui
            .ctx()
            .animate_bool_with_time(resp.id.with("active"), active, 0.16);

        // Soft tinted glass pill when active, gentle subtle highlight on hover
        let hover_fill = with_alpha_scale(p.bg_hover_subtle, hover_t);
        let fill = lerp_color(hover_fill, p.cyan_bg, active_t);
        if fill.a() > 0 {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(10), fill);
        }
        if active_t > 0.02 {
            let stroke_col = with_alpha_scale(p.border_cyan, 0.55 * active_t);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(10),
                Stroke::new(1.0_f32, stroke_col),
                StrokeKind::Inside,
            );
            // Soft rounded 3px accent indicator bar on the left edge
            let bar_h = 16.0 * active_t;
            let bar_rect = Rect::from_center_size(
                pos2(rect.left() + 2.5, rect.center().y),
                vec2(3.0, bar_h),
            );
            ui.painter()
                .rect_filled(bar_rect, CornerRadius::same(2), with_alpha_scale(p.cyan, active_t));
        }

        let idle_fg = lerp_color(p.text_secondary, p.text_primary, hover_t);
        let fg = lerp_color(idle_fg, p.text_primary, active_t);
        let icon_fg = lerp_color(
            lerp_color(p.text_muted, p.text_primary, hover_t),
            p.cyan_text,
            active_t,
        );

        // Count pill on right (measure first so label never collides with it)
        let count_str = count.to_string();
        let (b_bg, b_fg) = if active {
            (with_alpha_scale(p.cyan, 0.22), p.cyan_text)
        } else if let Some((abg, afg)) = badge_accent {
            (abg, afg)
        } else {
            (p.bg_badge_neutral, p.text_secondary)
        };
        let galley =
            ui.painter()
                .layout_no_wrap(count_str, FontId::monospace(11.0), b_fg);
        let pill_w = (galley.size().x + 12.0).max(34.0);
        let pill_rect = Rect::from_center_size(
            pos2(rect.right() - 10.0 - pill_w * 0.5, rect.center().y),
            vec2(pill_w, 20.0),
        );

        // Icon + label on left (clipped cleanly before count pill)
        let icon_pos = pos2(rect.left() + 13.0, rect.center().y);
        ui.painter().text(
            icon_pos,
            Align2::LEFT_CENTER,
            icon,
            FontId::proportional(15.0),
            icon_fg,
        );
        let label_font = if active {
            font_semibold(12.5)
        } else {
            font_medium(12.5)
        };
        let label_left = rect.left() + 35.0;
        let label_right = (pill_rect.left() - 6.0).max(label_left + 16.0);
        let label_clip = Rect::from_min_max(
            pos2(label_left, rect.top()),
            pos2(label_right, rect.bottom()),
        );
        ui.painter().with_clip_rect(ui.clip_rect().intersect(label_clip)).text(
            pos2(label_left, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            label_font,
            fg,
        );

        ui.painter()
            .rect_filled(pill_rect, CornerRadius::same(10), b_bg);
        ui.painter().galley(
            pos2(
                pill_rect.center().x - galley.size().x * 0.5,
                pill_rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            b_fg,
        );
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Clean hairline section header for modern dropdown menus.
pub fn dropdown_section_header(ui: &mut Ui, theme: &ComputedTheme, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(
            RichText::new(text.to_ascii_uppercase())
                .font(font_semibold(9.5))
                .color(theme.palette.text_muted),
        );
    });
    ui.add_space(2.0);
}

/// Sleek flat dropdown menu item (borderless by default, soft tinted fill on hover, checkmark when selected).
pub fn dropdown_menu_item(
    ui: &mut Ui,
    theme: &ComputedTheme,
    icon: Option<&str>,
    label: &str,
    selected: bool,
) -> Response {
    let p = &theme.palette;
    let width = ui.available_width().max(182.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 32.0), Sense::click());

    if ui.is_rect_visible(rect) {
        let hover_t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let fill = if selected {
            p.cyan_bg
        } else {
            with_alpha_scale(p.bg_hover_subtle, hover_t)
        };
        if fill.a() > 0 {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), fill);
        }

        let fg = if selected {
            p.cyan_text
        } else {
            lerp_color(p.text_secondary, p.text_primary, hover_t)
        };

        let mut text_x = rect.left() + 10.0;
        if let Some(ic) = icon {
            ui.painter().text(
                pos2(text_x, rect.center().y),
                Align2::LEFT_CENTER,
                ic,
                FontId::proportional(14.5),
                if selected { fg } else { lerp_color(p.text_muted, fg, hover_t) },
            );
            text_x += 24.0;
        }

        ui.painter().text(
            pos2(text_x, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            if selected { font_semibold(12.5) } else { font_medium(12.5) },
            fg,
        );

        if selected {
            ui.painter().text(
                pos2(rect.right() - 10.0, rect.center().y),
                Align2::RIGHT_CENTER,
                egui_phosphor::regular::CHECK,
                FontId::proportional(13.5),
                p.cyan_text,
            );
        }
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Sleek pill dropdown trigger button (matches `filter_pill` 30px height & rounded pill shape).
pub fn pill_dropdown_trigger(
    ui: &mut Ui,
    theme: &ComputedTheme,
    label: &str,
    open: bool,
) -> Response {
    let p = &theme.palette;
    let text_with_caret = format!("{}  {}", label, egui_phosphor::regular::CARET_DOWN);
    let fg = if open { p.cyan_text } else { p.text_primary };
    let galley = ui
        .painter()
        .layout_no_wrap(text_with_caret, font_medium(12.0), fg);
    let desired = vec2((galley.size().x + 24.0).max(126.0), 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let hover_t = ui
            .ctx()
            .animate_bool_with_time(resp.id, open || resp.hovered(), 0.14);
        let fill = lerp_color(p.bg_card_elevated, p.bg_card_hover, hover_t);
        let stroke = if open {
            Stroke::new(1.0_f32, p.border_cyan)
        } else if theme.show_strokes || hover_t > 0.01 {
            let base = if theme.show_strokes {
                p.border
            } else {
                Color32::TRANSPARENT
            };
            Stroke::new(1.0_f32, lerp_color(base, p.border_strong, hover_t))
        } else {
            Stroke::NONE
        };
        ui.painter()
            .rect(rect, CornerRadius::same(15), fill, stroke, StrokeKind::Inside);
        let text_pos = pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

/// Modern animated pill toggle switch (replaces plain OS-style checkboxes in Settings & Theme modals).
pub fn toggle_switch(ui: &mut Ui, theme: &ComputedTheme, on: &mut bool) -> Response {
    let desired = vec2(38.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }

    if ui.is_rect_visible(rect) {
        let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
        let p = &theme.palette;
        let track_col = lerp_color(p.bg_track, p.cyan, how_on);
        let border_col = if *on { p.border_cyan } else { p.border };
        ui.painter().rect(
            rect,
            CornerRadius::same(11),
            track_col,
            Stroke::new(1.0_f32, border_col),
            StrokeKind::Inside,
        );
        let radius = rect.height() * 0.5 - 3.0;
        let cx = egui::lerp((rect.left() + radius + 3.0)..=(rect.right() - radius - 3.0), how_on);
        let knob_col = if *on {
            p.text_on_accent
        } else {
            p.text_primary
        };
        ui.painter()
            .circle_filled(pos2(cx, rect.center().y), radius, knob_col);
    }

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}
