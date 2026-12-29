use crate::db::Database;
use crate::gog::heroic::HeroicGogLibrary;
use crate::gog::wishlist::{parse_gog_wishlist_json, GogWishlist};
use crate::gog::GogProduct;
use crate::matcher::to_gog_slug;
use crate::models::GogOAuthSession;
use chrono::Utc;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;

/// GOG Galaxy OAuth client ID (same public client used by GOG Galaxy / Heroic / gogdl / Heronite).
pub const GOG_CLIENT_ID: &str = "46899977096215655";
/// GOG Galaxy OAuth public desktop client secret.
const GOG_CLIENT_SECRET: &str =
    "9d85c43b1482497dbbce61f6e4aa173a433796eeae2ca8c5f6129f2dc4de46d9";
pub const GOG_REDIRECT_URI: &str = "https://embed.gog.com/on_login_success?origin=client";
pub const GOG_LOGIN_URL: &str = "https://auth.gog.com/auth?client_id=46899977096215655&redirect_uri=https%3A%2F%2Fembed.gog.com%2Fon_login_success%3Forigin%3Dclient&response_type=code&layout=galaxy";

const GOG_TOKEN_URL: &str = "https://auth.gog.com/token";
const TOKEN_REFRESH_MARGIN_SECS: i64 = 300;

/// Extract the authorization code from either a bare code or a full `on_login_success?...&code=...` URL.
pub fn extract_code(input: &str) -> Option<String> {
    let text = input.trim().trim_matches('"').trim_matches('\'');
    if text.is_empty() {
        return None;
    }
    if text.starts_with("http") {
        let parsed = url::Url::parse(text).ok()?;
        return parsed
            .query_pairs()
            .find(|(k, _)| k == "code")
            .map(|(_, v)| v.into_owned())
            .filter(|c| !c.is_empty());
    }
    (!text.contains(char::is_whitespace)).then(|| text.to_string())
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: String,
    expires_in: Option<i64>,
    user_id: Option<Value>,
}

fn parse_user_id(v: Option<Value>) -> Option<String> {
    match v? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Exchange an authorization code (from `keepfree-login --store gog` or manual browser paste)
/// for GOG OAuth tokens and fetch the signed-in user's username.
pub async fn exchange_code(client: &Client, input: &str) -> Result<GogOAuthSession, String> {
    let code = extract_code(input)
        .ok_or_else(|| "That does not look like a valid GOG authorization code or redirect URL.".to_string())?;

    let resp = client
        .get(GOG_TOKEN_URL)
        .query(&[
            ("client_id", GOG_CLIENT_ID),
            ("client_secret", GOG_CLIENT_SECRET),
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", GOG_REDIRECT_URI),
        ])
        .send()
        .await
        .map_err(|e| format!("Failed to reach GOG auth server: {}", e))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        let detail = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| {
                v.get("error_description")
                    .or_else(|| v.get("error"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("HTTP {}", status));
        return Err(format!("GOG rejected the authorization code: {}", detail));
    }

    let tok: TokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid token JSON from GOG: {}", e))?;

    let user_id = parse_user_id(tok.user_id)
        .ok_or_else(|| "GOG token response did not include user_id".to_string())?;

    let username = fetch_username(client, &user_id, &tok.access_token)
        .await
        .unwrap_or_else(|| user_id.clone());

    let expires_at = Utc::now().timestamp() + tok.expires_in.unwrap_or(3600);

    Ok(GogOAuthSession {
        user_id,
        username,
        access_token: tok.access_token,
        refresh_token: tok.refresh_token,
        expires_at,
    })
}

async fn fetch_username(client: &Client, user_id: &str, access_token: &str) -> Option<String> {
    let url = format!("https://users.gog.com/users/{}", urlencoding::encode(user_id));
    let resp = client
        .get(&url)
        .bearer_auth(access_token)
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let doc: Value = resp.json().await.ok()?;
    doc.get("username")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Refresh an expired GOG OAuth access token using the stored refresh token.
pub async fn refresh_session(
    client: &Client,
    session: &GogOAuthSession,
) -> Result<GogOAuthSession, String> {
    let resp = client
        .get(GOG_TOKEN_URL)
        .query(&[
            ("client_id", GOG_CLIENT_ID),
            ("client_secret", GOG_CLIENT_SECRET),
            ("grant_type", "refresh_token"),
            ("refresh_token", session.refresh_token.as_str()),
        ])
        .send()
        .await
        .map_err(|e| format!("Failed to refresh GOG token: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Your GOG sign-in expired (HTTP {}). Please sign in to GOG again.",
            resp.status()
        ));
    }

    let tok: TokenResponse = resp
        .json()
        .await
        .map_err(|e| format!("Invalid refresh JSON from GOG: {}", e))?;

    let user_id = parse_user_id(tok.user_id).unwrap_or_else(|| session.user_id.clone());
    let username = if session.username.is_empty() || session.username == session.user_id {
        fetch_username(client, &user_id, &tok.access_token)
            .await
            .unwrap_or_else(|| session.username.clone())
    } else {
        session.username.clone()
    };
    let expires_at = Utc::now().timestamp() + tok.expires_in.unwrap_or(3600);

    Ok(GogOAuthSession {
        user_id,
        username,
        access_token: tok.access_token,
        refresh_token: if tok.refresh_token.is_empty() {
            session.refresh_token.clone()
        } else {
            tok.refresh_token
        },
        expires_at,
    })
}

/// Loads the stored GOG OAuth session from SQLite and refreshes it automatically if near expiry.
pub async fn ensure_fresh_session(
    client: &Client,
    db: &Database,
) -> Result<Option<GogOAuthSession>, String> {
    let Some(session) = db.load_gog_oauth()? else {
        return Ok(None);
    };
    let now = Utc::now().timestamp();
    if session.expires_at > now + TOKEN_REFRESH_MARGIN_SECS && !session.access_token.is_empty() {
        return Ok(Some(session));
    }
    let refreshed = refresh_session(client, &session).await?;
    db.save_gog_oauth(&refreshed)?;
    Ok(Some(refreshed))
}

/// Fetch the signed-in user's owned GOG games using their OAuth Bearer token.
/// Works even when the user's GOG profile is completely private.
/// Uses `embed.gog.com/account/getFilteredProducts` (returns full titles + IDs directly)
/// and supplements with `galaxy-library.gog.com/users/{id}/releases` (Heronite's endpoint)
/// for any additional releases.
pub async fn fetch_authenticated_gog_library(
    client: &Client,
    session: &GogOAuthSession,
) -> Result<HeroicGogLibrary, String> {
    let mut lib = HeroicGogLibrary::empty();

    // 1. Primary paginated endpoint with full product titles & IDs
    let mut page = 1usize;
    loop {
        let url = format!(
            "https://embed.gog.com/account/getFilteredProducts?mediaType=1&page={}",
            page
        );
        let resp = client
            .get(&url)
            .bearer_auth(&session.access_token)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch authenticated GOG library: {}", e))?;

        if resp.status().as_u16() == 401 {
            return Err("GOG session expired (HTTP 401). Please sign in to GOG again.".to_string());
        }
        if !resp.status().is_success() {
            if page == 1 {
                break;
            }
            break;
        }

        let doc: Value = resp
            .json()
            .await
            .map_err(|e| format!("Invalid GOG library JSON: {}", e))?;

        let products = doc
            .get("products")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        if products.is_empty() {
            break;
        }

        for item in &products {
            let id = match item.get("id") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => String::new(),
            };
            if let Some(title) = item.get("title").and_then(Value::as_str) {
                lib.add_item(id, title.to_string());
            }
        }

        let total_pages = doc
            .get("totalPages")
            .and_then(Value::as_u64)
            .unwrap_or(1) as usize;
        if page >= total_pages || page >= 100 {
            break;
        }
        page += 1;
    }

    // 2. Supplement with Heronite's `galaxy-library.gog.com/users/{user_id}/releases`
    //    so any ID-only releases are also present in `app_ids` for exact ID matching.
    let mut next_token: Option<String> = None;
    for _ in 0..100 {
        let url = match &next_token {
            Some(tok) => format!(
                "https://galaxy-library.gog.com/users/{}/releases?page_token={}",
                urlencoding::encode(&session.user_id),
                urlencoding::encode(tok)
            ),
            None => format!(
                "https://galaxy-library.gog.com/users/{}/releases",
                urlencoding::encode(&session.user_id)
            ),
        };
        let Ok(resp) = client
            .get(&url)
            .bearer_auth(&session.access_token)
            .send()
            .await
        else {
            break;
        };
        if !resp.status().is_success() {
            break;
        }
        let Ok(doc) = resp.json::<Value>().await else {
            break;
        };
        if let Some(items) = doc.get("items").and_then(Value::as_array) {
            for item in items {
                if item.get("platform_id").and_then(Value::as_str) != Some("gog") {
                    continue;
                }
                let ext_id = match item.get("external_id") {
                    Some(Value::String(s)) if !s.is_empty() => s.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => continue,
                };
                lib.app_ids.insert(ext_id);
            }
        }
        match doc
            .get("next_page_token")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
        {
            Some(next) if next_token.as_deref() != Some(next) => {
                next_token = Some(next.to_string());
            }
            _ => break,
        }
    }

    Ok(lib)
}

/// Fetch the signed-in user's GOG wishlist using their OAuth Bearer token.
/// Works even when the user's GOG wishlist is Private.
pub async fn fetch_authenticated_gog_wishlist(
    client: &Client,
    session: &GogOAuthSession,
) -> Result<GogWishlist, String> {
    let mut wishlist = GogWishlist::empty();

    // 1. Primary: paginated `account/wishlist/search` returns full product objects + live prices
    let mut page = 1usize;
    let mut got_search_results = false;
    loop {
        let url = format!(
            "https://embed.gog.com/account/wishlist/search?hiddenFlag=0&mediaType=1&page={}&sortBy=date_added",
            page
        );
        let Ok(resp) = client
            .get(&url)
            .bearer_auth(&session.access_token)
            .send()
            .await
        else {
            break;
        };
        if !resp.status().is_success() {
            break;
        }
        let Ok(doc) = resp.json::<Value>().await else {
            break;
        };
        let prods = parse_gog_wishlist_json(&doc);
        if prods.is_empty() {
            break;
        }
        got_search_results = true;
        for p in prods {
            wishlist.add_product(p);
        }
        let total_pages = doc
            .get("totalPages")
            .and_then(Value::as_u64)
            .unwrap_or(1) as usize;
        if page >= total_pages || page >= 50 {
            break;
        }
        page += 1;
    }

    if got_search_results {
        return Ok(wishlist);
    }

    // 2. Fallback: `embed.gog.com/user/wishlist.json` returns `{"wishlist": {"<id>": true, ...}}`
    let resp = client
        .get("https://embed.gog.com/user/wishlist.json")
        .bearer_auth(&session.access_token)
        .send()
        .await
        .map_err(|e| format!("Failed to fetch authenticated GOG wishlist: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Authenticated GOG wishlist returned HTTP {}",
            resp.status()
        ));
    }

    let doc: Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid GOG wishlist JSON: {}", e))?;

    let ids: Vec<String> = doc
        .get("wishlist")
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter(|(_, v)| v.as_bool() == Some(true))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default();

    for chunk in ids.chunks(40) {
        let joined = chunk.join(",");
        let url = format!("https://api.gog.com/products?ids={}", joined);
        let Ok(r) = client.get(&url).send().await else {
            continue;
        };
        if !r.status().is_success() {
            continue;
        }
        let Ok(arr) = r.json::<Vec<Value>>().await else {
            continue;
        };
        for item in arr {
            let id = match item.get("id") {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => continue,
            };
            let Some(title) = item
                .get("title")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let slug = item
                .get("slug")
                .and_then(Value::as_str)
                .map(str::to_string)
                .unwrap_or_else(|| to_gog_slug(&title));
            wishlist.add_product(GogProduct {
                id,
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

    Ok(wishlist)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_gog_code() {
        assert_eq!(
            extract_code("https://embed.gog.com/on_login_success?origin=client&code=ABC_123")
                .as_deref(),
            Some("ABC_123")
        );
        assert_eq!(extract_code("  \"ABC_123\"\n").as_deref(), Some("ABC_123"));
        assert_eq!(
            extract_code("https://embed.gog.com/on_login_success?origin=client"),
            None
        );
        assert_eq!(extract_code("two words"), None);
        assert_eq!(extract_code(""), None);
    }
}
