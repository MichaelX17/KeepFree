pub mod achievements;
pub mod catalog;
pub mod heroic;
pub mod oauth;
pub mod wishlist;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GogProduct {
    pub id: String,
    pub title: String,
    pub slug: String,
    pub url: String,
    pub release_year: Option<i32>,
    pub coming_soon: bool,
    pub base_price: Option<f64>,
    pub final_price: Option<f64>,
    pub discount_percent: Option<i32>,
    pub currency: Option<String>,
    pub product_type: Option<String>,
}
