//! The compare power report of upstream `CompareTab:ComparePowerBuilder`: the effect on the
//! active build of each passive node, item, socket group, support gem, and config value that the
//! compared build has.

use std::collections::{BTreeSet, HashSet, VecDeque};
use std::sync::Arc;

use pob_core::build_xml::{BuildDocument, ConfigInput, RawItem};
use pob_core::compare::item_identity;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::{Deserialize, Serialize};

use super::power_rows::{
    ComparePowerCategory, ComparePowerReport, ComparePowerRow, config_value_text, group_label,
    group_signature, normalized, support_name,
};
use crate::evaluate::{active_spec, available_workers, evaluate_parallel};
use crate::state::edit::{active_skill_set_mut, active_skill_set_ref, active_spec_mut};
use crate::state::gems::main_group_index;
use crate::state::items::{active_item_set_ref, assign_item_slot, next_item_id};
use crate::state::passive::stat_value;
use crate::{AppError, AppState, GameBundle, evaluate_build};

/// Node IDs from this value up are cluster jewel nodes.
const CLUSTER_NODE_OFFSET: u32 = 65_536;
const MAX_WORKERS: usize = 16;

/// The changes that the report tests. Upstream shows a check box for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one flag for each check box of upstream"
)]
pub struct ComparePowerCategories {
    /// Passive nodes of the compared build.
    pub tree: bool,
    /// Items and jewels of the compared build.
    pub items: bool,
    /// Socket groups that only the compared build has.
    pub skill_gems: bool,
    /// Support gems of the main skill of the compared build.
    pub support_gems: bool,
    /// Config values of the compared build.
    pub config: bool,
}

/// Copies of the active build, a compared build, and their game data for a report outside the
/// state lock.
#[derive(Debug, Clone)]
pub struct ComparePowerSnapshot {
    primary: BuildDocument,
    compared: BuildDocument,
    bundle: Arc<GameBundle>,
}

/// A change to test on a copy of the active build.
#[derive(Debug, Clone)]
struct Change {
    category: ComparePowerCategory,
    name: String,
    kind: ChangeKind,
    points: Option<u32>,
    node_id: Option<u32>,
    rarity: Option<String>,
}

#[derive(Debug, Clone)]
enum ChangeKind {
    Node(u32),
    Item {
        slot: String,
        item: RawItem,
    },
    /// A jewel in one socket, or the best of the sockets with `allocate` when it is not allocated.
    Jewel {
        item: RawItem,
        sockets: Vec<(u32, bool)>,
    },
    Group(Box<pob_core::build_xml::SkillGroup>),
    Support(Box<pob_core::build_xml::GemSpec>),
    Config(ConfigInput),
}

impl AppState {
    /// Copies the active build and the compared build at `index` for a power report.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, there is no compared build at `index`, or the game
    /// data is not loaded.
    pub fn compare_power_snapshot(&self, index: usize) -> Result<ComparePowerSnapshot, AppError> {
        let primary = self.active_build_ref()?.clone();
        let compared = self.compared_build(index)?.active_build_ref()?.clone();
        let bundle = self
            .bundle_shared(primary.game)
            .ok_or(AppError::BundleNotLoaded(primary.game))?;
        Ok(ComparePowerSnapshot {
            primary,
            compared,
            bundle,
        })
    }
}

fn item_name(item: &RawItem) -> (Option<String>, Option<String>) {
    let (rarity, name, base) = item_identity(&item.text);
    let name = match (name, base) {
        (Some(name), Some(base)) if name != base => Some(format!("{name}, {base}")),
        (name, base) => name.or(base),
    };
    (rarity, name)
}

fn slot_item<'a>(doc: &'a BuildDocument, slot: &str) -> Option<&'a RawItem> {
    let id = active_item_set_ref(doc)?
        .slots
        .iter()
        .find(|entry| entry.name == slot && entry.item_id != 0)?
        .item_id;
    doc.items.iter().find(|item| item.id == id)
}

fn socket_item(doc: &BuildDocument, node: u32) -> Option<&RawItem> {
    let id = *active_spec(doc)?.sockets.get(&node)?;
    doc.items.iter().find(|item| item.id == id)
}

/// Points from the allocated nodes of `allocated` to `target`, through nodes that a path can
/// cross. 1 when no path is found, as upstream counts a node without a path.
fn path_points(tree: &PassiveTreeData, allocated: &HashSet<u32>, target: u32) -> u32 {
    let mut seen: HashSet<u32> = allocated.clone();
    let mut queue: VecDeque<(u32, u32)> = allocated.iter().map(|&id| (id, 0)).collect();
    while let Some((current, depth)) = queue.pop_front() {
        for next in tree.neighbors(current) {
            if !seen.insert(next) {
                continue;
            }
            if next == target {
                return depth + 1;
            }
            let crossable = tree.node(next).is_some_and(|node| {
                node.ascendancy_name.is_none()
                    && !matches!(node.kind, NodeKind::Mastery | NodeKind::ClassStart)
            });
            if crossable {
                queue.push_back((next, depth + 1));
            }
        }
    }
    1
}

impl ComparePowerSnapshot {
    fn tree_changes(&self, changes: &mut Vec<Change>) -> Result<(), AppError> {
        let (Some(primary), Some(compared)) =
            (active_spec(&self.primary), active_spec(&self.compared))
        else {
            return Ok(());
        };
        let tree = self
            .bundle
            .tree_for_version(primary.tree_version.as_deref())?;
        let allocated: HashSet<u32> = primary.nodes.iter().copied().collect();
        let added: BTreeSet<u32> = compared
            .nodes
            .iter()
            .copied()
            .filter(|id| *id < CLUSTER_NODE_OFFSET && !allocated.contains(id))
            .collect();
        for id in added {
            let Some(node) = tree.node(id) else { continue };
            let kind_counts = matches!(
                node.kind,
                NodeKind::Normal | NodeKind::Notable | NodeKind::Keystone
            );
            if !kind_counts || node.ascendancy_name.is_some() || node.stats.is_empty() {
                continue;
            }
            changes.push(Change {
                category: ComparePowerCategory::Tree,
                name: node.name.clone(),
                kind: ChangeKind::Node(id),
                points: Some(path_points(tree, &allocated, id)),
                node_id: Some(id),
                rarity: None,
            });
        }
        Ok(())
    }

    fn item_changes(&self, ring3: bool, changes: &mut Vec<Change>) {
        let slots = match self.primary.game {
            pob_core::Game::Poe1 => &POE1_SLOTS[..],
            pob_core::Game::Poe2 => &POE2_SLOTS[..],
        };
        for slot in slots.iter().filter(|slot| ring3 || **slot != "Ring 3") {
            let Some(item) = slot_item(&self.compared, slot) else {
                continue;
            };
            let (rarity, name) = item_name(item);
            let current = slot_item(&self.primary, slot).map(|own| item_name(own).1);
            if current.is_some_and(|own| own == name) {
                continue;
            }
            changes.push(Change {
                category: ComparePowerCategory::Item,
                name: format!("{}, {slot}", name.as_deref().unwrap_or("Unknown")),
                kind: ChangeKind::Item {
                    slot: (*slot).to_owned(),
                    item: item.clone(),
                },
                points: None,
                node_id: None,
                rarity,
            });
        }
        self.jewel_changes(changes);
    }

    /// Jewels of the compared build (`GetJewelComparisonSlots`). A jewel in a socket that the
    /// active build does not allocate tries each jewel socket of the active build.
    fn jewel_changes(&self, changes: &mut Vec<Change>) {
        let (Some(primary), Some(compared)) =
            (active_spec(&self.primary), active_spec(&self.compared))
        else {
            return;
        };
        let Ok(tree) = self
            .bundle
            .tree_for_version(primary.tree_version.as_deref())
        else {
            return;
        };
        let allocated: HashSet<u32> = primary.nodes.iter().copied().collect();
        let primary_sockets: Vec<(u32, bool)> = tree
            .nodes
            .iter()
            .filter(|node| node.kind == NodeKind::JewelSocket)
            .map(|node| (node.id, allocated.contains(&node.id)))
            .collect();
        let labels = socket_labels(primary, tree);
        for &node in compared.sockets.keys() {
            let Some(item) = socket_item(&self.compared, node) else {
                continue;
            };
            let (rarity, name) = item_name(item);
            let current = socket_item(&self.primary, node).map(|own| item_name(own).1);
            if current.is_some_and(|own| own == name) {
                continue;
            }
            let label = labels
                .iter()
                .find(|(id, _)| *id == node)
                .map_or_else(|| format!("Jewel {node}"), |(_, label)| label.clone());
            let (label, sockets) = if allocated.contains(&node) {
                (label, vec![(node, true)])
            } else {
                (format!("{label} (best socket)"), primary_sockets.clone())
            };
            changes.push(Change {
                category: ComparePowerCategory::Item,
                name: format!("{}, {label}", name.as_deref().unwrap_or("Unknown")),
                kind: ChangeKind::Jewel {
                    item: item.clone(),
                    sockets,
                },
                points: None,
                node_id: None,
                rarity,
            });
        }
    }

    fn gem_changes(&self, categories: ComparePowerCategories, changes: &mut Vec<Change>) {
        let data = &self.bundle.data;
        let groups = |doc: &BuildDocument| {
            active_skill_set_ref(doc).map_or_else(Vec::new, |set| set.groups.clone())
        };
        let (own, other) = (groups(&self.primary), groups(&self.compared));
        if categories.skill_gems {
            let signatures: HashSet<String> = own
                .iter()
                .map(|group| group_signature(data, group))
                .collect();
            for group in &other {
                let signature = group_signature(data, group);
                if signature.is_empty() || signatures.contains(&signature) {
                    continue;
                }
                changes.push(Change {
                    category: ComparePowerCategory::SkillGem,
                    name: group_label(data, group),
                    kind: ChangeKind::Group(Box::new(group.clone())),
                    points: None,
                    node_id: None,
                    rarity: None,
                });
            }
        }
        let main = |doc: &BuildDocument, groups: &[pob_core::build_xml::SkillGroup]| {
            groups.get(main_group_index(doc)).cloned()
        };
        let (Some(own_main), Some(other_main)) =
            (main(&self.primary, &own), main(&self.compared, &other))
        else {
            return;
        };
        if !categories.support_gems {
            return;
        }
        let own_supports: HashSet<String> = own_main
            .gems
            .iter()
            .filter_map(|gem| support_name(data, gem))
            .collect();
        for gem in &other_main.gems {
            let Some(name) = support_name(data, gem) else {
                continue;
            };
            if own_supports.contains(&name) {
                continue;
            }
            changes.push(Change {
                category: ComparePowerCategory::SupportGem,
                name,
                kind: ChangeKind::Support(Box::new(gem.clone())),
                points: None,
                node_id: None,
                rarity: None,
            });
        }
    }

    fn config_changes(&self, changes: &mut Vec<Change>) {
        let inputs = |doc: &BuildDocument| {
            let set = doc
                .config_sets
                .iter()
                .find(|set| set.id == doc.active_config_set)
                .or_else(|| doc.config_sets.first());
            set.map_or_else(Vec::new, |set| set.inputs.clone())
        };
        let (own, other) = (inputs(&self.primary), inputs(&self.compared));
        let find = |inputs: &[ConfigInput], name: &str| {
            inputs.iter().find(|input| input.name() == name).cloned()
        };
        let mut seen = HashSet::new();
        let options = self.bundle.data.config_options.iter();
        for option in options.flat_map(|section| section.options.iter()) {
            if !seen.insert(option.name.as_str()) {
                continue;
            }
            let (mine, theirs) = (find(&own, &option.name), find(&other, &option.name));
            if normalized(option, mine.as_ref()) == normalized(option, theirs.as_ref()) {
                continue;
            }
            let Some(input) = theirs.clone() else {
                // The active build sets a value that the compared build does not set.
                continue;
            };
            let label = option.label.trim_end_matches(':');
            let from = config_value_text(option, mine.as_ref());
            let to = config_value_text(option, theirs.as_ref());
            changes.push(Change {
                category: ComparePowerCategory::Config,
                name: format!("{label}  ({from} -> {to})"),
                kind: ChangeKind::Config(input),
                points: None,
                node_id: None,
                rarity: None,
            });
        }
    }

    /// Calculates the report for `stat`, an output name of upstream `data.powerStatList`. Rows
    /// with no change of the stat are left out.
    ///
    /// # Errors
    ///
    /// Returns an error if the calculation of the active build fails.
    pub fn compute(
        &self,
        stat: &str,
        categories: ComparePowerCategories,
    ) -> Result<ComparePowerReport, AppError> {
        let base = evaluate_build(&self.primary, &self.bundle)?;
        let compared = evaluate_build(&self.compared, &self.bundle)?;
        let ring3 = [&base, &compared]
            .iter()
            .any(|output| output.flags.get("AdditionalRingSlot") == Some(&true));
        let mut changes = Vec::new();
        if categories.tree {
            self.tree_changes(&mut changes)?;
        }
        if categories.items {
            self.item_changes(ring3, &mut changes);
        }
        if categories.skill_gems || categories.support_gems {
            self.gem_changes(categories, &mut changes);
        }
        if categories.config {
            self.config_changes(&mut changes);
        }
        let before = stat_value(&base, stat);
        let indexed: Vec<(usize, &Change)> = changes.iter().enumerate().collect();
        let mut rows = evaluate_parallel(
            &indexed,
            available_workers(MAX_WORKERS),
            || (),
            |(), (index, change)| {
                let impact = self.impact(change, stat, before)?;
                (impact.is_finite() && impact != 0.0).then(|| (*index, row(change, impact, before)))
            },
        );
        rows.sort_by_key(|(index, _)| *index);
        Ok(ComparePowerReport {
            stat: stat.to_owned(),
            rows: rows.into_iter().map(|(_, row)| row).collect(),
        })
    }

    /// The change of `stat` when the active build takes `change`.
    fn impact(&self, change: &Change, stat: &str, before: f64) -> Option<f64> {
        let after = |edit: &dyn Fn(&mut BuildDocument) -> Option<()>| {
            let mut doc = self.primary.clone();
            edit(&mut doc)?;
            evaluate_build(&doc, &self.bundle)
                .ok()
                .map(|output| stat_value(&output, stat) - before)
        };
        match &change.kind {
            ChangeKind::Node(id) => after(&|doc| {
                active_spec_mut(doc)?.nodes.push(*id);
                Some(())
            }),
            ChangeKind::Item { slot, item } => after(&|doc| {
                let id = add_item(doc, item);
                assign_item_slot(doc, slot, id);
                Some(())
            }),
            ChangeKind::Jewel { item, sockets } => sockets
                .iter()
                .filter_map(|&(node, allocated)| {
                    after(&|doc| {
                        let id = add_item(doc, item);
                        let spec = active_spec_mut(doc)?;
                        if !allocated {
                            spec.nodes.push(node);
                        }
                        spec.sockets.insert(node, id);
                        Some(())
                    })
                })
                .reduce(f64::max),
            ChangeKind::Group(group) => after(&|doc| {
                active_skill_set_mut(doc)?.groups.push((**group).clone());
                Some(())
            }),
            ChangeKind::Support(gem) => after(&|doc| {
                let index = main_group_index(doc);
                let set = active_skill_set_mut(doc)?;
                set.groups.get_mut(index)?.gems.push((**gem).clone());
                Some(())
            }),
            ChangeKind::Config(input) => after(&|doc| {
                let set = crate::state::config::active_config_set_mut(doc);
                set.inputs.retain(|own| own.name() != input.name());
                set.inputs.push(input.clone());
                Some(())
            }),
        }
    }
}

fn add_item(doc: &mut BuildDocument, item: &RawItem) -> u32 {
    let id = next_item_id(doc);
    doc.items.push(RawItem { id, ..item.clone() });
    id
}

fn row(change: &Change, impact: f64, before: f64) -> ComparePowerRow {
    let percent = if before == 0.0 {
        0.0
    } else {
        impact / before.abs() * 100.0
    };
    ComparePowerRow {
        category: change.category,
        name: change.name.clone(),
        impact,
        percent,
        points: change.points,
        per_point: change
            .points
            .map(|points| impact / f64::from(points.max(1))),
        node_id: change.node_id,
        rarity: change.rarity.clone(),
    }
}

/// `Socket #<n>` of each allocated jewel socket, in node order, as upstream labels them.
fn socket_labels(
    spec: &pob_core::build_xml::TreeSpec,
    tree: &PassiveTreeData,
) -> Vec<(u32, String)> {
    let sockets: BTreeSet<u32> = spec
        .nodes
        .iter()
        .copied()
        .filter(|id| {
            tree.node(*id)
                .is_some_and(|node| node.kind == NodeKind::JewelSocket)
        })
        .collect();
    (1..)
        .zip(sockets)
        .map(|(number, node)| (node, format!("Socket #{number}")))
        .collect()
}

/// Slots that the report tests, in upstream order. `Ring 3` needs the extra ring slot.
const POE1_SLOTS: [&str; 16] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
];
const POE2_SLOTS: [&str; 16] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Charm 1",
    "Charm 2",
    "Charm 3",
];
