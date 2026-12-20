//! Group placement and the class arcs that hold the ascendancy trees.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;

use super::super::super::{TreeClass, TreeGroup, layout::orbit_radii};
use super::super::source::Group;
use super::classes::{SHARED_ASCENDANCY, class_starts};
use super::node_id;
use super::source::{Node, SourceTree};
use crate::extract::lua_number;

pub(super) fn groups(
    source: &SourceTree,
    classes: &mut [TreeClass],
    distances: &BTreeMap<String, i32>,
) -> Result<Vec<TreeGroup>, String> {
    let mut groups = source
        .groups
        .iter()
        .map(|(&id, group)| Ok((id, group_data(source, id, group)?)))
        .collect::<Result<BTreeMap<_, _>, String>>()?;
    let placement = Placement::new(source, &groups)?;
    for node in class_starts(source) {
        placement.place(source, node, &mut groups, classes, distances)?;
    }

    place_shared_ascendancy(classes);
    for group in groups.values_mut() {
        group.x = lua_number(group.x);
        group.y = lua_number(group.y);
    }
    for background in classes
        .iter_mut()
        .flat_map(|class| &mut class.ascendancies)
        .filter_map(|asc| asc.background.as_mut())
    {
        background.x = lua_number(background.x);
        background.y = lua_number(background.y);
    }
    Ok(groups.into_values().collect())
}

fn group_data(source: &SourceTree, id: u32, group: &Group) -> Result<TreeGroup, String> {
    let mut orbits = group.orbits.clone();
    orbits.sort_unstable();
    orbits.dedup();
    let nodes = group
        .nodes
        .iter()
        .filter(|id| {
            source
                .node(id)
                .is_some_and(|node| !node.flags.mastery.enabled())
        })
        .map(|id| node_id(id))
        .collect::<Result<_, _>>()?;
    let round = |value: f64| ((value * 100.0) + 0.5).floor() / 100.0;
    Ok(TreeGroup {
        id,
        x: round(group.x),
        y: round(group.y),
        orbits,
        nodes,
        background: None,
    })
}

#[derive(Default)]
struct AscendancyGroups<'a> {
    start: Option<&'a Node>,
    groups: BTreeSet<u32>,
}

struct Placement<'a> {
    ascendancies: BTreeMap<&'a str, AscendancyGroups<'a>>,
    slots: BTreeMap<u32, u32>,
    radius: f64,
}

impl<'a> Placement<'a> {
    fn new(source: &'a SourceTree, groups: &BTreeMap<u32, TreeGroup>) -> Result<Self, String> {
        let mut ascendancies: BTreeMap<&str, AscendancyGroups<'_>> = BTreeMap::new();
        let mut slots = BTreeMap::new();
        let mut bounds = Bounds::default();

        for node in source.nodes.values().filter(|node| node.id.is_some()) {
            let max_index = slots.entry(node.orbit).or_insert(1);
            *max_index = (*max_index).max(node.orbit_index);
            if let Some(id) = &node.ascendancy_id {
                let info = ascendancies.entry(id).or_default();
                info.groups.insert(node.group);
                if node.flags.ascendancy_start.enabled() {
                    info.start = Some(node);
                }
            } else {
                bounds.include(group_at(groups, node.group)?);
            }
        }
        for (orbit, count) in &mut slots {
            if *orbit > 0 {
                *count = count.div_ceil(12) * 12;
            }
        }
        Ok(Self {
            ascendancies,
            slots,
            radius: f64::midpoint(bounds.span(), 700.0) + 2800.0,
        })
    }

    fn place(
        &self,
        source: &SourceTree,
        start: &Node,
        groups: &mut BTreeMap<u32, TreeGroup>,
        classes: &mut [TreeClass],
        distances: &BTreeMap<String, i32>,
    ) -> Result<(), String> {
        let group = group_at(groups, start.group)?;
        let direction = group.y.atan2(group.x);
        let class_names: BTreeSet<_> = start
            .class_start_index
            .iter()
            .filter_map(|&id| source.classes.get(id))
            .map(|class| class.name.as_str())
            .collect();
        let asc = classes
            .iter_mut()
            .filter(|class| class_names.contains(class.name.as_str()))
            .flat_map(|class| &mut class.ascendancies);
        let mut asc: Vec<_> = asc.collect();
        let count = u32::try_from(asc.len()).map_err(|err| err.to_string())?;
        let span = 12.0 * f64::from(count.saturating_sub(1));
        let first_angle = direction - (span / 2.0).to_radians();
        let mut slot = 0;
        for asc in &mut asc {
            let Some(id) = asc.internal_id.as_deref() else {
                continue;
            };
            let Some(info) = self.ascendancies.get(id) else {
                continue;
            };
            let Some(start) = info.start else { continue };
            let Some(background) = &mut asc.background else {
                continue;
            };
            let angle = first_angle + f64::from(slot) * 12.0_f64.to_radians();
            background.x = self.radius * angle.cos();
            background.y = self.radius * angle.sin();

            let distance = f64::from(distances.get(id).copied().unwrap_or(1332));
            let x = background.x + direction.cos() * distance;
            let y = background.y + direction.sin() * distance;
            self.translate(info, start, groups, (x, y))?;
            slot += 1;
        }
        Ok(())
    }

    fn translate(
        &self,
        info: &AscendancyGroups<'_>,
        start: &Node,
        groups: &mut BTreeMap<u32, TreeGroup>,
        (x, y): (f64, f64),
    ) -> Result<(), String> {
        let orbit = start.orbit as usize;
        let radius = orbit_radii(Game::Poe2)
            .get(orbit)
            .ok_or_else(|| format!("unknown orbit {}", start.orbit))?;
        let slots = self
            .slots
            .get(&start.orbit)
            .ok_or_else(|| format!("missing orbit {}", start.orbit))?;
        let angle = (360.0 * f64::from(start.orbit_index) / f64::from(*slots)).to_radians();
        let group = group_at(groups, start.group)?;
        let offset_x = x - angle.sin() * radius - group.x;
        let offset_y = y + angle.cos() * radius - group.y;
        for id in &info.groups {
            let group = groups
                .get_mut(id)
                .ok_or_else(|| format!("missing group {id}"))?;
            group.x += offset_x;
            group.y += offset_y;
        }
        Ok(())
    }
}

fn group_at(groups: &BTreeMap<u32, TreeGroup>, id: u32) -> Result<&TreeGroup, String> {
    groups.get(&id).ok_or_else(|| format!("missing group {id}"))
}

fn place_shared_ascendancy(classes: &mut [TreeClass]) {
    let (original, replacement) = SHARED_ASCENDANCY;
    let anchor = classes
        .iter()
        .flat_map(|class| &class.ascendancies)
        .find(|asc| asc.name == original)
        .and_then(|asc| asc.background.as_ref())
        .map(|bg| (bg.x, bg.y));
    if let Some((x, y)) = anchor
        && let Some(background) = classes
            .iter_mut()
            .flat_map(|class| &mut class.ascendancies)
            .find(|asc| asc.name == replacement)
            .and_then(|asc| asc.background.as_mut())
    {
        background.x = x;
        background.y = y;
    }
}

#[derive(Default)]
struct Bounds {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Bounds {
    fn include(&mut self, group: &TreeGroup) {
        self.min_x = self.min_x.min(group.x);
        self.max_x = self.max_x.max(group.x);
        self.min_y = self.min_y.min(group.y);
        self.max_y = self.max_y.max(group.y);
    }

    fn span(&self) -> f64 {
        (self.max_x - self.min_x).max(self.max_y - self.min_y)
    }
}
