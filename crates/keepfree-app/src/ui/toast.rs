// Custom fallback toast renderer kept alongside egui-notify Toasts.
#![allow(dead_code)]

use crate::theme::ComputedTheme;
use egui::{Align2, Area, CornerRadius, Frame, Margin, Order, RichText, Stroke};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub kind: ToastKind,
    pub created_at: Instant,
}

impl Toast {
    pub fn new(message: impl Into<String>, kind: ToastKind) -> Self {
        Self {
            message: message.into(),
            kind,
            created_at: Instant::now(),
        }
    }

    pub fn is_expired(&self) -> bool {
        self.created_at.elapsed() >= Duration::from_millis(4500)
    }
}

pub fn render_toast(ctx: &egui::Context, theme: &ComputedTheme, toast: &mut Option<Toast>) {
    let Some(t) = toast.as_ref() else { return };
    if t.is_expired() {
        *toast = None;
        return;
    }

    // Request a repaint once the toast expires so it disappears cleanly
    let remaining = Duration::from_millis(4500).saturating_sub(t.created_at.elapsed());
    ctx.request_repaint_after(remaining);

    let p = &theme.palette;
    let border_col = match t.kind {
        ToastKind::Success => p.border_cyan,
        ToastKind::Error => p.danger_border,
    };
    let text_col = match t.kind {
        ToastKind::Success => p.text_primary,
        ToastKind::Error => p.danger_text,
    };

    let mut dismiss = false;
    Area::new(egui::Id::new("keepfree_toast_overlay"))
        .order(Order::Foreground)
        .anchor(Align2::RIGHT_BOTTOM, [-20.0, -20.0])
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.bg_card_elevated)
                .stroke(Stroke::new(1.0_f32, border_col))
                .corner_radius(CornerRadius::same(14))
                .shadow(theme.card_shadow())
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.set_max_width(460.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&t.message).size(12.5).color(text_col));
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(egui_phosphor::regular::X)
                                        .size(12.0)
                                        .color(p.text_muted),
                                )
                                .frame(false),
                            )
                            .clicked()
                        {
                            dismiss = true;
                        }
                    });
                });
        });
    if dismiss {
        *toast = None;
    }
}
