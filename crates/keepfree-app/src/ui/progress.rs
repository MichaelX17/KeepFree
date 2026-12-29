use crate::theme::ComputedTheme;
use crate::ui::widgets::linear_progress_bar;
use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use keepfree_core::models::SyncProgressEvent;

pub fn render_progress_banner(
    ui: &mut Ui,
    theme: &ComputedTheme,
    syncing: bool,
    progress: Option<&SyncProgressEvent>,
    fallback: Option<&str>,
) {
    if !syncing {
        return;
    }
    let p = &theme.palette;

    let (frac, message) = match progress {
        Some(ev) => {
            let f = if ev.total > 0 {
                (ev.current as f32 / ev.total as f32).clamp(0.04, 1.0)
            } else {
                0.15
            };
            let msg = match &ev.current_title {
                Some(title) if !title.is_empty() => format!("{} — {}", ev.message, title),
                _ => ev.message.clone(),
            };
            (f, msg)
        }
        None => (
            0.12,
            fallback.unwrap_or("Syncing library...").to_string(),
        ),
    };

    Frame::new()
        .fill(p.bg_card)
        .stroke(Stroke::new(1.0_f32, p.border_cyan))
        .shadow(theme.soft_card_shadow())
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(14.0).color(p.cyan));
                ui.add_space(6.0);
                let label_w = (ui.available_width() * 0.45).clamp(180.0, 420.0);
                ui.add_sized(
                    [label_w, 18.0],
                    egui::Label::new(
                        RichText::new(&message).size(12.0).color(p.text_secondary),
                    )
                    .truncate(),
                )
                .on_hover_text(&message);
                ui.add_space(8.0);
                linear_progress_bar(ui, theme, "sync_progress", frac, p.magenta, p.cyan, 7.0);
            });
        });
}
