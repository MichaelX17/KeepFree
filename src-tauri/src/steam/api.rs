use crate::steam::SteamGame;
use chrono::{DateTime, Datelike};
use futures::stream::{self, StreamExt};
use regex::Regex;
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Resolve a SteamID64, full profile URL, or vanity name into a 17-digit SteamID64.
pub async fn resolve_steam_id(
    client: &Client,
    input: &str,
    api_key: Option<&str>,
) -> Result<String, String> {
    let trimmed = input.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err("Steam ID or profile URL is empty".to_string());
    }

    // Already a 17-digit SteamID64
    if trimmed.len() == 17 && trimmed.chars().all(|c| c.is_ascii_digit()) {
        return Ok(trimmed.to_string());
    }

    static RE_PROFILE: OnceLock<Regex> = OnceLock::new();
    static RE_VANITY: OnceLock<Regex> = OnceLock::new();
    static RE_HTML: OnceLock<Regex> = OnceLock::new();
    static RE_XML: OnceLock<Regex> = OnceLock::new();

    // Extract from https://steamcommunity.com/profiles/76561198...
    let re_profile = RE_PROFILE.get_or_init(|| Regex::new(r"steamcommunity\.com/profiles/(\d{17})").unwrap());
    if let Some(cap) = re_profile.captures(trimmed) {
        return Ok(cap[1].to_string());
    }

    // Extract vanity from https://steamcommunity.com/id/<vanity> or treat input as vanity
    let re_vanity = RE_VANITY.get_or_init(|| Regex::new(r"steamcommunity\.com/id/([^/?#]+)").unwrap());
    let vanity = if let Some(cap) = re_vanity.captures(trimmed) {
        cap[1].to_string()
    } else {
        trimmed.to_string()
    };

    // 1. Try Steam Web API ResolveVanityURL if API key is available
    if let Some(key) = api_key.filter(|k| !k.trim().is_empty()) {
        #[derive(Deserialize)]
        struct VanityResp {
            response: VanityInner,
        }
        #[derive(Deserialize)]
        struct VanityInner {
            success: i32,
            steamid: Option<String>,
        }

        let url = format!(
            "https://api.steampowered.com/ISteamUser/ResolveVanityURL/v1/?key={}&vanityurl={}",
            urlencoding::encode(key.trim()),
            urlencoding::encode(&vanity)
        );
        if let Ok(resp) = client.get(&url).send().await {
            if let Ok(parsed) = resp.json::<VanityResp>().await {
                if parsed.response.success == 1 {
                    if let Some(id) = parsed.response.steamid {
                        return Ok(id);
                    }
                }
            }
        }
    }

    // 2. Fallback: public Steam Community HTML profile (Fastly-cached, extracts g_rgProfileData.steamid)
    let html_url = format!(
        "https://steamcommunity.com/id/{}",
        urlencoding::encode(&vanity)
    );
    if let Ok(resp) = client.get(&html_url).send().await {
        if resp.status().is_success() {
            if let Ok(body) = resp.text().await {
                let re_html = RE_HTML.get_or_init(|| Regex::new(r#""steamid"\s*:\s*"(\d{17})""#).unwrap());
                if let Some(cap) = re_html.captures(&body) {
                    return Ok(cap[1].to_string());
                }
            }
        }
    }

    // 3. Fallback: public Steam Community XML profile (?xml=1)
    let xml_url = format!(
        "https://steamcommunity.com/id/{}/?xml=1",
        urlencoding::encode(&vanity)
    );
    if let Ok(resp) = client.get(&xml_url).send().await {
        if resp.status().is_success() {
            if let Ok(body) = resp.text().await {
                let re_xml = RE_XML.get_or_init(|| Regex::new(r"<steamID64>(\d{17})</steamID64>").unwrap());
                if let Some(cap) = re_xml.captures(&body) {
                    return Ok(cap[1].to_string());
                }
            }
        }
    }

    Err(format!(
        "Could not resolve '{}' to a SteamID64. Click 'Detect Local' in Settings, enter your 17-digit SteamID64 directly, or provide a Steam Web API key.",
        input
    ))
}

/// Fetch owned games from Steam Web API `IPlayerService/GetOwnedGames/v1`.
pub async fn fetch_owned_games_api(
    client: &Client,
    steam_id: &str,
    api_key: &str,
) -> Result<Vec<SteamGame>, String> {
    if api_key.trim().is_empty() {
        return Err("Steam Web API key is required for GetOwnedGames API".to_string());
    }

    #[derive(Deserialize)]
    struct OwnedResp {
        response: OwnedInner,
    }
    #[derive(Deserialize)]
    struct OwnedInner {
        games: Option<Vec<OwnedItem>>,
    }
    #[derive(Deserialize)]
    struct OwnedItem {
        appid: u32,
        name: Option<String>,
        playtime_forever: Option<u32>,
    }

    let url = format!(
        "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={}&steamid={}&include_appinfo=1&include_played_free_games=1&format=json",
        urlencoding::encode(api_key.trim()),
        urlencoding::encode(steam_id)
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Steam GetOwnedGames request failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Steam GetOwnedGames returned HTTP {}",
            resp.status()
        ));
    }

    let parsed: OwnedResp = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GetOwnedGames JSON: {}", e))?;

    let items = parsed.response.games.unwrap_or_default();
    if items.is_empty() {
        return Err(
            "Steam API returned 0 owned games (profile Game Details may be private)".to_string(),
        );
    }

    Ok(items
        .into_iter()
        .filter_map(|item| {
            let title = item.name?.trim().to_string();
            if title.is_empty() {
                return None;
            }
            Some(SteamGame {
                appid: item.appid,
                title,
                owned_on_steam: true,
                on_wishlist: false,
                playtime_minutes: item.playtime_forever.unwrap_or(0),
                release_year: None,
                source: "steam_api".to_string(),
            })
        })
        .collect())
}

/// Fetch all wishlist AppIDs via Steam's public `IWishlistService/GetWishlist/v1/?steamid=<id>`.
pub async fn fetch_wishlist_appids(client: &Client, steam_id: &str) -> Result<Vec<u32>, String> {
    #[derive(Deserialize)]
    struct WishlistResp {
        response: WishlistInner,
    }
    #[derive(Deserialize)]
    struct WishlistInner {
        items: Option<Vec<WishlistItem>>,
    }
    #[derive(Deserialize)]
    struct WishlistItem {
        appid: u32,
    }

    let url = format!(
        "https://api.steampowered.com/IWishlistService/GetWishlist/v1/?steamid={}",
        urlencoding::encode(steam_id)
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Steam GetWishlist request failed: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Steam GetWishlist returned HTTP {}", resp.status()));
    }

    let parsed: WishlistResp = resp
        .json()
        .await
        .map_err(|e| format!("Failed to parse GetWishlist JSON: {}", e))?;

    Ok(parsed
        .response
        .items
        .unwrap_or_default()
        .into_iter()
        .map(|i| i.appid)
        .collect())
}

#[derive(Debug, Clone)]
pub struct StoreItemMeta {
    pub title: String,
    pub release_year: Option<i32>,
    /// Steam store item type: 0 = Game, 4 = DLC, 6 = Demo, etc.
    pub item_type: Option<i32>,
}

/// Batch-resolve AppIDs to titles + release years via `IStoreBrowseService/GetItems/v1`.
pub async fn batch_resolve_store_items(
    client: &Client,
    appids: &[u32],
) -> Result<HashMap<u32, StoreItemMeta>, String> {
    #[derive(Deserialize)]
    struct BrowseResp {
        response: BrowseInner,
    }
    #[derive(Deserialize)]
    struct BrowseInner {
        store_items: Option<Vec<BrowseItem>>,
    }
    #[derive(Deserialize)]
    struct BrowseItem {
        appid: Option<u32>,
        name: Option<String>,
        #[serde(rename = "type")]
        item_type: Option<i32>,
        release: Option<BrowseRelease>,
    }
    #[derive(Deserialize)]
    struct BrowseRelease {
        steam_release_date: Option<i64>,
        original_release_date: Option<i64>,
        custom_release_date_message: Option<String>,
    }

    static RE_YEAR: OnceLock<Regex> = OnceLock::new();
    let re_year = RE_YEAR.get_or_init(|| Regex::new(r"\b(19\d{2}|20\d{2})\b").unwrap());

    let chunks: Vec<Vec<u32>> = appids.chunks(80).map(|c| c.to_vec()).collect();
    let chunk_results: Vec<Vec<(u32, StoreItemMeta)>> = stream::iter(chunks)
        .map(|chunk| {
            let client = client.clone();
            async move {
                let ids_json: Vec<serde_json::Value> = chunk
                    .iter()
                    .map(|id| serde_json::json!({ "appid": id }))
                    .collect();

                let input_json = serde_json::json!({
                    "ids": ids_json,
                    "context": {
                        "language": "english",
                        "country_code": "US"
                    },
                    "data_request": {
                        "include_release": true
                    }
                });

                let url = format!(
                    "https://api.steampowered.com/IStoreBrowseService/GetItems/v1/?input_json={}",
                    urlencoding::encode(&input_json.to_string())
                );

                let resp = match client.get(&url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => return Vec::new(),
                };

                let parsed: BrowseResp = match resp.json().await {
                    Ok(p) => p,
                    Err(_) => return Vec::new(),
                };

                let mut out = Vec::new();
                for item in parsed.response.store_items.unwrap_or_default() {
                    let (Some(appid), Some(name)) = (item.appid, item.name) else {
                        continue;
                    };
                    let title = name.trim().to_string();
                    if title.is_empty() {
                        continue;
                    }

                    let release_year = item.release.and_then(|rel| {
                        if let Some(ts) = rel.original_release_date.or(rel.steam_release_date) {
                            if ts > 0 {
                                if let Some(dt) = DateTime::from_timestamp(ts, 0) {
                                    return Some(dt.year());
                                }
                            }
                        }
                        rel.custom_release_date_message.and_then(|msg| {
                            re_year
                                .captures(&msg)
                                .and_then(|c| c[1].parse::<i32>().ok())
                        })
                    });

                    out.push((
                        appid,
                        StoreItemMeta {
                            title,
                            release_year,
                            item_type: item.item_type,
                        },
                    ));
                }
                out
            }
        })
        .buffer_unordered(4)
        .collect()
        .await;

    let mut result = HashMap::new();
    for pairs in chunk_results {
        for (appid, meta) in pairs {
            result.insert(appid, meta);
        }
    }

    Ok(result)
}
