// Legacy modal kept available alongside the side-drawer inspector.
#![allow(dead_code)]

use crate::theme::ComputedTheme;
use crate::ui::modals::modal_shell;
use crate::ui::widgets::{
    dropdown_menu_item, gradient_pill_button, pill_button, pill_dropdown_trigger, themed_text_input,
};
use egui::RichText;
use egui_phosphor::regular as icons;
use keepfree_core::models::{GameRecord, MatchStatus};

#[derive(Default)]
pub struct EditMatchModalState {
    pub game: Option<GameRecord>,
    pub status_choice: Option<MatchStatus>, // None = Auto
    pub gog_url: String,
    pub saving: bool,
    pub error: Option<String>,
}

impl EditMatchModalState {
    pub fn open(&mut self, game: GameRecord) {
        self.status_choice = game.manual_match_override;
        self.gog_url = game
            .manual_gog_url
            .clone()
            .or_else(|| game.gog_url.clone())
            .unwrap_or_default();
        self.saving = false;
        self.error = None;
        self.game = Some(game);
    }

    pub fn close(&mut self) {
        self.game = None;
        self.saving = false;
        self.error = None;
    }
}

pub enum EditMatchAction {
    Save {
        steam_appid: u32,
        status: Option<MatchStatus>,
        gog_url: Option<String>,
    },
    Reset {
        steam_appid: u32,
    },
}

pub fn render_edit_match_modal(
    ctx: &egui::Context,
    theme: &ComputedTheme,
    state: &mut EditMatchModalState,
) -> Option<EditMatchAction> {
    let game = state.game.clone()?;
    let p = &theme.palette;
    let title = format!("Edit GOG Match — {}", game.title);
    let mut ctx_bundle = (state, None::<EditMatchAction>, false);
    let closed_by_shell = modal_shell(
        ctx,
        theme,
        "edit_match_modal",
        icons::LINK,
        &title,
        540.0,
        !ctx_bundle.0.saving,
        &mut ctx_bundle,
        |ui, (state, _, _)| {
            ui.spacing_mut().item_spacing.y = 8.0;

            ui.label(
                RichText::new("GOG Availability Status")
                    .size(12.5)
                    .strong()
                    .color(p.text_primary),
            );
            let selected_text = match state.status_choice {
                None => format!("Auto-detected ({})", game.raw_match_status.as_str()),
                Some(MatchStatus::Exact) => "Manual: Exact Match (Available on GOG)".into(),
                Some(MatchStatus::EditionOrBundle) => {
                    "Manual: Edition / Bundle (Available on GOG)".into()
                }
                Some(MatchStatus::NeedsReview) => "Manual: Needs Review".into(),
                Some(MatchStatus::Unavailable) => {
                    "Manual: Unavailable (Not on GOG / Wrong Match)".into()
                }
            };

            let popup_id = ui.make_persistent_id("edit_match_status_popup");
            let is_open = ui.memory(|m| m.is_popup_open(popup_id));
            let trigger = pill_dropdown_trigger(ui, theme, &selected_text, is_open);
            if trigger.clicked() {
                ui.memory_mut(|m| m.toggle_popup(popup_id));
            }
            egui::popup_below_widget(
                ui,
                popup_id,
                &trigger,
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_min_width(360.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let options = [
                        (
                            None,
                            format!("Auto-detected ({})", game.raw_match_status.as_str()),
                        ),
                        (
                            Some(MatchStatus::Exact),
                            "Manual: Exact Match (Available on GOG)".to_string(),
                        ),
                        (
                            Some(MatchStatus::EditionOrBundle),
                            "Manual: Edition / Bundle (Available on GOG)".to_string(),
                        ),
                        (
                            Some(MatchStatus::NeedsReview),
                            "Manual: Needs Review".to_string(),
                        ),
                        (
                            Some(MatchStatus::Unavailable),
                            "Manual: Unavailable (Not on GOG / Wrong Match)".to_string(),
                        ),
                    ];
                    for (opt, label) in options {
                        if dropdown_menu_item(ui, theme, None, &label, state.status_choice == opt)
                            .clicked()
                        {
                            state.status_choice = opt;
                        }
                    }
                },
            );

            ui.label(
                RichText::new("Overrides persist across future library syncs.")
                    .size(11.5)
                    .color(p.text_muted),
            );

            ui.add_space(6.0);
            ui.label(
                RichText::new("GOG Store URL (Optional)")
                    .size(12.5)
                    .strong()
                    .color(p.text_primary),
            );
            themed_text_input(
                ui,
                theme,
                &mut state.gog_url,
                "https://www.gog.com/en/game/...",
                false,
            );
            ui.label(
                RichText::new(
                    "Paste a direct GOG store link if automatic search missed an alternate title or regional edition.",
                )
                .size(11.5)
                .color(p.text_muted),
            );

            if let Some(ref err) = state.error {
                ui.add_space(4.0);
                ui.label(RichText::new(err).size(12.0).color(p.danger_text));
            }
        },
        |ui, (state, action, close_clicked)| {
            ui.horizontal(|ui| {
                if pill_button(
                    ui,
                    theme,
                    &format!("{} Reset to Auto", icons::ARROW_COUNTER_CLOCKWISE),
                    !state.saving,
                )
                .clicked()
                {
                    state.saving = true;
                    state.error = None;
                    *action = Some(EditMatchAction::Reset {
                        steam_appid: game.steam_appid,
                    });
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if gradient_pill_button(
                        ui,
                        theme,
                        if state.saving {
                            "Saving..."
                        } else {
                            "Save Override"
                        },
                        !state.saving,
                    )
                    .clicked()
                    {
                        state.saving = true;
                        state.error = None;
                        let trimmed = state.gog_url.trim().to_string();
                        *action = Some(EditMatchAction::Save {
                            steam_appid: game.steam_appid,
                            status: state.status_choice,
                            gog_url: if trimmed.is_empty() {
                                None
                            } else {
                                Some(trimmed)
                            },
                        });
                    }
                    if pill_button(ui, theme, "Cancel", !state.saving).clicked() {
                        *close_clicked = true;
                    }
                });
            });
        },
    );

    let (state, action, close_clicked) = ctx_bundle;
    if closed_by_shell || close_clicked {
        state.close();
    }

    action
}
