pub mod api;
pub mod paste;
pub mod vdf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SteamGame {
    pub appid: u32,
    pub title: String,
    pub owned_on_steam: bool,
    pub on_wishlist: bool,
    pub playtime_minutes: u32,
    pub release_year: Option<i32>,
    pub source: String,
}
