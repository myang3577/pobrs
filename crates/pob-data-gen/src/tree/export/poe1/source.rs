//! Fields of the tagged `PoE` 1 tree export that affect a tree bundle.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::super::{graph::Flag, source::Group};

#[derive(Deserialize)]
pub(super) struct SourceTree {
    pub classes: Vec<Class>,
    pub alternate_ascendancies: Vec<Ascendancy>,
    pub groups: BTreeMap<u32, Group>,
    pub nodes: BTreeMap<String, Node>,
    pub constants: Constants,
}

#[derive(Deserialize)]
pub(super) struct Class {
    pub name: String,
    pub base_str: u32,
    pub base_dex: u32,
    pub base_int: u32,
    pub ascendancies: Vec<Ascendancy>,
}

#[derive(Deserialize)]
pub(super) struct Ascendancy {
    pub id: String,
    pub name: String,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Node {
    pub name: String,
    pub ascendancy_name: Option<String>,
    pub class_start_index: Option<u32>,
    pub group: Option<u32>,
    pub orbit: Option<u32>,
    pub orbit_index: Option<u32>,
    pub out: Vec<String>,
    pub r#in: Vec<String>,
    pub stats: Option<Vec<String>>,
    pub granted_passive_points: u32,
    pub mastery_effects: Vec<MasteryEffect>,
    pub is_ascendancy_start: Flag,
    pub is_mastery: Flag,
    pub is_jewel_socket: Flag,
    pub is_keystone: Flag,
    pub is_notable: Flag,
    pub is_multiple_choice_option: Flag,
    pub is_proxy: Flag,
    pub recipe: Vec<String>,
    pub icon: Option<String>,
    pub inactive_icon: Option<String>,
    pub active_icon: Option<String>,
    pub active_effect_image: Option<String>,
    pub reminder_text: Vec<String>,
    pub flavour_text: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct MasteryEffect {
    pub effect: u32,
    pub stats: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Constants {
    pub orbit_radii: Vec<f64>,
    pub skills_per_orbit: Vec<u32>,
}
