use crate::models::{
    AchievementGameSummary, AchievementPlatform, AchievementRecord, AchievementSyncStatus,
    GogOAuthSession,
};
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct GogAchievementsResponse {
    #[serde(default)]
    items: Vec<GogAchievementRaw>,
}

#[derive(Deserialize)]
struct GogAchievementRaw {
    id: Option<Value>,
    achievement_key: Option<String>,
    #[serde(default = "default_true")]
    visible: bool,
    name: Option<String>,
    description: Option<String>,
    image_url_unlocked: Option<String>,
    image_url_locked: Option<String>,
    date_unlocked: Option<String>,
    rarity: Option<Value>,
}

fn default_true() -> bool {
    true
}

fn parse_rarity(val: Option<&Value>) -> Option<f32> {
    let v = val?;
    let raw = v
        .as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().trim_end_matches('%').parse::<f64>().ok()))?;
    Some(raw.clamp(0.0, 100.0) as f32)
}

fn parse_rfc3339_ts(raw: Option<&str>) -> Option<i64> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.timestamp())
}

pub fn parse_gog_achievements_json(
    game_id: &str,
    body: &str,
) -> Result<Vec<AchievementRecord>, String> {
    let parsed: GogAchievementsResponse = serde_json::from_str(body)
        .map_err(|e| format!("Invalid GOG achievements JSON: {}", e))?;

    let mut out = Vec::with_capacity(parsed.items.len());
    for (idx, item) in parsed.items.into_iter().enumerate() {
        let key = item
            .achievement_key
            .filter(|s| !s.trim().is_empty())
            .or_else(|| match item.id {
                Some(Value::String(s)) if !s.trim().is_empty() => Some(s),
                Some(Value::Number(n)) => Some(n.to_string()),
                _ => None,
            })
            .unwrap_or_else(|| format!("gog_{}", idx));

        let name = item
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&key)
            .to_string();
        let description = item
            .description
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let unlocked_at = parse_rfc3339_ts(item.date_unlocked.as_deref());
        let unlocked = unlocked_at.is_some();
        let rarity_pct = parse_rarity(item.rarity.as_ref());

        out.push(AchievementRecord {
            platform: AchievementPlatform::Gog,
            game_id: game_id.to_string(),
            achievement_key: key,
            sort_order: idx as u32,
            name,
            description,
            hidden: !item.visible,
            unlocked,
            unlocked_at,
            rarity_pct,
            icon_unlocked_url: item.image_url_unlocked.filter(|s| !s.trim().is_empty()),
            icon_locked_url: item.image_url_locked.filter(|s| !s.trim().is_empty()),
        });
    }

    Ok(out)
}

fn is_allowed_gog_manifest_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw.trim()) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    let host = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    host == "gog.com"
        || host.ends_with(".gog.com")
        || host.ends_with(".gog-statics.com")
        || host.ends_with(".gogcdn.net")
}

/// Attempt to discover a GOG game's Galaxy `client_id` when it differs from `product_id`.
async fn resolve_galaxy_client_id(
    client: &Client,
    session: &GogOAuthSession,
    product_id: &str,
) -> Option<String> {
    for os in ["windows", "linux", "osx"] {
        let url = format!(
            "https://content-system.gog.com/products/{}/os/{}/builds?generation=2",
            urlencoding::encode(product_id),
            os
        );
        let Ok(resp) = client
            .get(&url)
            .bearer_auth(&session.access_token)
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(doc) = resp.json::<Value>().await else {
            continue;
        };
        let Some(items) = doc.get("items").and_then(Value::as_array) else {
            continue;
        };
        for b in items {
            if let Some(cid) = b
                .get("client_id")
                .or_else(|| b.get("clientId"))
                .and_then(|v| match v {
                    Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                })
            {
                if cid != product_id {
                    return Some(cid);
                }
            }
            // Also check build manifest link if present (v2 meta JSON often carries `clientId`)
            if let Some(link) = b.get("link").and_then(Value::as_str) {
                if is_allowed_gog_manifest_url(link) {
                    if let Ok(mresp) = client.get(link).send().await {
                        if mresp.status().is_success() {
                            if let Ok(mdoc) = mresp.json::<Value>().await {
                                if let Some(cid) = mdoc
                                    .get("clientId")
                                    .or_else(|| mdoc.get("client_id"))
                                    .and_then(|v| match v {
                                        Value::String(s) if !s.trim().is_empty() => {
                                            Some(s.trim().to_string())
                                        }
                                        Value::Number(n) => Some(n.to_string()),
                                        _ => None,
                                    })
                                {
                                    if cid != product_id {
                                        return Some(cid);
                                    }
                                }
                            }
                        }
                    }
                }
                break;
            }
        }
    }
    None
}

async fn query_gameplay_achievements(
    client: &Client,
    session: &GogOAuthSession,
    client_id: &str,
) -> Result<(u16, String), String> {
    let url = format!(
        "https://gameplay.gog.com/clients/{}/users/{}/achievements",
        urlencoding::encode(client_id),
        urlencoding::encode(&session.user_id)
    );
    let resp = client
        .get(&url)
        .bearer_auth(&session.access_token)
        .header("X-Gog-Lc", "en-US")
        .send()
        .await
        .map_err(|e| format!("Failed to reach GOG gameplay API: {}", e))?;
    let status = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    Ok((status, body))
}

/// Fetch a single owned GOG game's achievements using the signed-in GOG OAuth session.
pub async fn fetch_gog_game_achievements(
    client: &Client,
    session: &GogOAuthSession,
    gog_product_id: &str,
    cached_client_id: Option<&str>,
) -> (AchievementGameSummary, Vec<AchievementRecord>) {
    let now = Utc::now().to_rfc3339();
    let mut active_client_id = cached_client_id
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(gog_product_id)
        .to_string();

    let first = query_gameplay_achievements(client, session, &active_client_id).await;
    let (mut code, mut body) = match first {
        Ok(pair) => pair,
        Err(e) => {
            return (
                AchievementGameSummary {
                    platform: AchievementPlatform::Gog,
                    game_id: gog_product_id.to_string(),
                    resolved_client_id: cached_client_id.map(str::to_string),
                    total_count: 0,
                    unlocked_count: 0,
                    status: AchievementSyncStatus::Error,
                    last_error: Some(e),
                    last_synced_at: Some(now),
                },
                Vec::new(),
            );
        }
    };

    // If product_id wasn't the Galaxy client_id, try discovering it from build metadata
    if (code == 404 || code == 403 || code == 400) && active_client_id == gog_product_id {
        if let Some(alt_cid) = resolve_galaxy_client_id(client, session, gog_product_id).await {
            if let Ok((retry_code, retry_body)) =
                query_gameplay_achievements(client, session, &alt_cid).await
            {
                if (200..300).contains(&retry_code) {
                    active_client_id = alt_cid;
                    code = retry_code;
                    body = retry_body;
                }
            }
        }
    }

    if (200..300).contains(&code) {
        match parse_gog_achievements_json(gog_product_id, &body) {
            Ok(items) => {
                let total_count = items.len() as u32;
                let unlocked_count = items.iter().filter(|a| a.unlocked).count() as u32;
                let status = if items.is_empty() {
                    AchievementSyncStatus::NoAchievements
                } else {
                    AchievementSyncStatus::Ok
                };
                return (
                    AchievementGameSummary {
                        platform: AchievementPlatform::Gog,
                        game_id: gog_product_id.to_string(),
                        resolved_client_id: Some(active_client_id),
                        total_count,
                        unlocked_count,
                        status,
                        last_error: None,
                        last_synced_at: Some(now),
                    },
                    items,
                );
            }
            Err(e) => {
                return (
                    AchievementGameSummary {
                        platform: AchievementPlatform::Gog,
                        game_id: gog_product_id.to_string(),
                        resolved_client_id: Some(active_client_id),
                        total_count: 0,
                        unlocked_count: 0,
                        status: AchievementSyncStatus::Error,
                        last_error: Some(e),
                        last_synced_at: Some(now),
                    },
                    Vec::new(),
                );
            }
        }
    }

    // Classic GOG games without Galaxy achievements commonly return 404 or 403 on gameplay.gog.com
    if code == 404 || code == 403 {
        return (
            AchievementGameSummary {
                platform: AchievementPlatform::Gog,
                game_id: gog_product_id.to_string(),
                resolved_client_id: None,
                total_count: 0,
                unlocked_count: 0,
                status: AchievementSyncStatus::NoAchievements,
                last_error: None,
                last_synced_at: Some(now),
            },
            Vec::new(),
        );
    }

    let err_msg = if code == 401 {
        "GOG OAuth session expired (HTTP 401). Please sign in to GOG again in Settings.".to_string()
    } else if code == 429 {
        "GOG API rate-limited (HTTP 429). Try again shortly.".to_string()
    } else {
        format!("GOG gameplay API returned HTTP {}", code)
    };

    (
        AchievementGameSummary {
            platform: AchievementPlatform::Gog,
            game_id: gog_product_id.to_string(),
            resolved_client_id: cached_client_id.map(str::to_string),
            total_count: 0,
            unlocked_count: 0,
            status: AchievementSyncStatus::Error,
            last_error: Some(err_msg),
            last_synced_at: Some(now),
        },
        Vec::new(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_gog_achievements_json() {
        let json = r#"{
            "items": [
                {
                    "id": "101",
                    "achievement_key": "witcher_lilac",
                    "visible": true,
                    "name": "Lilac and Gooseberries",
                    "description": "Find Yennefer of Vengerberg.",
                    "image_url_unlocked": "https://images.gog.com/u1.png",
                    "image_url_locked": "https://images.gog.com/l1.png",
                    "date_unlocked": "2025-03-14T21:40:00+00:00",
                    "rarity": 78.4
                },
                {
                    "id": "102",
                    "achievement_key": "witcher_secret",
                    "visible": false,
                    "name": "Secret Trophy",
                    "description": "Do something secret.",
                    "image_url_unlocked": "https://images.gog.com/u2.png",
                    "image_url_locked": "https://images.gog.com/l2.png",
                    "date_unlocked": null,
                    "rarity": "4.2"
                }
            ]
        }"#;
        let items = parse_gog_achievements_json("1207664643", json).unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].platform, AchievementPlatform::Gog);
        assert!(items[0].unlocked);
        assert!(!items[0].hidden);
        assert!(items[0].unlocked_at.is_some());
        assert_eq!(items[0].rarity_pct, Some(78.4));
        assert!(!items[1].unlocked);
        assert!(items[1].hidden);
        assert_eq!(items[1].rarity_pct, Some(4.2));
    }
}
