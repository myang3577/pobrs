//! Group fields shared by the tagged GGG tree exports.

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Group {
    #[serde(deserialize_with = "super::coordinate")]
    pub x: f64,
    #[serde(deserialize_with = "super::coordinate")]
    pub y: f64,
    pub orbits: Vec<u32>,
    pub nodes: Vec<String>,
    #[serde(default)]
    pub is_proxy: bool,
    pub background: Option<Background>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Background {
    pub image: String,
    #[serde(default)]
    pub is_half_image: bool,
}
