//! The filters of a poe.ninja builds search that match a build.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::PoeNinjaSearch;
use super::names::{support_name, unique_item_name};
use crate::views::one_based_index;
use crate::views::skill_views::{GemView, SkillGroupView};
use crate::views::tree::nodes::TreeNodeKind;
use crate::{BuildSession, BuildView, SessionError};

/// The XML of a build without an ascendancy has `ascendClassName="None"`.
const NO_ASCENDANCY: &str = "None";

/// Source of the synthetic group of on-kill explosions (`EnemyExplode`) that upstream generates.
const EXPLODE_SOURCE: &str = "Explode";

/// Filters of a poe.ninja builds search that match a build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SimilarBuildFilters {
    /// The ascendancy, else the class. Empty when the build has neither.
    pub classes: Vec<String>,
    /// The main active skill of the main socket group. `None` when the build has none.
    pub main_skill: Option<String>,
    /// The other active skill gems of the enabled groups.
    pub skills: Vec<String>,
    /// The support gems of the enabled groups, as poe.ninja names them.
    pub supports: Vec<String>,
    /// The allocated keystones of the active tree spec.
    pub keystones: Vec<String>,
    /// The equipped unique items and the unique jewels in the tree sockets.
    pub uniques: Vec<String>,
}

impl SimilarBuildFilters {
    /// The candidate filters of a search for builds like `build`. `tree` is the passive tree of
    /// its active spec. Without a tree (no game data), only cluster jewels give keystones.
    #[must_use]
    pub fn of(build: &BuildView, tree: Option<&PassiveTreeData>) -> Self {
        let main_skill = main_skill_name(build);
        let gems = enabled_gems(build);
        let skills = unique(gem_names(&gems, false))
            .into_iter()
            .filter(|name| main_skill.as_ref() != Some(name))
            .collect();
        let supports = gem_names(&gems, true)
            .into_iter()
            .map(|name| support_name(build.game, &name));
        Self {
            classes: class_filter(build),
            main_skill,
            skills,
            supports: unique(supports),
            keystones: keystone_names(build, tree),
            uniques: unique_names(build),
        }
    }

    /// The filters that a search uses before the user changes them: the class and the main
    /// skill.
    #[must_use]
    pub fn default_selection(&self) -> Self {
        Self {
            classes: self.classes.clone(),
            main_skill: self.main_skill.clone(),
            ..Self::default()
        }
    }

    /// The poe.ninja search of these filters in `league`. The main skill, the skills, and the
    /// supports all go into the skills parameter.
    #[must_use]
    pub fn search(&self, game: Game, league: &str) -> PoeNinjaSearch {
        let skills = self
            .main_skill
            .iter()
            .chain(&self.skills)
            .chain(&self.supports)
            .cloned();
        PoeNinjaSearch {
            game,
            league: league.to_owned(),
            classes: self.classes.clone(),
            skills: unique(skills),
            keystones: self.keystones.clone(),
            items: self.uniques.clone(),
        }
    }
}

impl BuildSession {
    /// The candidate filters of a search for builds like `build`, with the passive tree of its
    /// active spec when the game data is loaded.
    ///
    /// # Errors
    ///
    /// Returns an error if the session is unavailable or the tree version of the build is missing.
    pub fn similar_build_filters(
        &self,
        build: &BuildView,
    ) -> Result<SimilarBuildFilters, SessionError> {
        let filters = self.with_game_tree(build.game, |_, tree| {
            SimilarBuildFilters::of(build, Some(tree))
        })?;
        Ok(filters.unwrap_or_else(|| SimilarBuildFilters::of(build, None)))
    }
}

/// `names` without repeats, in first-seen order.
fn unique(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    names
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
        .collect()
}

fn class_filter(build: &BuildView) -> Vec<String> {
    build
        .ascend_class_name
        .as_ref()
        .filter(|name| name.as_str() != NO_ASCENDANCY)
        .or(build.class_name.as_ref())
        .cloned()
        .into_iter()
        .collect()
}

fn is_explode(group: &SkillGroupView) -> bool {
    group.source.as_deref() == Some(EXPLODE_SOURCE)
}

/// Trimmed gem name, or `None` when blank.
fn gem_name(gem: &GemView) -> Option<String> {
    let name = gem.name_spec.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn main_skill_name(build: &BuildView) -> Option<String> {
    let group = build.skills.get(build.main_group_index()?)?;
    if is_explode(group) {
        return None;
    }
    let active = one_based_index(group.main_active_skill, group.active_skill_gems.len());
    let gem_index = group.active_skill_gems.get(active)?;
    gem_name(group.gems.get(*gem_index)?)
}

/// The enabled gems of the enabled groups that are not explosions, in build order.
fn enabled_gems(build: &BuildView) -> Vec<&GemView> {
    build
        .skills
        .iter()
        .filter(|group| group.enabled && !is_explode(group))
        .flat_map(|group| group.gems.iter().filter(|gem| gem.enabled))
        .collect()
}

fn gem_names(gems: &[&GemView], is_support: bool) -> Vec<String> {
    gems.iter()
        .filter(|gem| gem.is_support == is_support)
        .filter_map(|gem| gem_name(gem))
        .collect()
}

/// The allocated keystones of the tree, then those of the cluster jewels. Timeless jewels rename
/// the keystones that they change.
fn keystone_names(build: &BuildView, tree: Option<&PassiveTreeData>) -> Vec<String> {
    let allocated: BTreeSet<u32> = build.allocated_nodes.iter().copied().collect();
    let timeless: BTreeMap<u32, &str> = build
        .tree_annotations
        .timeless_nodes
        .iter()
        .map(|node| (node.node_id, node.display_name.as_str()))
        .collect();
    let tree_keystones = tree
        .into_iter()
        .flat_map(|tree| &tree.nodes)
        .filter(|node| node.kind == NodeKind::Keystone)
        .map(|node| (node.id, &node.name));
    let cluster_keystones = build
        .cluster_graph
        .nodes
        .iter()
        .filter(|node| node.kind == TreeNodeKind::Keystone)
        .map(|node| (node.id, &node.name));
    let names = tree_keystones
        .chain(cluster_keystones)
        .filter(|(id, _)| allocated.contains(id))
        .map(|(id, name)| {
            timeless
                .get(&id)
                .map_or_else(|| name.clone(), |&n| n.to_owned())
        });
    unique(names)
}

/// The names of the equipped unique items, then those of the unique jewels in the tree sockets.
fn unique_names(build: &BuildView) -> Vec<String> {
    let socketed: BTreeSet<u32> = build
        .jewel_sockets
        .iter()
        .filter_map(|socket| socket.item_id)
        .collect();
    let jewels = build
        .jewel_items
        .iter()
        .filter(|jewel| socketed.contains(&jewel.id))
        .map(|jewel| jewel.raw.as_str());
    let raws = build
        .items
        .iter()
        .map(|item| item.raw.as_str())
        .chain(jewels);
    unique(raws.filter_map(unique_item_name))
}
