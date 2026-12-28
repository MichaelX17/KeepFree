use crate::steam::SteamGame;
use regex::Regex;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Parse copied text from Steam's `All Games` tab.
/// Supports Markdown links `[Name](https://store.steampowered.com/app/<appid>)` as well as
/// plain Steam store URLs and nearby playtime text (e.g. `12.5 hrs on record`, `45 minutes`, `1,200 hours`).
pub fn parse_steam_paste(input: &str) -> Vec<SteamGame> {
    static RE_MD: OnceLock<Regex> = OnceLock::new();
    static RE_HOURS: OnceLock<Regex> = OnceLock::new();
    static RE_MINS: OnceLock<Regex> = OnceLock::new();

    let re_md = RE_MD.get_or_init(|| {
        Regex::new(
            r"\[([^\]]+)\]\(https?://(?:store\.steampowered\.com|steamcommunity\.com)/app/(\d+)[^)]*\)",
        )
        .unwrap()
    });
    let re_hours = RE_HOURS.get_or_init(|| {
        Regex::new(r"(?i)([\d,]+(?:\.\d+)?)\s*(?:hrs?|hours?)(?:\s+on\s+record)?").unwrap()
    });
    let re_mins = RE_MINS.get_or_init(|| {
        Regex::new(r"(?i)([\d,]+)\s*(?:mins?|minutes?)(?:\s+on\s+record)?").unwrap()
    });

    let lines: Vec<&str> = input.lines().collect();
    let mut by_appid: HashMap<u32, SteamGame> = HashMap::new();

    for (idx, line) in lines.iter().enumerate() {
        for cap in re_md.captures_iter(line) {
            let title = cap[1].trim().to_string();
            let Ok(appid) = cap[2].parse::<u32>() else {
                continue;
            };
            if title.is_empty() {
                continue;
            }

            // Look for playtime on the same line or the next 3 lines (until another app link)
            let mut playtime_minutes: u32 = 0;
            let search_window_end = (idx + 4).min(lines.len());
            for look_idx in idx..search_window_end {
                if look_idx > idx && re_md.is_match(lines[look_idx]) {
                    break;
                }
                let segment = lines[look_idx];
                if let Some(hcap) = re_hours.captures(segment) {
                    let clean = hcap[1].replace(',', "");
                    if let Ok(hrs) = clean.parse::<f64>() {
                        playtime_minutes = (hrs * 60.0).round() as u32;
                        break;
                    }
                } else if let Some(mcap) = re_mins.captures(segment) {
                    let clean = mcap[1].replace(',', "");
                    if let Ok(mins) = clean.parse::<u32>() {
                        playtime_minutes = mins;
                        break;
                    }
                }
            }

            by_appid
                .entry(appid)
                .and_modify(|existing| {
                    if playtime_minutes > existing.playtime_minutes {
                        existing.playtime_minutes = playtime_minutes;
                    }
                })
                .or_insert(SteamGame {
                    appid,
                    title,
                    owned_on_steam: true,
                    on_wishlist: false,
                    playtime_minutes,
                    release_year: None,
                    source: "paste_import".to_string(),
                });
        }
    }

    let mut games: Vec<SteamGame> = by_appid.into_values().collect();
    games.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_steam_paste_markdown_and_playtime() {
        let sample = r#"
[Hollow Knight](https://store.steampowered.com/app/367520)
TOTAL PLAYED
48.5 hours

[Cyberpunk 2077](https://store.steampowered.com/app/1091500/Cyberpunk_2077/) - 1,024.5 hrs on record

[Hades](https://store.steampowered.com/app/1145360)
45 minutes on record

[Celeste](https://store.steampowered.com/app/504230)
"#;

        let games = parse_steam_paste(sample);
        assert_eq!(games.len(), 4);

        let hk = games.iter().find(|g| g.appid == 367520).unwrap();
        assert_eq!(hk.title, "Hollow Knight");
        assert_eq!(hk.playtime_minutes, 2910);

        let cp = games.iter().find(|g| g.appid == 1091500).unwrap();
        assert_eq!(cp.playtime_minutes, 61470);

        let hades = games.iter().find(|g| g.appid == 1145360).unwrap();
        assert_eq!(hades.playtime_minutes, 45);

        let celeste = games.iter().find(|g| g.appid == 504230).unwrap();
        assert_eq!(celeste.playtime_minutes, 0);
    }
}
