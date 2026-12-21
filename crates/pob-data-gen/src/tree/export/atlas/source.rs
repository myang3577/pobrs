//! Fields of GGG's tagged `PoE 1` `atlastree-export` JSON (`data.json`, `ruthless.json`).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::super::{coordinate, graph::Flag};

#[derive(Deserialize)]
pub(super) struct SourceAtlasTree {
    #[serde(default)]
    pub ruthless: Flag,
    pub groups: BTreeMap<u32, SourceAtlasGroup>,
    pub nodes: BTreeMap<String, SourceAtlasNode>,
    pub constants: SourceConstants,
    pub points: SourcePoints,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceAtlasGroup {
    #[serde(deserialize_with = "coordinate")]
    pub x: f64,
    #[serde(deserialize_with = "coordinate")]
    pub y: f64,
    pub orbits: Vec<u32>,
    pub nodes: Vec<String>,
    #[serde(default)]
    pub is_proxy: Flag,
    pub background: Option<SourceAtlasBackground>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceAtlasBackground {
    pub image: String,
    #[serde(default)]
    pub is_half_image: Flag,
    #[serde(default, deserialize_with = "opt_coordinate")]
    pub offset_x: Option<f64>,
    #[serde(default, deserialize_with = "opt_coordinate")]
    pub offset_y: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SourceAtlasNode {
    pub name: String,
    pub group: Option<u32>,
    pub orbit: Option<u32>,
    pub orbit_index: Option<u32>,
    pub out: Vec<String>,
    pub r#in: Vec<String>,
    pub connections: Vec<SourceConnection>,
    pub stats: Option<Vec<String>>,
    pub is_mastery: Flag,
    pub is_keystone: Flag,
    pub is_notable: Flag,
    pub is_wormhole: Flag,
    pub is_multiple_choice_variant: Flag,
    pub is_proxy: Flag,
    pub variant_effects: Vec<SourceVariantEffect>,
    pub icon: Option<String>,
    pub reminder_text: Vec<String>,
    pub flavour_text: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceVariantEffect {
    pub effect: u32,
    pub stats: Vec<String>,
    #[serde(default)]
    pub reminder_text: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceConnection {
    pub to: String,
    pub orbit: u32,
    #[serde(default, deserialize_with = "opt_coordinate")]
    pub orbit_x: Option<f64>,
    #[serde(default, deserialize_with = "opt_coordinate")]
    pub orbit_y: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourcePoints {
    pub total_points: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SourceConstants {
    pub orbit_radii: Vec<f64>,
    pub skills_per_orbit: Vec<u32>,
}

fn opt_coordinate<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<f64>, D::Error> {
    let Some(number) = Option::<Box<serde_json::value::RawValue>>::deserialize(input)? else {
        return Ok(None);
    };
    let value = number
        .get()
        .parse::<f64>()
        .map_err(serde::de::Error::custom)?;
    if value.is_finite() {
        Ok(Some(value))
    } else {
        Err(serde::de::Error::custom(
            "passive tree coordinate must be finite",
        ))
    }
}
