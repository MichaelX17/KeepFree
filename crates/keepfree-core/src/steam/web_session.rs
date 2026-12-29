use reqwest::Client;
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct SteamDynamicUserData {
    pub owned_appids: Vec<u32>,
    pub wishlist_appids: Vec<u32>,
}

#[derive(Debug, Deserialize)]
struct DynamicStoreUserDataRaw {
    #[serde(rename = "rgOwnedApps", default)]
    rg_owned_apps: Vec<u32>,
    #[serde(rename = "rgWishlist", default)]
    rg_wishlist: Vec<u32>,
}

/// Extract the SteamID64 prefix from a `steamLoginSecure` cookie value (`<steamid64>||<jwt>`).
pub fn extract_steam_id_from_cookie(cookie_val: &str) -> Option<String> {
    let decoded = urlencoding::decode(cookie_val)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| cookie_val.to_string());
    let prefix = decoded.split("||").next().unwrap_or("").trim();
    if prefix.len() == 17 && prefix.chars().all(|c| c.is_ascii_digit()) {
        Some(prefix.to_string())
    } else {
        None
    }
}

/// Fetch owned & wishlisted AppIDs from Steam's authenticated `dynamicstore/userdata/` endpoint
/// using the cookies captured by `keepfree-login --store steam`.
pub async fn fetch_dynamic_userdata(
    client: &Client,
    cookie_header: &str,
) -> Result<SteamDynamicUserData, String> {
    let resp = client
        .get("https://store.steampowered.com/dynamicstore/userdata/")
        .header(reqwest::header::COOKIE, cookie_header)
        .send()
        .await
        .map_err(|e| format!("Failed to reach Steam dynamicstore/userdata: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Steam dynamicstore/userdata returned HTTP {}",
            resp.status()
        ));
    }

    let raw: DynamicStoreUserDataRaw = resp
        .json()
        .await
        .map_err(|e| format!("Invalid Steam userdata JSON: {}", e))?;

    let mut owned = raw.rg_owned_apps;
    owned.retain(|&id| id > 0);
    owned.sort_unstable();
    owned.dedup();

    let mut wishlist = raw.rg_wishlist;
    wishlist.retain(|&id| id > 0);
    wishlist.sort_unstable();
    wishlist.dedup();

    Ok(SteamDynamicUserData {
        owned_appids: owned,
        wishlist_appids: wishlist,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_steam_id_from_cookie() {
        assert_eq!(
            extract_steam_id_from_cookie("76561198012345678%7C%7CeyJhbGciOi"),
            Some("76561198012345678".to_string())
        );
        assert_eq!(
            extract_steam_id_from_cookie("76561198012345678||token"),
            Some("76561198012345678".to_string())
        );
        assert_eq!(extract_steam_id_from_cookie("notanid||token"), None);
    }
}
