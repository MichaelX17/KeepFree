pub mod edit_match;
pub mod paste;
pub mod settings;
pub mod theme;

use crate::theme::{font_semibold, ComputedTheme};
use egui::{Align2, Area, CornerRadius, Frame, Id, Key, Margin, Order, RichText, Sense, Ui};
use egui_phosphor::regular as icons;

/// Render a centered modal dialog with a dimmed backdrop, Escape-to-close, header, body, and footer.
/// Returns `true` if the user requested closing the modal via Escape or the X button.
/// Clicking outside on the backdrop is intentionally blocked and does not close the modal.
// Modal shell takes layout metadata plus body/footer closures in one call.
#[allow(clippy::too_many_arguments)]
pub fn modal_shell<S>(
    ctx: &egui::Context,
    theme: &ComputedTheme,
    id: &str,
    icon: &str,
    title: &str,
    width: f32,
    can_close: bool,
    state: &mut S,
    body: impl FnOnce(&mut Ui, &mut S),
    footer: impl FnOnce(&mut Ui, &mut S),
) -> bool {
    let mut should_close = false;
    let p = &theme.palette;

    if can_close
        && !ctx.memory(|m| m.any_popup_open())
        && ctx.input(|i| i.key_pressed(Key::Escape))
    {
        should_close = true;
    }

    let screen = ctx.screen_rect();
    // Dimmed backdrop layer (intercepts background clicks without closing the modal)
    Area::new(Id::new((id, "backdrop")))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let _ = ui.allocate_response(screen.size(), Sense::click());
            ui.painter()
                .rect_filled(screen, CornerRadius::ZERO, p.bg_backdrop);
        });

    let max_h = (screen.height() - 48.0).max(320.0);
    let modal_w = width.min((screen.width() - 32.0).max(300.0));
    let content_w = (modal_w - 40.0).max(220.0);

    Area::new(Id::new((id, "dialog")))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            Frame::new()
                .fill(p.bg_card)
                .stroke(theme.card_stroke())
                .corner_radius(CornerRadius::same(14))
                .shadow(theme.card_shadow())
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_min_width(modal_w);
                    ui.set_max_width(modal_w);
                    ui.set_max_height(max_h);
                    ui.spacing_mut().item_spacing.y = 0.0;

                    // Header
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 16))
                        .show(ui, |ui| {
                            ui.set_min_width(content_w);
                            ui.set_max_width(content_w);
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(icon).size(17.0).color(p.cyan_text));
                                ui.label(
                                    RichText::new(title)
                                        .font(font_semibold(15.5))
                                        .color(p.text_primary),
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let (btn_rect, btn_resp) = ui.allocate_exact_size(
                                            egui::vec2(28.0, 28.0),
                                            if can_close {
                                                Sense::click()
                                            } else {
                                                Sense::hover()
                                            },
                                        );
                                        if ui.is_rect_visible(btn_rect) {
                                            if can_close && btn_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    btn_rect,
                                                    CornerRadius::same(8),
                                                    p.bg_hover_subtle,
                                                );
                                            }
                                            let col = if !can_close {
                                                p.text_muted
                                            } else if btn_resp.hovered() {
                                                p.text_primary
                                            } else {
                                                p.text_secondary
                                            };
                                            ui.painter().text(
                                                btn_rect.center(),
                                                Align2::CENTER_CENTER,
                                                icons::X,
                                                egui::FontId::proportional(14.5),
                                                col,
                                            );
                                        }
                                        if can_close && btn_resp.hovered() {
                                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                        }
                                        if can_close && btn_resp.clicked() {
                                            should_close = true;
                                        }
                                    },
                                );
                            });
                        });

                    ui.separator();

                    // Scrollable body
                    let body_max_h = (max_h - 116.0).max(160.0);
                    egui::ScrollArea::vertical()
                        .id_salt((id, "body_scroll"))
                        .max_height(body_max_h)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            Frame::new()
                                .inner_margin(Margin::symmetric(20, 16))
                                .show(ui, |ui| {
                                    let body_w = ui.available_width().min(content_w).max(200.0);
                                    ui.set_min_width(body_w);
                                    ui.set_max_width(body_w);
                                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                    body(ui, state);
                                });
                        });

                    ui.separator();

                    // Footer
                    Frame::new()
                        .inner_margin(Margin::symmetric(20, 12))
                        .show(ui, |ui| {
                            ui.set_min_width(content_w);
                            ui.set_max_width(content_w);
                            ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                            footer(ui, state);
                        });
                });
        });

    should_close
}
