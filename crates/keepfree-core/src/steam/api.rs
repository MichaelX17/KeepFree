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
    pub is_free: bool,
    pub base_price: Option<f64>,
    pub final_price: Option<f64>,
    pub discount_percent: Option<i32>,
    pub currency: Option<String>,
    pub discount_end_at: Option<i64>,
}

/// Curated Steam store country codes paired with human-readable labels for Settings.
pub const STEAM_COUNTRY_OPTIONS: &[(&str, &str)] = &[
    ("US", "United States (USD)"),
    ("DE", "Eurozone / Germany (EUR)"),
    ("GB", "United Kingdom (GBP)"),
    ("CA", "Canada (CAD)"),
    ("BR", "Brazil (BRL)"),
    ("MX", "Mexico (MXN)"),
    ("AR", "Argentina (USD)"),
    ("CL", "Chile (CLP)"),
    ("CO", "Colombia (COP)"),
    ("PE", "Peru (PEN)"),
    ("AU", "Australia (AUD)"),
    ("JP", "Japan (JPY)"),
    ("PL", "Poland (PLN)"),
    ("KR", "South Korea (KRW)"),
];

pub fn currency_for_country_code(country_code: &str) -> &'static str {
    match country_code.trim().to_ascii_uppercase().as_str() {
        "DE" | "FR" | "ES" | "IT" | "NL" | "BE" | "AT" | "PT" | "IE" | "FI" | "GR" | "EU" => "EUR",
        "GB" | "UK" => "GBP",
        "CA" => "CAD",
        "BR" => "BRL",
        "MX" => "MXN",
        "CL" => "CLP",
        "CO" => "COP",
        "PE" => "PEN",
        "AU" => "AUD",
        "JP" => "JPY",
        "PL" => "PLN",
        "KR" => "KRW",
        _ => "USD",
    }
}

fn infer_currency_from_formatted(formatted: Option<&str>, country_code: &str) -> String {
    if let Some(s) = formatted {
        let t = s.trim();
        if t.contains('€') {
            return "EUR".to_string();
        }
        if t.contains('£') {
            return "GBP".to_string();
        }
        if t.contains("R$") {
            return "BRL".to_string();
        }
        if t.contains("CDN$") {
            return "CAD".to_string();
        }
        if t.contains("Mex$") {
            return "MXN".to_string();
        }
        if t.contains("A$") {
            return "AUD".to_string();
        }
        if t.contains('¥') {
            return "JPY".to_string();
        }
        if t.contains("zł") {
            return "PLN".to_string();
        }
        if t.contains('₩') {
            return "KRW".to_string();
        }
        if t.contains("S/.") {
            return "PEN".to_string();
        }
        if t.contains("CLP$") {
            return "CLP".to_string();
        }
        if t.contains("COL$") {
            return "COP".to_string();
        }
    }
    currency_for_country_code(country_code).to_string()
}

fn parse_cents_value(val: Option<&serde_json::Value>) -> Option<f64> {
    let v = val?;
    let cents = if let Some(n) = v.as_i64() {
        Some(n)
    } else if let Some(s) = v.as_str() {
        s.trim().parse::<i64>().ok()
    } else {
        None
    }?;
    if cents < 0 {
        return None;
    }
    Some(cents as f64 / 100.0)
}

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
    #[serde(default)]
    is_free: bool,
    release: Option<BrowseRelease>,
    best_purchase_option: Option<BrowsePurchaseOption>,
}
#[derive(Deserialize)]
struct BrowseRelease {
    steam_release_date: Option<i64>,
    original_release_date: Option<i64>,
    custom_release_date_message: Option<String>,
}
#[derive(Deserialize)]
struct BrowsePurchaseOption {
    final_price_in_cents: Option<serde_json::Value>,
    original_price_in_cents: Option<serde_json::Value>,
    formatted_final_price: Option<String>,
    discount_pct: Option<i32>,
    #[serde(default)]
    active_discounts: Vec<BrowseActiveDiscount>,
}
#[derive(Deserialize)]
struct BrowseActiveDiscount {
    discount_end_date: Option<i64>,
}

fn parse_browse_item(item: BrowseItem, country_code: &str, re_year: &Regex) -> Option<(u32, StoreItemMeta)> {
    let (Some(appid), Some(name)) = (item.appid, item.name) else {
        return None;
    };
    let title = name.trim().to_string();
    if title.is_empty() {
        return None;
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

    let (base_price, final_price, discount_percent, currency, discount_end_at) =
        if let Some(opt) = item.best_purchase_option {
            let final_p = parse_cents_value(opt.final_price_in_cents.as_ref());
            let orig_p = parse_cents_value(opt.original_price_in_cents.as_ref()).or(final_p);
            let disc = opt
                .discount_pct
                .map(|d| d.max(0))
                .or_else(|| match (orig_p, final_p) {
                    (Some(b), Some(f)) if b > 0.0 && f < b => {
                        Some(((1.0 - f / b) * 100.0).round() as i32)
                    }
                    (Some(_), Some(_)) => Some(0),
                    _ => None,
                });
            let curr = if final_p.is_some() || orig_p.is_some() {
                Some(infer_currency_from_formatted(
                    opt.formatted_final_price.as_deref(),
                    country_code,
                ))
            } else {
                None
            };
            let end_ts = opt
                .active_discounts
                .into_iter()
                .filter_map(|d| d.discount_end_date)
                .find(|&ts| ts > 0);
            (orig_p, final_p, disc, curr, end_ts)
        } else {
            (None, None, None, None, None)
        };

    Some((
        appid,
        StoreItemMeta {
            title,
            release_year,
            item_type: item.item_type,
            is_free: item.is_free,
            base_price,
            final_price,
            discount_percent,
            currency,
            discount_end_at,
        },
    ))
}

/// Batch-resolve AppIDs to titles, release years, and live Steam prices via `IStoreBrowseService/GetItems/v1`.
pub async fn batch_resolve_store_items(
    client: &Client,
    appids: &[u32],
    country_code: &str,
) -> Result<HashMap<u32, StoreItemMeta>, String> {
    static RE_YEAR: OnceLock<Regex> = OnceLock::new();
    let re_year = RE_YEAR.get_or_init(|| Regex::new(r"\b(19\d{2}|20\d{2})\b").unwrap());

    let cc = {
        let trimmed = country_code.trim().to_ascii_uppercase();
        if trimmed.len() == 2 && trimmed.chars().all(|c| c.is_ascii_alphabetic()) {
            trimmed
        } else {
            "US".to_string()
        }
    };

    let chunks: Vec<Vec<u32>> = appids.chunks(80).map(|c| c.to_vec()).collect();
    let chunk_results: Vec<Vec<(u32, StoreItemMeta)>> = stream::iter(chunks)
        .map(|chunk| {
            let client = client.clone();
            let cc = cc.clone();
            async move {
                let ids_json: Vec<serde_json::Value> = chunk
                    .iter()
                    .map(|id| serde_json::json!({ "appid": id }))
                    .collect();

                let input_json = serde_json::json!({
                    "ids": ids_json,
                    "context": {
                        "language": "english",
                        "country_code": cc
                    },
                    "data_request": {
                        "include_release": true,
                        "include_all_purchase_options": true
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

                parsed
                    .response
                    .store_items
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|item| parse_browse_item(item, &cc, re_year))
                    .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_browse_item_pricing_variants() {
        let re_year = Regex::new(r"\b(19\d{2}|20\d{2})\b").unwrap();

        let raw = serde_json::json!({
            "response": {
                "store_items": [
                    {
                        "appid": 1245620,
                        "name": "ELDEN RING",
                        "type": 0,
                        "is_free": false,
                        "release": { "steam_release_date": 1645747200 },
                        "best_purchase_option": {
                            "final_price_in_cents": "3599",
                            "original_price_in_cents": "5999",
                            "formatted_final_price": "$35.99",
                            "discount_pct": 40,
                            "active_discounts": [{ "discount_end_date": 1779728400 }]
                        }
                    },
                    {
                        "appid": 570,
                        "name": "Dota 2",
                        "type": 0,
                        "is_free": true
                    },
                    {
                        "appid": 999999,
                        "name": "Delisted Game",
                        "type": 0
                    }
                ]
            }
        });

        let parsed: BrowseResp = serde_json::from_value(raw).unwrap();
        let items: HashMap<u32, StoreItemMeta> = parsed
            .response
            .store_items
            .unwrap()
            .into_iter()
            .filter_map(|i| parse_browse_item(i, "US", &re_year))
            .collect();

        let er = &items[&1245620];
        assert_eq!(er.release_year, Some(2022));
        assert_eq!(er.base_price, Some(59.99));
        assert_eq!(er.final_price, Some(35.99));
        assert_eq!(er.discount_percent, Some(40));
        assert_eq!(er.currency.as_deref(), Some("USD"));
        assert_eq!(er.discount_end_at, Some(1779728400));
        assert!(!er.is_free);

        let dota = &items[&570];
        assert!(dota.is_free);
        assert_eq!(dota.final_price, None);

        let delisted = &items[&999999];
        assert!(!delisted.is_free);
        assert_eq!(delisted.final_price, None);
        assert_eq!(delisted.discount_percent, None);
    }
}
