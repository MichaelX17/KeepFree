use crate::gog::catalog::parse_localized_price;
use crate::gog::GogProduct;
use crate::matcher::{normalize_title, strip_edition_suffix, to_gog_slug};
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct GogWishlist {
    pub products: Vec<GogProduct>,
    pub ids: HashSet<String>,
    pub normalized_titles: HashSet<String>,
    pub base_titles: HashSet<String>,
}

impl GogWishlist {
    pub fn empty() -> Self {
        Self {
            products: Vec::new(),
            ids: HashSet::new(),
            normalized_titles: HashSet::new(),
            base_titles: HashSet::new(),
        }
    }

    pub fn add_product(&mut self, prod: GogProduct) {
        if !prod.id.is_empty() && !self.ids.insert(prod.id.clone()) {
            return;
        }
        let norm = normalize_title(&prod.title);
        let base = normalize_title(&strip_edition_suffix(&prod.title));
        if !norm.is_empty() {
            self.normalized_titles.insert(norm);
        }
        if !base.is_empty() {
            self.base_titles.insert(base);
        }
        self.products.push(prod);
    }

    pub fn contains(&self, gog_id: Option<&str>, title: &str, gog_title: Option<&str>) -> bool {
        if let Some(id) = gog_id {
            if !id.is_empty() && self.ids.contains(id) {
                return true;
            }
        }
        let check = |t: &str| {
            let norm = normalize_title(t);
            let base = normalize_title(&strip_edition_suffix(t));
            (!norm.is_empty() && self.normalized_titles.contains(&norm))
                || (!base.is_empty() && self.base_titles.contains(&base))
        };
        if let Some(gt) = gog_title {
            if check(gt) {
                return true;
            }
        }
        check(title)
    }
}

pub fn extract_gog_username(input: &str) -> String {
    static RE_U: OnceLock<Regex> = OnceLock::new();
    let trimmed = input.trim().trim_end_matches('/');
    let re_u = RE_U.get_or_init(|| Regex::new(r"gog\.com/u/([^/?#]+)").unwrap());
    if let Some(cap) = re_u.captures(trimmed) {
        cap[1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn parse_price_f64(val: Option<&Value>) -> Option<f64> {
    let v = val?;
    if let Some(f) = v.as_f64() {
        return Some(f);
    }
    if let Some(s) = v.as_str() {
        return parse_localized_price(s);
    }
    None
}

fn parse_wishlist_product(item: &Value) -> Option<GogProduct> {
    let title = item.get("title")?.as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let id = match item.get("id") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };

    let slug = item
        .get("slug")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| to_gog_slug(&title));

    let url = item
        .get("url")
        .and_then(|v| v.as_str())
        .and_then(|s| {
            let candidate = if s.starts_with("http") {
                s.to_string()
            } else if s.starts_with('/') {
                format!("https://www.gog.com{}", s)
            } else {
                return None;
            };
            let parsed = reqwest::Url::parse(&candidate).ok()?;
            let host = parsed.host_str()?;
            if parsed.scheme() == "https" && (host == "gog.com" || host.ends_with(".gog.com")) {
                Some(candidate)
            } else {
                None
            }
        })
        .unwrap_or_else(|| format!("https://www.gog.com/en/game/{}", slug));

    let coming_soon = item
        .get("isComingSoon")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);

    let release_year = item.get("releaseDate").and_then(|v| {
        if let Some(ts) = v.as_i64() {
            if ts > 100_000 {
                return chrono::DateTime::from_timestamp(ts, 0)
                    .map(|dt| chrono::Datelike::year(&dt));
            }
        }
        None
    });

    let (base_price, final_price, discount_percent, currency) = if let Some(price) = item.get("price")
    {
        let base = parse_price_f64(price.get("baseAmount").or_else(|| price.get("base")));
        let final_p = parse_price_f64(price.get("finalAmount").or_else(|| price.get("final")));
        let disc = price
            .get("discountPercentage")
            .and_then(|v| v.as_i64())
            .map(|d| d.unsigned_abs() as i32);
        let curr = price
            .get("symbol")
            .or_else(|| price.get("currency"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        (base, final_p, disc, curr)
    } else {
        (None, None, None, None)
    };

    Some(GogProduct {
        id,
        title,
        slug,
        url,
        release_year,
        coming_soon,
        base_price,
        final_price,
        discount_percent,
        currency,
        product_type: Some("game".to_string()),
    })
}

/// Extract a balanced JSON object `{...}` starting at the first `{` after `marker`.
fn extract_json_object_after<'a>(html: &'a str, marker: &str) -> Option<&'a str> {
    let mut search_from = 0;
    while let Some(pos) = html[search_from..].find(marker) {
        let abs = search_from + pos + marker.len();
        let rest = &html[abs..];
        let trimmed_start = rest.find('{')?;
        let bytes = &rest.as_bytes()[trimmed_start..];
        let mut depth = 0i32;
        let mut in_string = false;
        let mut escaped = false;
        for (i, &b) in bytes.iter().enumerate() {
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
            } else {
                match b {
                    b'"' => in_string = true,
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            let candidate = &rest[trimmed_start..trimmed_start + i + 1];
                            if candidate.contains("\"products\"") {
                                return Some(candidate);
                            }
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        search_from = abs;
    }
    None
}

/// Parse embedded `products` JSON array from a GOG public wishlist HTML page or search JSON.
pub fn parse_gog_wishlist_json(json: &Value) -> Vec<GogProduct> {
    json.get("products")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(parse_wishlist_product).collect())
        .unwrap_or_default()
}

/// Fetch a user's public GOG Wishlist using their GOG profile link or username.
/// Page 1 parses `var gogData = {"totalPages":..., "userInfo":{"id":...}, "products":[...]}`
/// from `https://www.gog.com/u/<username>/wishlist`.
/// Pages 2..=totalPages fetch GOG's JSON pagination endpoint:
/// `https://www.gog.com/public_wishlist/<userInfo.id>/search?hiddenFlag=0&mediaType=1&page=<n>&sortBy=date_added`.
pub async fn fetch_public_gog_wishlist(
    client: &Client,
    username_or_url: &str,
) -> Result<GogWishlist, String> {
    let username = extract_gog_username(username_or_url);
    if username.is_empty() {
        return Ok(GogWishlist::empty());
    }

    let mut wishlist = GogWishlist::empty();

    let wishlist_page_url = format!(
        "https://www.gog.com/u/{}/wishlist",
        urlencoding::encode(&username)
    );
    let resp = client
        .get(&wishlist_page_url)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch GOG wishlist for '{}': {}", username, e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GOG public wishlist for '{}' returned HTTP {} (make sure your GOG Wishlist is set to Public)",
            username,
            resp.status()
        ));
    }

    let html = resp.text().await.map_err(|e| e.to_string())?;

    // Primary: parse `var gogData = { ..., "totalPages": N, "userInfo": {"id": "..."}, "products": [...] }`
    // Note: GOG's AngularJS page always contains a hidden "wishlist is not public" template string
    // even when the wishlist IS public, so we must parse `gogData` first before checking privacy.
    let mut total_pages = 1usize;
    let mut found_on_page_1 = 0usize;
    let mut parsed_gog_data = false;
    let mut gog_user_id: Option<String> = None;

    if let Some(json_str) = extract_json_object_after(&html, "var gogData =")
        .or_else(|| extract_json_object_after(&html, "gogData ="))
    {
        if let Ok(json) = serde_json::from_str::<Value>(json_str) {
            parsed_gog_data = true;
            total_pages = json
                .get("totalPages")
                .and_then(|v| v.as_u64())
                .unwrap_or(1) as usize;
            gog_user_id = json.get("userInfo").and_then(|u| u.get("id")).and_then(|v| {
                match v {
                    Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                }
            });
            let prods = parse_gog_wishlist_json(&json);
            found_on_page_1 = prods.len();
            for p in prods {
                wishlist.add_product(p);
            }
        }
    }

    // Fallback: HTML card regex if JSON blob wasn't present on page 1
    if !parsed_gog_data && found_on_page_1 == 0 {
        static RE_CARD: OnceLock<Regex> = OnceLock::new();
        let re_card = RE_CARD.get_or_init(|| {
            Regex::new(
                r#"href="(?:https://www\.gog\.com)?/(?:en/)?game/([a-z0-9_]+)"[^>]*>[\s\S]{0,300}?class="[^"]*product-title[^"]*"[^>]*>([^<]+)<"#,
            )
            .unwrap()
        });
        let mut seen = HashMap::new();
        for cap in re_card.captures_iter(&html) {
            let slug = cap[1].to_string();
            let title = cap[2].trim().to_string();
            if !title.is_empty() && seen.insert(slug.clone(), true).is_none() {
                wishlist.add_product(GogProduct {
                    id: format!("wl:{}", slug),
                    title,
                    url: format!("https://www.gog.com/en/game/{}", slug),
                    slug,
                    release_year: None,
                    coming_soon: false,
                    base_price: None,
                    final_price: None,
                    discount_percent: None,
                    currency: None,
                    product_type: Some("game".to_string()),
                });
            }
        }
        if wishlist.products.is_empty() {
            let lower_html = html.to_lowercase();
            if lower_html.contains("wishlist is not public")
                || lower_html.contains("wishlist is private")
            {
                return Err(format!(
                    "GOG wishlist for '{}' is private. Set Wishlist visibility to Public in your GOG Privacy Settings.",
                    username
                ));
            }
        }
        return Ok(wishlist);
    }

    // Fetch pages 2..=total_pages via GOG's public_wishlist search JSON API using `userInfo.id`
    if total_pages > 1 {
        if let Some(ref uid) = gog_user_id {
            for page in 2..=total_pages.min(30) {
                let page_url = format!(
                    "https://www.gog.com/public_wishlist/{}/search?hiddenFlag=0&mediaType=1&page={}&sortBy=date_added",
                    urlencoding::encode(uid),
                    page
                );
                let Ok(resp) = client.get(&page_url).send().await else {
                    break;
                };
                if !resp.status().is_success() {
                    break;
                }
                let Ok(json) = resp.json::<Value>().await else {
                    break;
                };
                let prods = parse_gog_wishlist_json(&json);
                if prods.is_empty() {
                    break;
                }
                for p in prods {
                    wishlist.add_product(p);
                }
            }
        }
    }

    Ok(wishlist)
}

/// Generate a deterministic synthetic u32 ID in the 3_000_000_000..4_000_000_000 range
/// for GOG-only wishlist items (well above real Steam AppIDs).
pub fn synthetic_gog_wishlist_appid(gog_id: &str, slug: &str) -> u32 {
    if let Ok(n) = gog_id.parse::<u64>() {
        return 3_000_000_000 + (n % 999_999_999) as u32;
    }
    let mut hash: u32 = 2166136261;
    for b in slug.as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    3_000_000_000 + (hash % 999_999_999)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_var_gog_data_wishlist() {
        let html = r#"
<span class="user__warning-item-text">This user&#039;s wishlist is not public.</span>
<script>var gogData = {"anonymous_personalization":true};</script>
<script type="text/javascript">
var gogData = {"sortBy":"date_added","page":1,"totalProducts":2,"totalPages":2,"userInfo":{"id":"58181900281176"},"products":[{"id":1950469242,"title":"Crash Time - Undercover","slug":"crash_time_undercover","url":"/en/game/crash_time_undercover","isComingSoon":false,"price":{"baseAmount":"9.99","finalAmount":"1.99","discountPercentage":80,"symbol":"$"}}]};
</script>"#;
        let json_str = extract_json_object_after(html, "var gogData =").unwrap();
        let val: Value = serde_json::from_str(json_str).unwrap();
        assert_eq!(val["userInfo"]["id"], "58181900281176");
        let prods = parse_gog_wishlist_json(&val);
        assert_eq!(prods.len(), 1);
        assert_eq!(prods[0].id, "1950469242");
        assert_eq!(prods[0].title, "Crash Time - Undercover");
        assert_eq!(prods[0].final_price, Some(1.99));
        assert_eq!(prods[0].discount_percent, Some(80));
    }
}
