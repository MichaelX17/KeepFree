use crate::models::{
    AchievementGameSummary, AchievementPlatform, AchievementRecord, AchievementSyncStatus,
    AppSettings, SteamCefAccess,
};
use crate::steam::cef_client::{check_access, read_achievements_from_cef_at_addr, CefSession};
use chrono::Utc;
use regex::Regex;
use reqwest::Client;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

#[derive(Debug)]
pub struct SteamAchievementFetch {
    pub status: AchievementSyncStatus,
    pub items: Vec<AchievementRecord>,
    pub error: Option<String>,
}

/// Fetch public global achievement unlock percentages (requires no Steam API key).
pub async fn fetch_global_percentages(client: &Client, appid: u32) -> HashMap<String, f32> {
    #[derive(Deserialize)]
    struct Resp {
        achievementpercentages: Option<Inner>,
    }
    #[derive(Deserialize)]
    struct Inner {
        #[serde(default)]
        achievements: Vec<Entry>,
    }
    #[derive(Deserialize)]
    struct Entry {
        name: String,
        percent: serde_json::Value,
    }

    let url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={}",
        appid
    );
    let Ok(resp) = client.get(&url).send().await else {
        return HashMap::new();
    };
    if !resp.status().is_success() {
        return HashMap::new();
    }
    let Ok(parsed) = resp.json::<Resp>().await else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for entry in parsed
        .achievementpercentages
        .map(|i| i.achievements)
        .unwrap_or_default()
    {
        let pct = entry
            .percent
            .as_f64()
            .or_else(|| entry.percent.as_str().and_then(|s| s.parse::<f64>().ok()));
        if let Some(p) = pct {
            map.insert(entry.name, p.clamp(0.0, 100.0) as f32);
        }
    }
    map
}

#[derive(Deserialize)]
struct PlayerAchResp {
    playerstats: Option<PlayerStatsInner>,
}
#[derive(Deserialize)]
struct PlayerStatsInner {
    #[serde(default)]
    success: bool,
    error: Option<String>,
    #[serde(default)]
    achievements: Vec<PlayerAchItem>,
}
#[derive(Deserialize)]
struct PlayerAchItem {
    apiname: String,
    #[serde(default)]
    achieved: i32,
    #[serde(default)]
    unlocktime: i64,
    name: Option<String>,
    description: Option<String>,
}

#[derive(Deserialize)]
struct SchemaResp {
    game: Option<SchemaGame>,
}
#[derive(Deserialize)]
struct SchemaGame {
    #[serde(rename = "availableGameStats")]
    available_game_stats: Option<SchemaStats>,
}
#[derive(Deserialize)]
struct SchemaStats {
    #[serde(default)]
    achievements: Vec<SchemaAchItem>,
}
#[derive(Deserialize)]
struct SchemaAchItem {
    name: String,
    #[serde(rename = "displayName")]
    display_name: Option<String>,
    #[serde(default)]
    hidden: i32,
    description: Option<String>,
    icon: Option<String>,
    icongray: Option<String>,
}

fn merge_web_api_payloads(
    appid: u32,
    player_json: &str,
    schema_json: Option<&str>,
    rarity_map: &HashMap<String, f32>,
) -> Result<SteamAchievementFetch, String> {
    let player: PlayerAchResp = serde_json::from_str(player_json)
        .map_err(|e| format!("Invalid Steam GetPlayerAchievements JSON: {}", e))?;
    let Some(stats) = player.playerstats else {
        return Err("Steam API returned empty playerstats".to_string());
    };
    let schema_items: Vec<SchemaAchItem> = schema_json
        .and_then(|s| serde_json::from_str::<SchemaResp>(s).ok())
        .and_then(|r| r.game)
        .and_then(|g| g.available_game_stats)
        .map(|s| s.achievements)
        .unwrap_or_default();

    if !stats.success {
        let err = stats.error.unwrap_or_else(|| "Unknown Steam API error".into());
        let lower = err.to_ascii_lowercase();
        if lower.contains("has no stats")
            || lower.contains("no achievements")
            || (lower.contains("internal server error")
                && schema_json.is_some()
                && schema_items.is_empty())
        {
            return Ok(SteamAchievementFetch {
                status: AchievementSyncStatus::NoAchievements,
                items: Vec::new(),
                error: None,
            });
        }
        return Err(format!("Steam API: {}", err));
    }

    let player_map: HashMap<String, PlayerAchItem> = stats
        .achievements
        .into_iter()
        .map(|a| (a.apiname.clone(), a))
        .collect();

    let game_id = appid.to_string();
    let mut out = Vec::new();

    if !schema_items.is_empty() {
        for (idx, sc) in schema_items.into_iter().enumerate() {
            let p = player_map.get(&sc.name);
            let unlocked = p.is_some_and(|x| x.achieved != 0);
            let unlocked_at = p
                .filter(|x| x.achieved != 0 && x.unlocktime > 0)
                .map(|x| x.unlocktime);
            let display_name = sc
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    p.and_then(|x| x.name.as_deref())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or(&sc.name)
                .to_string();
            let description = sc
                .description
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    p.and_then(|x| x.description.as_deref())
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                })
                .unwrap_or("")
                .to_string();
            let rarity_pct = rarity_map.get(&sc.name).copied();
            out.push(AchievementRecord {
                platform: AchievementPlatform::Steam,
                game_id: game_id.clone(),
                achievement_key: sc.name,
                sort_order: idx as u32,
                name: display_name,
                description,
                hidden: sc.hidden != 0,
                unlocked,
                unlocked_at,
                rarity_pct,
                icon_unlocked_url: sc.icon.filter(|s| !s.trim().is_empty()),
                icon_locked_url: sc.icongray.filter(|s| !s.trim().is_empty()),
            });
        }
    } else {
        for (idx, (_, p)) in player_map.into_iter().enumerate() {
            let unlocked = p.achieved != 0;
            let rarity_pct = rarity_map.get(&p.apiname).copied();
            out.push(AchievementRecord {
                platform: AchievementPlatform::Steam,
                game_id: game_id.clone(),
                name: p
                    .name
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&p.apiname)
                    .to_string(),
                description: p.description.unwrap_or_default().trim().to_string(),
                achievement_key: p.apiname,
                sort_order: idx as u32,
                hidden: false,
                unlocked,
                unlocked_at: if unlocked && p.unlocktime > 0 {
                    Some(p.unlocktime)
                } else {
                    None
                },
                rarity_pct,
                icon_unlocked_url: None,
                icon_locked_url: None,
            });
        }
    }

    let status = if out.is_empty() {
        AchievementSyncStatus::NoAchievements
    } else {
        AchievementSyncStatus::Ok
    };
    Ok(SteamAchievementFetch {
        status,
        items: out,
        error: None,
    })
}

async fn fetch_via_web_api(
    client: &Client,
    steam_id: &str,
    api_key: &str,
    appid: u32,
    rarity_map: &HashMap<String, f32>,
) -> Result<SteamAchievementFetch, String> {
    let player_url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?key={}&steamid={}&appid={}&l=english",
        urlencoding::encode(api_key.trim()),
        urlencoding::encode(steam_id),
        appid
    );
    let schema_url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?key={}&appid={}&l=english",
        urlencoding::encode(api_key.trim()),
        appid
    );

    let (player_res, schema_res) = tokio::join!(client.get(&player_url).send(), client.get(&schema_url).send());

    let player_resp = player_res.map_err(|e| format!("Steam Web API request failed: {}", e))?;
    if player_resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        return Err("Steam API rate-limited (HTTP 429). Try again shortly.".to_string());
    }
    let player_status = player_resp.status();
    let player_body = player_resp.text().await.unwrap_or_default();

    // Steam returns HTTP 400 with JSON `{ "playerstats": { "error": "Requested app has no stats", "success": false } }`
    if !player_status.is_success() && !player_body.contains("playerstats") {
        return Err(format!("Steam GetPlayerAchievements returned HTTP {}", player_status));
    }

    let schema_body = match schema_res {
        Ok(r) if r.status().is_success() => r.text().await.ok(),
        _ => None,
    };

    merge_web_api_payloads(appid, &player_body, schema_body.as_deref(), rarity_map)
}

fn decode_xml_text(raw: &str) -> String {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
        .unwrap_or(trimmed);
    inner
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{}>", tag);
    let close = format!("</{}>", tag);
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    Some(decode_xml_text(&block[start..end]))
}

pub fn parse_community_xml(
    appid: u32,
    xml: &str,
    rarity_map: &HashMap<String, f32>,
) -> Result<SteamAchievementFetch, String> {
    if let Some(err) = extract_xml_tag(xml, "error") {
        let lower = err.to_ascii_lowercase();
        if lower.contains("no stats") || lower.contains("not have") {
            return Ok(SteamAchievementFetch {
                status: AchievementSyncStatus::NoAchievements,
                items: Vec::new(),
                error: None,
            });
        }
        return Err(format!("Steam Community: {}", err));
    }
    if xml.contains("<privacyState>private</privacyState>")
        || xml.contains("<privacyState>friendsonly</privacyState>")
    {
        return Err(
            "Steam profile Game Details are private. Open Steam locally (zero-login CEF) or make Game Details public."
                .to_string(),
        );
    }

    static RE_ACH: OnceLock<Regex> = OnceLock::new();
    let re_ach = RE_ACH.get_or_init(|| {
        Regex::new(r#"(?s)<achievement\s+closed="([01])">(.*?)</achievement>"#).unwrap()
    });

    let game_id = appid.to_string();
    let mut items = Vec::new();
    for (idx, cap) in re_ach.captures_iter(xml).enumerate() {
        let closed = &cap[1] == "1";
        let block = &cap[2];
        let key = extract_xml_tag(block, "apiname").unwrap_or_default();
        if key.is_empty() {
            continue;
        }
        let name = extract_xml_tag(block, "name")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| key.clone());
        let description = extract_xml_tag(block, "description").unwrap_or_default();
        let icon_unlocked = extract_xml_tag(block, "iconClosed").filter(|s| !s.is_empty());
        let icon_locked = extract_xml_tag(block, "iconOpen").filter(|s| !s.is_empty());
        let unlocked_at = extract_xml_tag(block, "unlockTimestamp")
            .and_then(|s| s.parse::<i64>().ok())
            .filter(|&ts| ts > 0 && closed);
        let hidden = !closed && description.is_empty();
        let rarity_pct = rarity_map.get(&key).copied();

        items.push(AchievementRecord {
            platform: AchievementPlatform::Steam,
            game_id: game_id.clone(),
            achievement_key: key,
            sort_order: idx as u32,
            name,
            description,
            hidden,
            unlocked: closed,
            unlocked_at,
            rarity_pct,
            icon_unlocked_url: icon_unlocked,
            icon_locked_url: icon_locked,
        });
    }

    if items.is_empty() && !xml.contains("<achievements>") {
        return Ok(SteamAchievementFetch {
            status: AchievementSyncStatus::NoAchievements,
            items: Vec::new(),
            error: None,
        });
    }

    let status = if items.is_empty() {
        AchievementSyncStatus::NoAchievements
    } else {
        AchievementSyncStatus::Ok
    };
    Ok(SteamAchievementFetch {
        status,
        items,
        error: None,
    })
}

async fn fetch_via_community_xml(
    client: &Client,
    steam_id: &str,
    appid: u32,
    rarity_map: &HashMap<String, f32>,
) -> Result<SteamAchievementFetch, String> {
    let url = format!(
        "https://steamcommunity.com/profiles/{}/stats/{}/?tab=achievements&xml=1",
        urlencoding::encode(steam_id),
        appid
    );
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Steam Community XML request failed: {}", e))?;
    if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(
            "Steam Community rate-limited (HTTP 429). Open the Steam desktop client (zero-login CEF) or add a Steam Web API key in Settings."
                .to_string(),
        );
    }
    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(SteamAchievementFetch {
            status: AchievementSyncStatus::NoAchievements,
            items: Vec::new(),
            error: None,
        });
    }
    if !resp.status().is_success() {
        return Err(format!("Steam Community returned HTTP {}", resp.status()));
    }
    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed reading Steam Community XML: {}", e))?;
    parse_community_xml(appid, &body, rarity_map)
}

/// Fetch a single Steam game's achievements using the best available source:
/// 1) Running Steam client via CEF (zero API key, works on private profiles)
/// 2) Steam Web API (if API key + SteamID64 configured)
/// 3) Steam Community XML (if SteamID64 configured and profile is public)
pub async fn fetch_steam_game_achievements(
    client: &Client,
    settings: &AppSettings,
    appid: u32,
) -> (AchievementGameSummary, Vec<AchievementRecord>) {
    let cef_addr = if settings.steam_cef_enabled {
        let sp = settings.steam_path.clone();
        tokio::task::spawn_blocking(move || match check_access(&sp) {
            SteamCefAccess::Ready { addr } => Some(addr),
            _ => None,
        })
        .await
        .ok()
        .flatten()
    } else {
        None
    };
    fetch_steam_game_achievements_with_cef(client, settings, appid, cef_addr.as_deref()).await
}

/// Same as `fetch_steam_game_achievements` but reuses an already-probed CEF address (for fast Scan All).
pub async fn fetch_steam_game_achievements_with_cef(
    client: &Client,
    settings: &AppSettings,
    appid: u32,
    cef_addr: Option<&str>,
) -> (AchievementGameSummary, Vec<AchievementRecord>) {
    fetch_steam_game_achievements_with_session(client, settings, appid, cef_addr, None).await
}

/// Same as `fetch_steam_game_achievements_with_cef`, reusing a persistent `CefSession` WebSocket when provided.
pub async fn fetch_steam_game_achievements_with_session(
    client: &Client,
    settings: &AppSettings,
    appid: u32,
    cef_addr: Option<&str>,
    shared_session: Option<Arc<Mutex<Option<CefSession>>>>,
) -> (AchievementGameSummary, Vec<AchievementRecord>) {
    let game_id = appid.to_string();
    let now = Utc::now().to_rfc3339();
    let mut errors: Vec<String> = Vec::new();

    // 1. Try local Steam CEF client first if ready (zero external HTTP calls for 0-achievement games!)
    if let Some(addr) = cef_addr {
        let addr_owned = addr.to_string();
        let cef_res = tokio::task::spawn_blocking(move || {
            if let Some(sess_lock) = shared_session {
                let mut guard = sess_lock.lock().map_err(|e| e.to_string())?;
                if guard.is_none() {
                    *guard = Some(CefSession::connect(&addr_owned)?);
                }
                let attempt = guard.as_mut().unwrap().read_achievements(appid);
                match attempt {
                    Ok(items) => Ok(items),
                    Err(_) => {
                        // Reconnect once in case Steam closed the idle WebSocket
                        *guard = None;
                        let mut fresh = CefSession::connect(&addr_owned)?;
                        let retry = fresh.read_achievements(appid);
                        if retry.is_ok() {
                            *guard = Some(fresh);
                        }
                        retry
                    }
                }
            } else {
                read_achievements_from_cef_at_addr(&addr_owned, appid)
            }
        })
        .await
        .map_err(|e| format!("CEF worker failed: {}", e))
        .and_then(|r| r);

        match cef_res {
            Ok(raw_items) => {
                if raw_items.is_empty() {
                    return (
                        AchievementGameSummary {
                            platform: AchievementPlatform::Steam,
                            game_id,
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
                let needs_rarity = raw_items.iter().any(|r| r.rarity_pct.is_none());
                let rarity_map = if needs_rarity {
                    fetch_global_percentages(client, appid).await
                } else {
                    HashMap::new()
                };
                let items: Vec<AchievementRecord> = raw_items
                    .into_iter()
                    .enumerate()
                    .map(|(idx, r)| {
                        let rarity_pct =
                            r.rarity_pct.or_else(|| rarity_map.get(&r.key).copied());
                        AchievementRecord {
                            platform: AchievementPlatform::Steam,
                            game_id: game_id.clone(),
                            achievement_key: r.key,
                            sort_order: idx as u32,
                            name: r.name,
                            description: r.description,
                            hidden: r.hidden,
                            unlocked: r.unlocked,
                            unlocked_at: r.unlocked_at,
                            rarity_pct,
                            icon_unlocked_url: r.icon_unlocked_url,
                            icon_locked_url: r.icon_locked_url,
                        }
                    })
                    .collect();
                let total_count = items.len() as u32;
                let unlocked_count = items.iter().filter(|a| a.unlocked).count() as u32;
                return (
                    AchievementGameSummary {
                        platform: AchievementPlatform::Steam,
                        game_id,
                        resolved_client_id: None,
                        total_count,
                        unlocked_count,
                        status: AchievementSyncStatus::Ok,
                        last_error: None,
                        last_synced_at: Some(now),
                    },
                    items,
                );
            }
            Err(e) => errors.push(e),
        }
    }

    let rarity_map = fetch_global_percentages(client, appid).await;

    // 2. Steam Web API (if API key + resolved SteamID64 available)
    if let (Some(ref steam_id), false) = (
        &settings.resolved_steam_id,
        settings.steam_api_key.trim().is_empty(),
    ) {
        match fetch_via_web_api(client, steam_id, &settings.steam_api_key, appid, &rarity_map).await
        {
            Ok(fetched) => {
                let total_count = fetched.items.len() as u32;
                let unlocked_count = fetched.items.iter().filter(|a| a.unlocked).count() as u32;
                return (
                    AchievementGameSummary {
                        platform: AchievementPlatform::Steam,
                        game_id,
                        resolved_client_id: None,
                        total_count,
                        unlocked_count,
                        status: fetched.status,
                        last_error: fetched.error,
                        last_synced_at: Some(now),
                    },
                    fetched.items,
                );
            }
            Err(e) => errors.push(e),
        }
    }

    // 3. Steam Community public XML fallback
    if let Some(ref steam_id) = settings.resolved_steam_id {
        match fetch_via_community_xml(client, steam_id, appid, &rarity_map).await {
            Ok(fetched) => {
                let total_count = fetched.items.len() as u32;
                let unlocked_count = fetched.items.iter().filter(|a| a.unlocked).count() as u32;
                return (
                    AchievementGameSummary {
                        platform: AchievementPlatform::Steam,
                        game_id,
                        resolved_client_id: None,
                        total_count,
                        unlocked_count,
                        status: fetched.status,
                        last_error: fetched.error,
                        last_synced_at: Some(now),
                    },
                    fetched.items,
                );
            }
            Err(e) => errors.push(e),
        }
    }

    let final_err = if errors.is_empty() {
        "Open the Steam desktop client (zero-login CEF) or configure your Steam Profile / Web API key in Settings to load Steam achievements.".to_string()
    } else {
        errors.join(" | ")
    };

    (
        AchievementGameSummary {
            platform: AchievementPlatform::Steam,
            game_id,
            resolved_client_id: None,
            total_count: 0,
            unlocked_count: 0,
            status: AchievementSyncStatus::Error,
            last_error: Some(final_err),
            last_synced_at: Some(now),
        },
        Vec::new(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_web_api_payloads() {
        let player_json = r#"{
            "playerstats": {
                "success": true,
                "achievements": [
                    { "apiname": "ACH_ONE", "achieved": 1, "unlocktime": 1700000000 },
                    { "apiname": "ACH_SECRET", "achieved": 0, "unlocktime": 0 }
                ]
            }
        }"#;
        let schema_json = r#"{
            "game": {
                "availableGameStats": {
                    "achievements": [
                        {
                            "name": "ACH_ONE",
                            "displayName": "First Blood",
                            "hidden": 0,
                            "description": "Win your first match",
                            "icon": "https://cdn.example/one.jpg",
                            "icongray": "https://cdn.example/one_gray.jpg"
                        },
                        {
                            "name": "ACH_SECRET",
                            "displayName": "Hidden Ending",
                            "hidden": 1,
                            "description": "Find the secret boss",
                            "icon": "https://cdn.example/sec.jpg",
                            "icongray": "https://cdn.example/sec_gray.jpg"
                        }
                    ]
                }
            }
        }"#;
        let mut rarity = HashMap::new();
        rarity.insert("ACH_ONE".to_string(), 62.5);
        rarity.insert("ACH_SECRET".to_string(), 3.2);

        let res = merge_web_api_payloads(367520, player_json, Some(schema_json), &rarity).unwrap();
        assert_eq!(res.status, AchievementSyncStatus::Ok);
        assert_eq!(res.items.len(), 2);
        assert!(res.items[0].unlocked);
        assert_eq!(res.items[0].unlocked_at, Some(1700000000));
        assert_eq!(res.items[0].rarity_pct, Some(62.5));
        assert!(!res.items[1].unlocked);
        assert!(res.items[1].hidden);
        assert_eq!(res.items[1].rarity_pct, Some(3.2));
    }

    #[test]
    fn test_internal_server_error_with_empty_schema_is_no_achievements() {
        let player_json = r#"{"playerstats":{"error":"Internal server error","success":false}}"#;
        let schema_json = r#"{"game":{}}"#;
        let res =
            merge_web_api_payloads(223710, player_json, Some(schema_json), &HashMap::new())
                .unwrap();
        assert_eq!(res.status, AchievementSyncStatus::NoAchievements);
        assert!(res.items.is_empty());
    }

    #[test]
    fn test_parse_community_xml() {
        let xml = r#"<playerstats>
            <achievements>
                <achievement closed="1">
                    <iconClosed><![CDATA[https://cdn.cloudflare.steamstatic.com/a.jpg]]></iconClosed>
                    <iconOpen><![CDATA[https://cdn.cloudflare.steamstatic.com/a_gray.jpg]]></iconOpen>
                    <name><![CDATA[True &amp; Brave]]></name>
                    <apiname>ACH_BRAVE</apiname>
                    <description><![CDATA[Finish Chapter 1]]></description>
                    <unlockTimestamp>1710000000</unlockTimestamp>
                </achievement>
                <achievement closed="0">
                    <iconClosed><![CDATA[https://cdn.cloudflare.steamstatic.com/b.jpg]]></iconClosed>
                    <iconOpen><![CDATA[https://cdn.cloudflare.steamstatic.com/b_gray.jpg]]></iconOpen>
                    <name><![CDATA[Secret]]></name>
                    <apiname>ACH_HIDDEN</apiname>
                    <description></description>
                </achievement>
            </achievements>
        </playerstats>"#;
        let rarity = HashMap::from([("ACH_BRAVE".to_string(), 41.0_f32)]);
        let res = parse_community_xml(123, xml, &rarity).unwrap();
        assert_eq!(res.status, AchievementSyncStatus::Ok);
        assert_eq!(res.items.len(), 2);
        assert_eq!(res.items[0].name, "True & Brave");
        assert!(res.items[0].unlocked);
        assert_eq!(res.items[0].unlocked_at, Some(1710000000));
        assert_eq!(res.items[0].rarity_pct, Some(41.0));
        assert!(!res.items[1].unlocked);
        assert!(res.items[1].hidden);
    }
}
