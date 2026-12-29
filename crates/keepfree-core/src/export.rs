use crate::models::{ExportFormat, GameRecord};
use chrono::Utc;
use serde::Serialize;
use std::path::Path;

pub fn format_txt_report(games: &[GameRecord]) -> String {
    let mut gog_owned: Vec<&GameRecord> = Vec::new();
    let mut gog_wishlist: Vec<&GameRecord> = Vec::new();
    let mut non_gog_owned: Vec<&GameRecord> = Vec::new();
    let mut non_gog_wishlist: Vec<&GameRecord> = Vec::new();
    let mut gog_only_owned: Vec<&GameRecord> = Vec::new();

    for g in games {
        let is_gog = g.match_status.is_gog_available();
        if g.owned_on_steam {
            if is_gog {
                gog_owned.push(g);
            } else {
                non_gog_owned.push(g);
            }
        } else if g.on_wishlist || g.on_gog_wishlist {
            if is_gog {
                gog_wishlist.push(g);
            } else {
                non_gog_wishlist.push(g);
            }
        } else if g.owned_on_gog {
            gog_only_owned.push(g);
        }
    }

    let sort_by_title = |a: &&GameRecord, b: &&GameRecord| {
        a.title.to_lowercase().cmp(&b.title.to_lowercase())
    };
    gog_owned.sort_by(sort_by_title);
    gog_wishlist.sort_by(sort_by_title);
    non_gog_owned.sort_by(sort_by_title);
    non_gog_wishlist.sort_by(sort_by_title);
    gog_only_owned.sort_by(sort_by_title);

    let mut out = String::new();
    out.push_str("========================================================================\n");
    out.push_str("  KEEPFREE — STEAM / GOG DRM-FREE MIGRATION REPORT\n");
    out.push_str(&format!(
        "  Generated: {}\n",
        Utc::now().format("%Y-%m-%d %H:%M UTC")
    ));
    out.push_str(&format!(
        "  Total Games: {} | GOG Owned: {} | GOG Wishlist: {} | Non-GOG Owned: {} | Non-GOG Wishlist: {}\n",
        games.len(),
        gog_owned.len(),
        gog_wishlist.len(),
        non_gog_owned.len(),
        non_gog_wishlist.len()
    ));
    out.push_str("========================================================================\n\n");

    write_txt_section(&mut out, "1. GOG Available — Owned on Steam", &gog_owned, true);
    write_txt_section(
        &mut out,
        "2. GOG Available — Unowned / Wishlist",
        &gog_wishlist,
        true,
    );
    write_txt_section(
        &mut out,
        "3. Non-GOG / Steam-Only — Owned on Steam",
        &non_gog_owned,
        false,
    );
    write_txt_section(
        &mut out,
        "4. Non-GOG / Steam-Only — Unowned / Wishlist",
        &non_gog_wishlist,
        false,
    );
    if !gog_only_owned.is_empty() {
        write_txt_section(
            &mut out,
            "5. GOG-Only — Owned on GOG (Not on Steam)",
            &gog_only_owned,
            true,
        );
    }

    out
}

fn write_txt_section(out: &mut String, heading: &str, list: &[&GameRecord], include_gog: bool) {
    out.push_str(&format!("## {} ({})\n", heading, list.len()));
    out.push_str(&"-".repeat(72));
    out.push('\n');

    if list.is_empty() {
        out.push_str("  (None)\n\n");
        return;
    }

    for g in list {
        let mut tags = Vec::new();
        if let Some(yr) = g.steam_release_year {
            tags.push(format!("{}", yr));
        }
        if g.playtime_minutes > 0 {
            tags.push(format!("{:.1}h played", g.playtime_minutes as f64 / 60.0));
        }
        if g.owned_on_gog {
            tags.push("OWNED ON GOG".to_string());
        }
        if g.skipped {
            tags.push("SKIPPED".to_string());
        }
        if g.on_gog_wishlist {
            tags.push("ON GOG WISHLIST".to_string());
        }
        if include_gog {
            if g.gog_coming_soon {
                tags.push("Coming Soon".to_string());
            } else if let Some(final_p) = g.gog_final_price {
                let currency = g.gog_currency.as_deref().unwrap_or("USD");
                if let Some(disc) = g.gog_discount_percent {
                    if disc > 0 {
                        tags.push(format!("{} {:.2} (-{}%)", currency, final_p, disc));
                    } else {
                        tags.push(format!("{} {:.2}", currency, final_p));
                    }
                } else {
                    tags.push(format!("{} {:.2}", currency, final_p));
                }
            }
            if let Some(ref gog_title) = g.gog_title {
                if gog_title.to_lowercase() != g.title.to_lowercase() {
                    tags.push(format!("GOG: {}", gog_title));
                }
            }
        } else if g.match_status == crate::models::MatchStatus::NeedsReview {
            tags.push("Needs Review".to_string());
        }

        if g.should_show_steam_price() {
            if g.steam_is_free {
                tags.push("Steam: Free".to_string());
            } else if let Some(final_p) = g.steam_final_price {
                let currency = g.steam_currency.as_deref().unwrap_or("USD");
                if let Some(disc) = g.steam_discount_percent.filter(|&d| d > 0) {
                    tags.push(format!("Steam: {} {:.2} (-{}%)", currency, final_p, disc));
                } else {
                    tags.push(format!("Steam: {} {:.2}", currency, final_p));
                }
            }
        }

        let tag_str = if tags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", tags.join(" | "))
        };

        out.push_str(&format!("- {}{}\n", g.title, tag_str));
        if include_gog {
            if let Some(ref url) = g.gog_url {
                out.push_str(&format!("    GOG: {}\n", url));
            }
        }
    }
    out.push('\n');
}

/// Neutralize spreadsheet formula injection in CSV cells.
fn sanitize_csv_cell(value: &str) -> String {
    let trimmed = value.trim_start_matches(' ');
    if matches!(
        trimmed.as_bytes().first(),
        Some(b'=' | b'+' | b'-' | b'@' | b'\t' | b'\r')
    ) || matches!(value.as_bytes().first(), Some(b'\t' | b'\r'))
    {
        format!("'{}", value)
    } else {
        value.to_string()
    }
}

pub fn format_csv_report(games: &[GameRecord]) -> Result<String, String> {
    let mut wtr = csv::Writer::from_writer(Vec::new());
    wtr.write_record([
        "steam_appid",
        "title",
        "owned_on_steam",
        "on_wishlist",
        "playtime_hours",
        "steam_release_year",
        "match_status",
        "gog_title",
        "gog_url",
        "gog_release_year",
        "gog_coming_soon",
        "gog_base_price",
        "gog_final_price",
        "gog_discount_percent",
        "gog_currency",
        "steam_base_price",
        "steam_final_price",
        "steam_discount_percent",
        "steam_currency",
        "steam_is_free",
        "owned_on_gog",
        "on_gog_wishlist",
        "skipped",
        "match_reason",
    ])
    .map_err(|e| e.to_string())?;

    for g in games {
        wtr.write_record([
            g.steam_appid.to_string(),
            sanitize_csv_cell(&g.title),
            g.owned_on_steam.to_string(),
            g.on_wishlist.to_string(),
            format!("{:.2}", g.playtime_minutes as f64 / 60.0),
            g.steam_release_year.map_or(String::new(), |y| y.to_string()),
            g.match_status.as_str().to_string(),
            sanitize_csv_cell(g.gog_title.as_deref().unwrap_or("")),
            sanitize_csv_cell(g.gog_url.as_deref().unwrap_or("")),
            g.gog_release_year.map_or(String::new(), |y| y.to_string()),
            g.gog_coming_soon.to_string(),
            g.gog_base_price
                .map_or(String::new(), |p| format!("{:.2}", p)),
            g.gog_final_price
                .map_or(String::new(), |p| format!("{:.2}", p)),
            g.gog_discount_percent
                .map_or(String::new(), |d| d.to_string()),
            sanitize_csv_cell(g.gog_currency.as_deref().unwrap_or("")),
            g.steam_base_price
                .map_or(String::new(), |p| format!("{:.2}", p)),
            g.steam_final_price
                .map_or(String::new(), |p| format!("{:.2}", p)),
            g.steam_discount_percent
                .map_or(String::new(), |d| d.to_string()),
            sanitize_csv_cell(g.steam_currency.as_deref().unwrap_or("")),
            g.steam_is_free.to_string(),
            g.owned_on_gog.to_string(),
            g.on_gog_wishlist.to_string(),
            g.skipped.to_string(),
            sanitize_csv_cell(g.match_reason.as_deref().unwrap_or("")),
        ])
        .map_err(|e| e.to_string())?;
    }

    let bytes = wtr.into_inner().map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonExportPayload<'a> {
    generated_at: String,
    total_games: usize,
    games: &'a [GameRecord],
}

pub fn format_json_report(games: &[GameRecord]) -> Result<String, String> {
    let payload = JsonExportPayload {
        generated_at: Utc::now().to_rfc3339(),
        total_games: games.len(),
        games,
    };
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

pub fn write_export_file(
    path: &Path,
    format: ExportFormat,
    games: &[GameRecord],
) -> Result<(), String> {
    let content = match format {
        ExportFormat::Txt => format_txt_report(games),
        ExportFormat::Csv => format_csv_report(games)?,
        ExportFormat::Json => format_json_report(games)?,
    };
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create export directory: {}", e))?;
    }
    std::fs::write(path, content).map_err(|e| format!("Failed to write export file: {}", e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::MatchStatus;

    fn sample_game(
        appid: u32,
        title: &str,
        owned: bool,
        wishlist: bool,
        status: MatchStatus,
    ) -> GameRecord {
        GameRecord {
            steam_appid: appid,
            title: title.to_string(),
            owned_on_steam: owned,
            on_wishlist: wishlist,
            on_gog_wishlist: false,
            playtime_minutes: 120,
            steam_release_year: Some(2019),
            steam_source: "api".to_string(),
            steam_base_price: None,
            steam_final_price: None,
            steam_discount_percent: None,
            steam_currency: None,
            steam_is_free: false,
            steam_discount_end_at: None,
            gog_id: if status.is_gog_available() {
                Some("1".to_string())
            } else {
                None
            },
            gog_title: if status.is_gog_available() {
                Some(title.to_string())
            } else {
                None
            },
            gog_slug: Some("slug".to_string()),
            gog_url: if status.is_gog_available() {
                Some("https://www.gog.com/en/game/slug".to_string())
            } else {
                None
            },
            gog_release_year: Some(2019),
            gog_coming_soon: false,
            gog_base_price: Some(29.99),
            gog_final_price: Some(14.99),
            gog_discount_percent: Some(50),
            gog_currency: Some("USD".to_string()),
            raw_match_status: status,
            match_status: status,
            match_reason: None,
            manual_match_override: None,
            owned_on_gog_auto: false,
            manual_owned_on_gog: None,
            owned_on_gog: false,
            owned_gog_id: None,
            skipped: false,
            manual_gog_url: None,
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn test_txt_export_four_subsections() {
        let games = vec![
            sample_game(1, "Hollow Knight", true, false, MatchStatus::Exact),
            sample_game(2, "Cyberpunk 2077", false, true, MatchStatus::EditionOrBundle),
            sample_game(3, "Half-Life 2", true, false, MatchStatus::Unavailable),
            sample_game(4, "Resident Evil 4", false, true, MatchStatus::Unavailable),
        ];

        let txt = format_txt_report(&games);
        let idx1 = txt.find("1. GOG Available — Owned on Steam (1)").unwrap();
        let idx2 = txt
            .find("2. GOG Available — Unowned / Wishlist (1)")
            .unwrap();
        let idx3 = txt
            .find("3. Non-GOG / Steam-Only — Owned on Steam (1)")
            .unwrap();
        let idx4 = txt
            .find("4. Non-GOG / Steam-Only — Unowned / Wishlist (1)")
            .unwrap();

        assert!(idx1 < idx2 && idx2 < idx3 && idx3 < idx4);
        assert!(txt[idx1..idx2].contains("Hollow Knight"));
        assert!(txt[idx2..idx3].contains("Cyberpunk 2077"));
        assert!(txt[idx3..idx4].contains("Half-Life 2"));
        assert!(txt[idx4..].contains("Resident Evil 4"));
    }

    #[test]
    fn test_csv_export_integrity() {
        let games = vec![
            sample_game(10, "Game, With \"Quotes\"", true, false, MatchStatus::Exact),
            sample_game(20, "Wishlist Title", false, true, MatchStatus::Unavailable),
        ];
        let csv_str = format_csv_report(&games).unwrap();
        let mut rdr = csv::Reader::from_reader(csv_str.as_bytes());
        let rows: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();
        assert_eq!(rows.len(), 2);
        assert_eq!(&rows[0][0], "10");
        assert_eq!(&rows[0][1], "Game, With \"Quotes\"");
        assert_eq!(&rows[0][6], "Exact");
        assert_eq!(&rows[1][0], "20");
        assert_eq!(&rows[1][6], "Unavailable");
    }

    #[test]
    fn test_csv_formula_injection_sanitized() {
        let games = vec![sample_game(
            99,
            "=HYPERLINK(\"http://evil\",\"Click\")",
            true,
            false,
            MatchStatus::Unavailable,
        )];
        let csv_str = format_csv_report(&games).unwrap();
        let mut rdr = csv::Reader::from_reader(csv_str.as_bytes());
        let rows: Vec<csv::StringRecord> = rdr.records().map(|r| r.unwrap()).collect();
        assert!(rows[0][1].starts_with("'=HYPERLINK"));
    }

    #[test]
    fn test_txt_export_includes_gog_only_owned() {
        let mut gog_only = sample_game(2_000_000_001, "Heroes III", false, false, MatchStatus::Exact);
        gog_only.owned_on_gog = true;
        let txt = format_txt_report(&[gog_only]);
        assert!(txt.contains("5. GOG-Only — Owned on GOG (Not on Steam) (1)"));
        assert!(txt.contains("Heroes III"));
    }
}
