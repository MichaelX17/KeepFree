use crate::gog::GogProduct;
use crate::matcher::{
    clean_search_title, match_steam_to_gog, strip_edition_suffix, to_gog_slug, MatchDecision,
};
use crate::models::{MatchStatus, SyncProgressEvent};
use futures::stream::{self, StreamExt};
use regex::Regex;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

fn parse_year_from_value(val: &Value) -> Option<i32> {
    static RE_YEAR: OnceLock<Regex> = OnceLock::new();
    if let Some(s) = val.as_str() {
        let re = RE_YEAR.get_or_init(|| Regex::new(r"(19\d{2}|20\d{2})").unwrap());
        return re.captures(s).and_then(|c| c[1].parse::<i32>().ok());
    }
    if let Some(ts) = val.as_i64() {
        if ts > 100_000 {
            return chrono::DateTime::from_timestamp(ts, 0)
                .map(|dt| chrono::Datelike::year(&dt));
        } else if (1970..=2100).contains(&ts) {
            return Some(ts as i32);
        }
    }
    None
}

pub fn parse_localized_price(s: &str) -> Option<f64> {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    if cleaned.is_empty() {
        return None;
    }
    let normalized = match (cleaned.rfind('.'), cleaned.rfind(',')) {
        (Some(dot), Some(comma)) => {
            if comma > dot {
                // European style: "1.299,99"
                cleaned.replace('.', "").replace(',', ".")
            } else {
                // US style: "1,299.99"
                cleaned.replace(',', "")
            }
        }
        (None, Some(comma)) => {
            let digits_after = cleaned.len() - comma - 1;
            if digits_after == 1 || digits_after == 2 {
                // Decimal comma: "19,99"
                cleaned.replace(',', ".")
            } else {
                // Thousands separator: "1,200"
                cleaned.replace(',', "")
            }
        }
        _ => cleaned,
    };
    normalized.parse::<f64>().ok()
}

fn parse_price_amount(val: Option<&Value>) -> Option<f64> {
    let v = val?;
    if let Some(f) = v.as_f64() {
        return Some(f);
    }
    if let Some(s) = v.as_str() {
        return parse_localized_price(s);
    }
    None
}

#[derive(Deserialize)]
struct CatalogResponse {
    #[serde(default)]
    products: Vec<CatalogProductRaw>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogProductRaw {
    id: Option<Value>,
    title: Option<String>,
    slug: Option<String>,
    store_link: Option<String>,
    release_date: Option<Value>,
    global_release_date: Option<Value>,
    product_state: Option<String>,
    is_coming_soon: Option<bool>,
    product_type: Option<String>,
    price: Option<CatalogPriceRaw>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogPriceRaw {
    base_money: Option<CatalogMoneyRaw>,
    final_money: Option<CatalogMoneyRaw>,
    base: Option<Value>,
    #[serde(rename = "final")]
    final_val: Option<Value>,
    discount_percentage: Option<i64>,
    discount: Option<String>,
}

#[derive(Deserialize)]
struct CatalogMoneyRaw {
    amount: Option<Value>,
    currency: Option<String>,
}

fn parse_gog_product_raw(item: CatalogProductRaw) -> Option<GogProduct> {
    let title = item.title?.trim().to_string();
    if title.is_empty() {
        return None;
    }

    let id = match item.id {
        Some(Value::String(s)) => s,
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };

    let slug = item.slug.unwrap_or_else(|| to_gog_slug(&title));

    let url = item
        .store_link
        .and_then(|s| {
            let candidate = if s.starts_with("http") {
                s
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

    let release_year = item
        .release_date
        .as_ref()
        .and_then(parse_year_from_value)
        .or_else(|| {
            item.global_release_date
                .as_ref()
                .and_then(parse_year_from_value)
        });

    let product_state = item
        .product_state
        .as_deref()
        .unwrap_or("")
        .to_lowercase();

    let coming_soon = item.is_coming_soon.unwrap_or(false)
        || product_state.contains("coming")
        || product_state == "tba";

    let product_type = item.product_type.map(|s| s.to_lowercase());

    let (base_price, final_price, discount_percent, currency) = if let Some(price) = item.price {
        let base = parse_price_amount(
            price
                .base_money
                .as_ref()
                .and_then(|m| m.amount.as_ref())
                .or(price.base.as_ref()),
        );
        let final_p = parse_price_amount(
            price
                .final_money
                .as_ref()
                .and_then(|m| m.amount.as_ref())
                .or(price.final_val.as_ref()),
        );
        let curr = price
            .final_money
            .and_then(|m| m.currency)
            .or_else(|| price.base_money.and_then(|m| m.currency));
        let disc = price
            .discount_percentage
            .map(|d| d.unsigned_abs() as i32)
            .or_else(|| {
                price.discount.as_deref().and_then(|s| {
                    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
                    digits.parse::<i32>().ok()
                })
            })
            .or_else(|| {
                if let (Some(b), Some(f)) = (base, final_p) {
                    if b > 0.0 && f < b {
                        Some(((1.0 - f / b) * 100.0).round() as i32)
                    } else {
                        Some(0)
                    }
                } else {
                    None
                }
            });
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
        product_type,
    })
}

async fn query_gog_catalog(client: &Client, query: &str) -> Vec<GogProduct> {
    if query.trim().is_empty() {
        return Vec::new();
    }
    let url = format!(
        "https://catalog.gog.com/v1/catalog?limit=10&query=like:{}&productType=in:game,pack",
        urlencoding::encode(query)
    );

    let mut resp = match client.get(&url).send().await {
        Ok(r) => r,
        Err(_) => return Vec::new(),
    };
    if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        let retry_ms = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .map(|secs| secs.min(5) * 1000)
            .unwrap_or(800);
        tokio::time::sleep(Duration::from_millis(retry_ms)).await;
        resp = match client.get(&url).send().await {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
    }
    if !resp.status().is_success() {
        return Vec::new();
    }

    let Ok(parsed) = resp.json::<CatalogResponse>().await else {
        return Vec::new();
    };

    parsed
        .products
        .into_iter()
        .filter_map(parse_gog_product_raw)
        .collect()
}

async fn head_fallback_slug(client: &Client, title: &str) -> Option<GogProduct> {
    let slug = to_gog_slug(title);
    if slug.len() < 2 {
        return None;
    }
    let url = format!("https://www.gog.com/en/game/{}", slug);
    let resp = client.head(&url).send().await.ok()?;
    if resp.status().is_success() {
        let final_url = resp.url().as_str().to_string();
        if final_url.contains("/game/") {
            return Some(GogProduct {
                id: format!("slug:{}", slug),
                title: title.to_string(),
                slug,
                url: final_url,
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
    None
}

/// Check a single Steam game against GOG Catalog API (cleaned + base title) and HEAD slug fallback.
pub async fn check_single_game_on_gog(
    client: &Client,
    steam_title: &str,
    steam_release_year: Option<i32>,
) -> MatchDecision {
    let cleaned = clean_search_title(steam_title);
    let base = strip_edition_suffix(&cleaned);

    let mut candidates = query_gog_catalog(client, &cleaned).await;
    let mut seen_ids: HashSet<String> = candidates.iter().map(|p| p.id.clone()).collect();

    if !base.is_empty() && base.to_lowercase() != cleaned.to_lowercase() {
        for prod in query_gog_catalog(client, &base).await {
            if seen_ids.insert(prod.id.clone()) {
                candidates.push(prod);
            }
        }
    }

    let decision = match_steam_to_gog(steam_title, steam_release_year, &candidates);

    // If not an exact/edition match, try direct HEAD fallback to https://www.gog.com/en/game/<slug>
    if !decision.status.is_gog_available() {
        let fallback_product = match head_fallback_slug(client, &cleaned).await {
            Some(p) => Some(p),
            None if !base.is_empty() && base.to_lowercase() != cleaned.to_lowercase() => {
                head_fallback_slug(client, &base).await
            }
            None => None,
        };

        if let Some(prod) = fallback_product {
            // Avoid overriding a release-year mismatch rejection with a blind HEAD hit
            if !decision.reason.contains("Release year mismatch") {
                return MatchDecision {
                    status: MatchStatus::NeedsReview,
                    product: Some(prod),
                    reason: "Direct GOG store URL found via HEAD fallback (verify edition/year)"
                        .to_string(),
                };
            }
        }
    }

    decision
}

/// Concurrently check a batch of `(appid, title, release_year)` items against GOG with bounded concurrency.
pub async fn check_games_batch_on_gog<F>(
    client: &Client,
    items: Vec<(u32, String, Option<i32>)>,
    concurrency: usize,
    on_progress: F,
) -> Vec<(u32, MatchDecision)>
where
    F: Fn(SyncProgressEvent) + Send + Sync + 'static,
{
    let total = items.len();
    let completed = Arc::new(AtomicUsize::new(0));
    let last_emit = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1)));
    let on_progress = Arc::new(on_progress);

    stream::iter(items)
        .map(|(appid, title, release_year)| {
            let client = client.clone();
            let completed = Arc::clone(&completed);
            let last_emit = Arc::clone(&last_emit);
            let on_progress = Arc::clone(&on_progress);
            async move {
                let decision = check_single_game_on_gog(&client, &title, release_year).await;
                let done = completed.fetch_add(1, Ordering::SeqCst) + 1;
                let should_emit = if done == 1 || done == total {
                    true
                } else if let Ok(mut guard) = last_emit.lock() {
                    if guard.elapsed() >= Duration::from_millis(80) {
                        *guard = Instant::now();
                        true
                    } else {
                        false
                    }
                } else {
                    false
                };
                if should_emit {
                    on_progress(SyncProgressEvent {
                        phase: "gog_check".to_string(),
                        current: done,
                        total,
                        current_title: Some(title),
                        message: format!("Checking GOG catalog ({}/{})", done, total),
                    });
                }
                (appid, decision)
            }
        })
        .buffer_unordered(concurrency.clamp(1, 12))
        .collect()
        .await
}
