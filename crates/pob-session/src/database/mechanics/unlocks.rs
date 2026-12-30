//! The passives that another passive, or an option of it, makes available (`PoE` 2).

use std::collections::{HashMap, HashSet};

use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};

use crate::database::entries::{PassiveText, option_nodes};
use crate::database::{
    DatabaseCategory, DetailSection, EffectGroup, EntryEffect, EntryId, EntryLink, SectionBody,
    TextBlock,
};

/// The passives of a tree with the passives that share their entry.
struct Entries<'a> {
    tree: &'a PassiveTreeData,
    by_text: HashMap<PassiveText<'a>, Vec<&'a TreeNode>>,
}

impl<'a> Entries<'a> {
    fn new(tree: &'a PassiveTreeData) -> Self {
        let mut by_text: HashMap<_, Vec<_>> = HashMap::new();
        for node in &tree.nodes {
            let text = PassiveText::of(tree, node);
            by_text.entry(text).or_default().push(node);
        }
        Self { tree, by_text }
    }

    /// The passives of the entry of `node`. The entry has the ID of the first one.
    fn passives_like(&self, node: &'a TreeNode) -> &[&'a TreeNode] {
        let passives = self.by_text.get(&PassiveText::of(self.tree, node));
        passives.map_or(&[], Vec::as_slice)
    }

    /// The link to the entry of `node`, with the name `name`.
    fn link(&self, node: &'a TreeNode, name: String) -> EntryLink {
        let first = self.passives_like(node).first().copied().unwrap_or(node);
        EntryLink {
            id: EntryId {
                category: DatabaseCategory::Passives,
                key: first.id.to_string(),
            },
            name,
        }
    }

    /// The names of the passives that `node` needs besides `unlocker`.
    fn other_needs(&self, node: &TreeNode, unlocker: &TreeNode) -> Option<String> {
        let ids = node.unlock_nodes.iter().filter(|id| **id != unlocker.id);
        let names: Vec<&str> = ids
            .filter_map(|&id| Some(self.tree.node(id)?.name.as_str()))
            .collect();
        (!names.is_empty()).then(|| format!("Also needs {}", names.join(" and ")))
    }

    /// The entries of `nodes` with their stats, by name. `None` without a passive.
    fn group(
        &self,
        title: &str,
        nodes: impl Iterator<Item = &'a TreeNode>,
        heading: impl Fn(&TreeNode) -> Option<String>,
    ) -> Option<EffectGroup> {
        let mut seen = HashSet::new();
        let mut rows: Vec<EntryEffect> = nodes
            .map(|node| EntryEffect {
                entry: self.link(node, node.name.clone()),
                effects: vec![TextBlock {
                    heading: heading(node),
                    lines: node.stats.clone(),
                }],
            })
            .filter(|row| seen.insert(row.entry.id.key.clone()))
            .collect();
        rows.sort_by(|a, b| a.entry.name.cmp(&b.entry.name));
        (!rows.is_empty()).then(|| EffectGroup {
            title: title.to_owned(),
            rows,
        })
    }

    /// The passives of which a player allocates one after `node`.
    fn options(&self, node: &'a TreeNode) -> Option<DetailSection> {
        let options = option_nodes(self.tree, node);
        let group = self.group("Choose one", options, |_| None);
        section("Options", group.into_iter().collect())
    }

    /// The passives that each option of `node` makes available.
    fn unlocked_by_options(&self, node: &'a TreeNode) -> Option<DetailSection> {
        let groups = node.variants.iter().filter_map(|option| {
            let nodes = self.tree.nodes.iter().filter(|other| {
                other.variant_requirement.is_some_and(|needed| {
                    needed.node_id == node.id && needed.effect_id == Some(option.effect_id)
                })
            });
            self.group(&option.name, nodes, |_| None)
        });
        section("Passives of each option", groups.collect())
    }

    /// The passives that `node` makes available.
    fn unlocked(&self, node: &'a TreeNode) -> Option<DetailSection> {
        let group = |title, is_small: bool| {
            let nodes = self.tree.nodes.iter().filter(|other| {
                other.unlock_nodes.contains(&node.id)
                    && (other.kind == NodeKind::Normal) == is_small
            });
            self.group(title, nodes, |other| self.other_needs(other, node))
        };
        let groups = [group("Notables", false), group("Small passives", true)];
        section("Unlocks", groups.into_iter().flatten().collect())
    }

    /// The passives that make `node` available. `None` when the tree has the same passive without
    /// this condition.
    fn needs(&self, node: &'a TreeNode) -> Option<DetailSection> {
        let is_same = |other: &&TreeNode| {
            other.unlock_nodes == node.unlock_nodes
                && other.variant_requirement == node.variant_requirement
        };
        if !self.passives_like(node).iter().all(is_same) {
            return None;
        }
        let option = node.variant_requirement.and_then(|needed| {
            let parent = self.tree.node(needed.node_id)?;
            let option = parent.variant(needed.effect_id?)?;
            Some(self.link(parent, format!("{}: {}", parent.name, option.name)))
        });
        let nodes = node.unlock_nodes.iter();
        let nodes = nodes.filter_map(|&id| self.tree.node(id));
        let links: Vec<EntryLink> = nodes
            .map(|other| self.link(other, other.name.clone()))
            .chain(option)
            .collect();
        let title = match links.len() {
            0 => return None,
            1 => "Unlocked by",
            _ => "Unlocked by all of",
        };
        Some(DetailSection {
            title: title.to_owned(),
            body: SectionBody::Links(links),
        })
    }
}

/// The section `title` with `groups`. `None` without a group.
fn section(title: &str, groups: Vec<EffectGroup>) -> Option<DetailSection> {
    (!groups.is_empty()).then(|| DetailSection {
        title: title.to_owned(),
        body: SectionBody::Effects { note: None, groups },
    })
}

/// The passives that `node` of `tree` makes available, and those that make it available.
pub(in crate::database) fn sections<'a>(
    tree: &'a PassiveTreeData,
    node: &'a TreeNode,
) -> Vec<DetailSection> {
    let entries = Entries::new(tree);
    let sections = [
        entries.options(node),
        entries.unlocked_by_options(node),
        entries.unlocked(node),
        entries.needs(node),
    ];
    sections.into_iter().flatten().collect()
}
