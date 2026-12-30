use crate::matcher::{normalize_title, strip_edition_suffix, to_gog_slug};
use regex::Regex;
use reqwest::Client;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Debug, Clone)]
pub struct OwnedGogItem {
    pub id: String,
    pub title: String,
    pub slug: String,
}

#[derive(Debug, Clone)]
pub struct HeroicGogLibrary {
    pub items: Vec<OwnedGogItem>,
    pub normalized_titles: HashSet<String>,
    pub base_titles: HashSet<String>,
    pub app_ids: HashSet<String>,
    norm_to_id: HashMap<String, String>,
    base_to_id: HashMap<String, String>,
    pub count: usize,
}

impl HeroicGogLibrary {
    pub fn empty() -> Self {
        Self {
            items: Vec::new(),
            normalized_titles: HashSet::new(),
            base_titles: HashSet::new(),
            app_ids: HashSet::new(),
            norm_to_id: HashMap::new(),
            base_to_id: HashMap::new(),
            count: 0,
        }
    }

    pub fn add_item(&mut self, id: String, title: String) {
        let clean_title = title.trim().to_string();
        if clean_title.is_empty() {
            return;
        }
        let norm = normalize_title(&clean_title);
        let base = normalize_title(&strip_edition_suffix(&clean_title));
        if norm.is_empty() {
            return;
        }
        let already_have = (!id.is_empty() && self.app_ids.contains(&id))
            || self.normalized_titles.contains(&norm);
        if !id.is_empty() {
            self.app_ids.insert(id.clone());
            self.norm_to_id.entry(norm.clone()).or_insert_with(|| id.clone());
            if !base.is_empty() {
                self.base_to_id.entry(base.clone()).or_insert_with(|| id.clone());
            }
        }
        self.normalized_titles.insert(norm);
        if !base.is_empty() {
            self.base_titles.insert(base);
        }
        if !already_have {
            let slug = to_gog_slug(&clean_title);
            self.items.push(OwnedGogItem {
                id,
                title: clean_title,
                slug,
            });
        }
        self.count = self.items.len();
    }

    pub fn merge(&mut self, other: HeroicGogLibrary) {
        for item in other.items {
            self.add_item(item.id, item.title);
        }
    }

    pub fn find_owned_id(
        &self,
        gog_id: Option<&str>,
        title: &str,
        gog_title: Option<&str>,
    ) -> Option<String> {
        if let Some(id) = gog_id {
            let trimmed = id.trim();
            if !trimmed.is_empty() && self.app_ids.contains(trimmed) {
                return Some(trimmed.to_string());
            }
        }
        let check_against = |target: &str| -> Option<String> {
            let norm = normalize_title(target);
            if !norm.is_empty() {
                if let Some(id) = self.norm_to_id.get(&norm) {
                    return Some(id.clone());
                }
            }
            let base = normalize_title(&strip_edition_suffix(target));
            if !base.is_empty() {
                if let Some(id) = self.base_to_id.get(&base) {
                    return Some(id.clone());
                }
            }
            None
        };
        if let Some(gt) = gog_title {
            if let Some(found) = check_against(gt) {
                return Some(found);
            }
        }
        check_against(title)
    }

    pub fn is_owned(&self, gog_id: Option<&str>, title: &str, gog_title: Option<&str>) -> bool {
        if let Some(id) = gog_id {
            if !id.is_empty() && self.app_ids.contains(id) {
                return true;
            }
        }
        let check_title = |t: &str| {
            let norm = normalize_title(t);
            let base = normalize_title(&strip_edition_suffix(t));
            (!norm.is_empty() && self.normalized_titles.contains(&norm))
                || (!base.is_empty() && self.base_titles.contains(&base))
        };

        if let Some(gt) = gog_title {
            if check_title(gt) {
                return true;
            }
        }
        check_title(title)
    }
}

/// Candidate local paths for Heronite and Heroic Games Launcher full GOG library caches.
pub fn candidate_gog_library_paths() -> Vec<(&'static str, PathBuf)> {
    let home = dirs::home_dir().unwrap_or_default();
    vec![
        (
            "Heronite",
            home.join(".local/share/heronite/store_cache/gog_library.json"),
        ),
        (
            "Heroic",
            home.join(".config/heroic/store_cache/gog_library.json"),
        ),
        (
            "Heroic (Flatpak)",
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/store_cache/gog_library.json"),
        ),
        (
            "Heroic (Legacy)",
            home.join(".config/heroic/gog_store/library.json"),
        ),
        (
            "Heroic Flatpak (Legacy)",
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/gog_store/library.json"),
        ),
    ]
}

/// Auto-detect the best existing local Heronite / Heroic full GOG library JSON file.
pub fn detect_gog_library_path() -> Option<(&'static str, PathBuf)> {
    candidate_gog_library_paths()
        .into_iter()
        .find(|(_, p)| p.exists())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HeroicLibraryFile {
    Wrapped { games: Vec<HeroicEntryRaw> },
    Array(Vec<HeroicEntryRaw>),
}

#[derive(Deserialize)]
struct HeroicEntryRaw {
    #[serde(default)]
    app_name: Option<String>,
    #[serde(default)]
    title: Option<String>,
}

fn build_heroic_library(entries: Vec<HeroicEntryRaw>) -> HeroicGogLibrary {
    let mut lib = HeroicGogLibrary::empty();
    for entry in entries {
        let app_name = entry.app_name.as_deref().unwrap_or("").trim();
        if app_name == "gog-redist" {
            continue;
        }
        if let Some(title) = entry.title {
            if title.to_lowercase().contains("galaxy common redistributables") {
                continue;
            }
            lib.add_item(app_name.to_string(), title);
        }
    }
    lib
}

/// Parse Heronite / Heroic `gog_library.json` (or legacy `library.json`) without allocating unused fields.
pub fn parse_heroic_library_json(content: &str) -> Result<HeroicGogLibrary, String> {
    let parsed: HeroicLibraryFile = serde_json::from_str(content)
        .map_err(|e| format!("Invalid Heronite/Heroic GOG library JSON: {}", e))?;
    let entries = match parsed {
        HeroicLibraryFile::Wrapped { games } => games,
        HeroicLibraryFile::Array(games) => games,
    };
    Ok(build_heroic_library(entries))
}

/// Stream-load GOG library from the configured path, falling back to detected Heronite/Heroic caches.
pub fn load_heroic_gog_library(path: &Path) -> HeroicGogLibrary {
    let target = if path.exists() {
        Some(path.to_path_buf())
    } else {
        detect_gog_library_path().map(|(_, p)| p)
    };

    let Some(file_path) = target else {
        return HeroicGogLibrary::empty();
    };

    let Ok(file) = File::open(&file_path) else {
        return HeroicGogLibrary::empty();
    };
    let reader = BufReader::with_capacity(32 * 1024, file);
    match serde_json::from_reader::<_, HeroicLibraryFile>(reader) {
        Ok(HeroicLibraryFile::Wrapped { games }) => build_heroic_library(games),
        Ok(HeroicLibraryFile::Array(games)) => build_heroic_library(games),
        Err(_) => HeroicGogLibrary::empty(),
    }
}

#[derive(Deserialize)]
struct GogProfilePageRaw {
    #[serde(default)]
    pages: Option<u64>,
    #[serde(rename = "_embedded")]
    embedded: Option<GogProfileEmbeddedRaw>,
}

#[derive(Deserialize)]
struct GogProfileEmbeddedRaw {
    #[serde(default)]
    items: Vec<GogProfileItemRaw>,
}

#[derive(Deserialize)]
struct GogProfileItemRaw {
    game: Option<GogProfileGameRaw>,
}

#[derive(Deserialize)]
struct GogProfileGameRaw {
    id: Option<Value>,
    title: Option<String>,
}

/// Fetch owned GOG games from a public GOG profile (`https://www.gog.com/u/<username>/games/stats`).
pub async fn fetch_public_gog_profile_games(
    client: &Client,
    username_or_url: &str,
) -> Result<HeroicGogLibrary, String> {
    let trimmed = username_or_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(HeroicGogLibrary::empty());
    }

    static RE_U: OnceLock<Regex> = OnceLock::new();
    let re_u = RE_U.get_or_init(|| Regex::new(r"gog\.com/u/([^/?#]+)").unwrap());
    let username = if let Some(cap) = re_u.captures(trimmed) {
        cap[1].to_string()
    } else {
        trimmed.to_string()
    };

    let mut lib = HeroicGogLibrary::empty();
    let mut page = 1usize;

    loop {
        let url = format!(
            "https://www.gog.com/u/{}/games/stats?sort=recent_playtime&order=desc&page={}",
            urlencoding::encode(&username),
            page
        );
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch GOG profile '{}': {}", username, e))?;

        if !resp.status().is_success() {
            if page == 1 {
                return Err(format!(
                    "GOG public profile '{}' returned HTTP {} (make sure your GOG Games privacy is set to Public)",
                    username,
                    resp.status()
                ));
            }
            break;
        }

        let parsed: GogProfilePageRaw = resp
            .json()
            .await
            .map_err(|e| format!("Failed to parse GOG profile JSON: {}", e))?;

        let items = parsed
            .embedded
            .map(|e| e.items)
            .unwrap_or_default();

        if items.is_empty() {
            break;
        }

        for item in items {
            if let Some(game) = item.game {
                let id_str = match game.id {
                    Some(Value::String(s)) => s,
                    Some(Value::Number(n)) => n.to_string(),
                    _ => String::new(),
                };
                if let Some(title) = game.title {
                    lib.add_item(id_str, title);
                }
            }
        }

        let total_pages = parsed.pages.unwrap_or(1) as usize;
        if page >= total_pages || page >= 50 {
            break;
        }
        page += 1;
    }

    lib.count = lib.items.len();
    Ok(lib)
}

/// Deterministic synthetic u32 ID in 2_000_000_000..3_000_000_000 for GOG-only owned games.
pub fn synthetic_gog_owned_appid(gog_id: &str, slug: &str) -> u32 {
    if let Ok(n) = gog_id.parse::<u64>() {
        return 2_000_000_000 + (n % 999_999_999) as u32;
    }
    let mut hash: u32 = 2166136261;
    for b in slug.as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    2_000_000_000 + (hash % 999_999_999)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_owned_id_indexed_lookups() {
        let mut lib = HeroicGogLibrary::empty();
        lib.add_item("1207664643".into(), "The Witcher 3: Wild Hunt - Complete Edition".into());
        lib.add_item("1454315831".into(), "Hollow Knight".into());

        // Exact ID match
        assert_eq!(
            lib.find_owned_id(Some("1454315831"), "Other", None).as_deref(),
            Some("1454315831")
        );
        // Normalized title match
        assert_eq!(
            lib.find_owned_id(None, "Hollow Knight™", None).as_deref(),
            Some("1454315831")
        );
        // Edition-stripped base title match
        assert_eq!(
            lib.find_owned_id(None, "The Witcher 3: Wild Hunt", None).as_deref(),
            Some("1207664643")
        );
        // Unknown title
        assert_eq!(lib.find_owned_id(None, "Unowned Game", None), None);
    }
}
