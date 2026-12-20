//! Upstream ascendancy placement and extra passives that can be granted by Forbidden Jewels.

use std::collections::BTreeMap;
use std::path::Path;

use pob_core::item::escape_ggg_string;
use serde::Deserialize;

use super::super::{read_text, source::Group};
use super::source::{Node, SourceTree};
use crate::extract::lua_number;

#[derive(Deserialize)]
pub(super) struct Fixes {
    anchors: BTreeMap<String, [f64; 2]>,
    version_anchors: BTreeMap<String, BTreeMap<String, [f64; 2]>>,
    coordinate_precision: BTreeMap<String, CoordinatePrecision>,
    extra_nodes: Vec<ExtraNode>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CoordinatePrecision {
    Full,
    #[default]
    Lua,
}

#[derive(Deserialize)]
struct ExtraNode {
    id: u32,
    group: u32,
    name: String,
    ascendancy: String,
    offset: [f64; 2],
    icon: String,
    notable: bool,
    stats: Vec<String>,
    #[serde(default)]
    reminder_text: Vec<String>,
}

impl Fixes {
    pub(super) fn read(data_src: &Path) -> Result<Self, String> {
        let path = data_src.join("poe1/tree/ascendancies.toml");
        toml::from_str(&read_text(&path)?)
            .map_err(|err| format!("failed to parse {}: {err}", path.display()))
    }

    pub(super) fn apply(mut self, version: &str, tree: &mut SourceTree) -> Result<(), String> {
        let base_version = version
            .trim_end_matches("_alternate")
            .trim_end_matches("_ruthless");
        if let Some(anchors) = self.version_anchors.remove(base_version) {
            self.anchors.extend(anchors);
        }

        for node in tree.nodes.values_mut() {
            for line in node
                .stats
                .iter_mut()
                .flatten()
                .chain(&mut node.reminder_text)
            {
                *line = escape_ggg_string(line);
            }
            for effect in &mut node.mastery_effects {
                for line in &mut effect.stats {
                    *line = escape_ggg_string(line);
                }
            }
        }

        move_groups(tree, &self.anchors)?;
        for extra in self.extra_nodes {
            extra.add(&self.anchors, tree)?;
        }
        if !matches!(
            self.coordinate_precision.get(base_version),
            Some(CoordinatePrecision::Full)
        ) {
            for group in tree.groups.values_mut() {
                group.x = lua_number(group.x);
                group.y = lua_number(group.y);
            }
        }
        Ok(())
    }
}

fn move_groups(tree: &mut SourceTree, anchors: &BTreeMap<String, [f64; 2]>) -> Result<(), String> {
    let ascendancy = |group: &Group| -> Option<&str> {
        tree.nodes
            .get(group.nodes.first()?)?
            .ascendancy_name
            .as_deref()
    };
    let mut offsets = BTreeMap::new();
    for (group, name) in tree
        .groups
        .values()
        .filter_map(|group| Some((group, ascendancy(group)?)))
    {
        if group.nodes.iter().any(|id| {
            tree.nodes
                .get(id)
                .is_some_and(|node| node.is_ascendancy_start.enabled())
        }) {
            let [x, y] = anchors
                .get(name)
                .ok_or_else(|| format!("missing {name} ascendancy anchor"))?;
            offsets.insert(name, [x - group.x, y - group.y]);
        }
    }
    for group in tree.groups.values_mut() {
        if let Some(name) = ascendancy(group) {
            let [dx, dy] = offsets
                .get(name)
                .ok_or_else(|| format!("missing {name} ascendancy start"))?;
            group.x += dx;
            group.y += dy;
        }
    }
    Ok(())
}

impl ExtraNode {
    fn add(
        self,
        anchors: &BTreeMap<String, [f64; 2]>,
        tree: &mut SourceTree,
    ) -> Result<(), String> {
        let id = self.id.to_string();
        if tree.groups.contains_key(&self.group) || tree.nodes.contains_key(&id) {
            return Err(format!(
                "extra passive {id} collides with a GGG node or group"
            ));
        }
        let [x, y] = anchors
            .get(&self.ascendancy)
            .ok_or_else(|| format!("missing {} ascendancy anchor", self.ascendancy))?;
        tree.groups.insert(
            self.group,
            Group {
                x: x + self.offset[0],
                y: y + self.offset[1],
                orbits: vec![0],
                nodes: vec![id.clone()],
                is_proxy: false,
                background: None,
            },
        );
        tree.nodes.insert(
            id,
            Node {
                name: self.name,
                ascendancy_name: Some(self.ascendancy),
                group: Some(self.group),
                orbit: Some(0),
                orbit_index: Some(0),
                is_notable: self.notable.into(),
                icon: Some(self.icon),
                stats: Some(self.stats),
                reminder_text: self.reminder_text,
                ..Node::default()
            },
        );
        Ok(())
    }
}
