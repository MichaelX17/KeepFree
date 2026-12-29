use crate::currency::format_price;
use crate::theme::{font_mono_medium, font_semibold, ComputedTheme};
use crate::ui::widgets::{
    badge, dropdown_menu_item, gradient_pill_button, inset_frame, pill_button, pill_button_colored,
    pill_dropdown_trigger, themed_text_input,
};
use egui::{Grid, Key, RichText, ScrollArea, Ui};
use egui_phosphor::regular as icons;
use keepfree_core::models::{AchievementPlatform, GameRecord, MatchStatus};
use keepfree_core::service::validate_external_store_url;

#[derive(Default)]
pub struct InspectorState {
    pub game: Option<GameRecord>,
    pub status_choice: Option<MatchStatus>,
    pub gog_url: String,
    pub saving: bool,
    pub error: Option<String>,
    pub confirm_reset_until: Option<f64>,
}

impl InspectorState {
    pub fn open(&mut self, game: GameRecord) {
        self.status_choice = game.manual_match_override;
        self.gog_url = game
            .manual_gog_url
            .clone()
            .or_else(|| game.gog_url.clone())
            .unwrap_or_default();
        self.saving = false;
        self.error = None;
        self.confirm_reset_until = None;
        self.game = Some(game);
    }

    pub fn close(&mut self) {
        self.game = None;
        self.saving = false;
        self.error = None;
        self.confirm_reset_until = None;
    }

    pub fn sync_from_games(&mut self, games: &[GameRecord]) {
        if let Some(ref current) = self.game {
            let appid = current.steam_appid;
            if let Some(updated) = games.iter().find(|g| g.steam_appid == appid) {
                self.game = Some(updated.clone());
            }
        }
    }
}

pub enum InspectorAction {
    Save {
        steam_appid: u32,
        status: Option<MatchStatus>,
        gog_url: Option<String>,
    },
    Reset {
        steam_appid: u32,
    },
    OpenExternal(String),
    OpenAchievements {
        platform: AchievementPlatform,
        game: Box<GameRecord>,
    },
}

pub fn render_inspector_panel(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut InspectorState,
) -> Option<InspectorAction> {
    let game = state.game.clone()?;
    let p = &theme.palette;
    let mut action: Option<InspectorAction> = None;
    let mut should_close = false;

    // Header
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("{} Match Inspector", icons::SLIDERS_HORIZONTAL))
                .font(font_semibold(14.0))
                .color(p.text_primary),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new(icons::X).size(14.0).color(p.text_secondary))
                        .frame(false),
                )
                .on_hover_text("Close Inspector")
                .clicked()
            {
                should_close = true;
            }
        });
    });

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(8.0);

    ScrollArea::vertical()
        .id_salt("inspector_body_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;

            // Game title & quick status badges
            ui.label(
                RichText::new(&game.title)
                    .font(font_semibold(15.5))
                    .color(p.text_primary),
            );

            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
                let (bg, fg, border) = match game.match_status {
                    MatchStatus::Exact => (p.emerald_bg, p.emerald_text, Some(p.emerald_border)),
                    MatchStatus::EditionOrBundle => (p.cyan_bg, p.cyan_text, Some(p.border_cyan)),
                    MatchStatus::NeedsReview => (p.amber_bg, p.amber_text, None),
                    MatchStatus::Unavailable => (p.bg_badge_neutral, p.text_muted, None),
                };
                badge(ui, game.match_status.as_str(), bg, fg, border);
                if game.owned_on_gog {
                    badge(
                        ui,
                        "Owned on GOG",
                        p.gog_owned_bg,
                        p.gog_owned_text,
                        Some(p.gog_owned_border),
                    );
                }
                if game.skipped {
                    badge(ui, "Skipped", p.bg_badge_neutral, p.text_muted, None);
                }
            });

            // 2-column Metadata Grid (AGENTS.md §5)
            inset_frame(theme).show(ui, |ui| {
                ui.set_width(ui.available_width());
                Grid::new("inspector_meta_grid")
                    .num_columns(2)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Steam AppID").size(12.0).color(p.text_muted));
                        ui.label(
                            RichText::new(game.steam_appid.to_string())
                                .monospace()
                                .size(12.0)
                                .color(p.text_primary),
                        );
                        ui.end_row();

                        if let Some(year) = game.gog_release_year.or(game.steam_release_year) {
                            ui.label(RichText::new("Release Year").size(12.0).color(p.text_muted));
                            ui.label(
                                RichText::new(year.to_string())
                                    .monospace()
                                    .size(12.0)
                                    .color(p.text_primary),
                            );
                            ui.end_row();
                        }

                        if game.playtime_minutes > 0 {
                            ui.label(RichText::new("Playtime").size(12.0).color(p.text_muted));
                            ui.label(
                                RichText::new(format!("{:.1} hrs", game.playtime_minutes as f64 / 60.0))
                                    .monospace()
                                    .size(12.0)
                                    .color(p.text_primary),
                            );
                            ui.end_row();
                        }

                        if let Some(ref gog_title) = game.gog_title {
                            ui.label(RichText::new("GOG Title").size(12.0).color(p.text_muted));
                            ui.add(
                                egui::Label::new(
                                    RichText::new(gog_title).size(12.0).color(p.text_primary),
                                )
                                .wrap(),
                            );
                            ui.end_row();
                        }

                        if let Some(price) = game.gog_final_price {
                            ui.label(RichText::new("GOG Price").size(12.0).color(p.text_muted));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                let price_str = format_price(price, game.gog_currency.as_deref());
                                ui.label(
                                    RichText::new(price_str)
                                        .font(font_mono_medium(12.0))
                                        .color(p.emerald_text),
                                );
                                if let Some(disc) = game.gog_discount_percent.filter(|&d| d > 0) {
                                    badge(
                                        ui,
                                        &format!("-{}%", disc),
                                        p.magenta_bg,
                                        p.magenta_text,
                                        None,
                                    );
                                }
                            });
                            ui.end_row();
                        }

                        if game.should_show_steam_price()
                            && (game.steam_is_free || game.steam_final_price.is_some())
                        {
                            ui.label(RichText::new("Steam Price").size(12.0).color(p.text_muted));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if game.steam_is_free {
                                    badge(ui, "Free", p.emerald_bg, p.emerald_text, None);
                                } else if let Some(price) = game.steam_final_price {
                                    let price_str =
                                        format_price(price, game.steam_currency.as_deref());
                                    ui.label(
                                        RichText::new(price_str)
                                            .font(font_mono_medium(12.0))
                                            .color(p.steam_text),
                                    );
                                    if let Some(base) = game.steam_base_price {
                                        if base > price {
                                            ui.label(
                                                RichText::new(format_price(
                                                    base,
                                                    game.steam_currency.as_deref(),
                                                ))
                                                .monospace()
                                                .size(11.0)
                                                .strikethrough()
                                                .color(p.text_muted),
                                            );
                                        }
                                    }
                                    if let Some(disc) =
                                        game.steam_discount_percent.filter(|&d| d > 0)
                                    {
                                        badge(
                                            ui,
                                            &format!("-{}%", disc),
                                            p.steam_bg,
                                            p.steam_text,
                                            None,
                                        );
                                    }
                                }
                            });
                            ui.end_row();
                        }

                        if let Some(ref reason) = game.match_reason {
                            if !reason.is_empty() {
                                ui.label(RichText::new("Match Reason").size(12.0).color(p.text_muted));
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(reason)
                                            .size(11.5)
                                            .color(p.text_secondary),
                                    )
                                    .wrap(),
                                );
                                ui.end_row();
                            }
                        }
                    });
            });

            // Quick store links
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 6.0);
                let steam_url = format!("https://store.steampowered.com/app/{}", game.steam_appid);
                if pill_button(ui, theme, &format!("{} Steam Store", icons::ARROW_SQUARE_OUT), true)
                    .clicked()
                {
                    action = Some(InspectorAction::OpenExternal(steam_url));
                }
                if let Some(ref url) = game.gog_url {
                    if pill_button(
                        ui,
                        theme,
                        &format!("{} GOG Store", icons::ARROW_SQUARE_OUT),
                        true,
                    )
                    .clicked()
                    {
                        action = Some(InspectorAction::OpenExternal(url.clone()));
                    }
                }
                if game.owned_on_steam
                    && game.is_real_steam_game()
                    && pill_button(
                        ui,
                        theme,
                        &format!("{} Steam Achievements", icons::TROPHY),
                        true,
                    )
                    .clicked()
                {
                    action = Some(InspectorAction::OpenAchievements {
                        platform: AchievementPlatform::Steam,
                        game: Box::new(game.clone()),
                    });
                }
                if game.owned_on_gog
                    && game.effective_gog_achievement_id().is_some()
                    && pill_button(
                        ui,
                        theme,
                        &format!("{} GOG Achievements", icons::TROPHY),
                        true,
                    )
                    .clicked()
                {
                    action = Some(InspectorAction::OpenAchievements {
                        platform: AchievementPlatform::Gog,
                        game: Box::new(game.clone()),
                    });
                }
            });

            ui.separator();

            // Match override form
            ui.label(
                RichText::new("GOG Availability Override")
                    .size(12.5)
                    .strong()
                    .color(p.text_primary),
            );

            let selected_text = match state.status_choice {
                None => format!("Auto ({})", game.raw_match_status.as_str()),
                Some(MatchStatus::Exact) => "Manual: Exact Match".into(),
                Some(MatchStatus::EditionOrBundle) => "Manual: Edition / Bundle".into(),
                Some(MatchStatus::NeedsReview) => "Manual: Needs Review".into(),
                Some(MatchStatus::Unavailable) => "Manual: Unavailable".into(),
            };

            let popup_id = ui.make_persistent_id("inspector_status_popup");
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
                    ui.set_min_width(240.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let options = [
                        (None, format!("Auto ({})", game.raw_match_status.as_str())),
                        (Some(MatchStatus::Exact), "Manual: Exact Match".to_string()),
                        (
                            Some(MatchStatus::EditionOrBundle),
                            "Manual: Edition / Bundle".to_string(),
                        ),
                        (
                            Some(MatchStatus::NeedsReview),
                            "Manual: Needs Review".to_string(),
                        ),
                        (
                            Some(MatchStatus::Unavailable),
                            "Manual: Unavailable".to_string(),
                        ),
                    ];
                    for (idx, (opt, label)) in options.into_iter().enumerate() {
                        ui.push_id(idx, |ui| {
                            if dropdown_menu_item(
                                ui,
                                theme,
                                None,
                                &label,
                                state.status_choice == opt,
                            )
                            .clicked()
                            {
                                state.status_choice = opt;
                            }
                        });
                    }
                },
            );

            ui.label(
                RichText::new("GOG Store URL (Optional)")
                    .size(12.5)
                    .strong()
                    .color(p.text_primary),
            );
            let url_resp = themed_text_input(
                ui,
                theme,
                &mut state.gog_url,
                "https://www.gog.com/en/game/...",
                false,
            );

            // Inline URL validation
            let trimmed_url = state.gog_url.trim();
            let url_valid = trimmed_url.is_empty() || validate_external_store_url(trimmed_url).is_ok();
            if !url_valid {
                ui.label(
                    RichText::new("Enter a valid https://www.gog.com/... or Steam store URL.")
                        .size(11.5)
                        .color(p.danger_text),
                );
            }

            if let Some(ref err) = state.error {
                ui.label(RichText::new(err).size(12.0).color(p.danger_text));
            }

            let submit_by_enter = url_resp.lost_focus()
                && ui.input(|i| i.key_pressed(Key::Enter))
                && url_valid
                && !state.saving;

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if submit_by_enter
                    || gradient_pill_button(
                        ui,
                        theme,
                        if state.saving {
                            "Saving..."
                        } else {
                            "Save Override"
                        },
                        !state.saving && url_valid,
                    )
                    .clicked()
                {
                    state.saving = true;
                    state.error = None;
                    action = Some(InspectorAction::Save {
                        steam_appid: game.steam_appid,
                        status: state.status_choice,
                        gog_url: if trimmed_url.is_empty() {
                            None
                        } else {
                            Some(trimmed_url.to_string())
                        },
                    });
                }

                // Two-step confirmation for Reset to Auto
                let now = ui.input(|i| i.time);
                let armed = state
                    .confirm_reset_until
                    .is_some_and(|until| now < until);
                if !armed {
                    state.confirm_reset_until = None;
                }
                let reset_label = if armed {
                    format!("{} Confirm Reset?", icons::WARNING)
                } else {
                    format!("{} Reset", icons::ARROW_COUNTER_CLOCKWISE)
                };
                if pill_button_colored(
                    ui,
                    theme,
                    &reset_label,
                    if armed { p.danger_text } else { p.text_secondary },
                    !state.saving,
                )
                .on_hover_text("Clear manual status override and custom GOG URL")
                .clicked()
                {
                    if armed {
                        state.confirm_reset_until = None;
                        state.saving = true;
                        state.error = None;
                        action = Some(InspectorAction::Reset {
                            steam_appid: game.steam_appid,
                        });
                    } else {
                        state.confirm_reset_until = Some(now + 4.5);
                    }
                }
            });
        });

    if should_close {
        state.close();
    }

    action
}
