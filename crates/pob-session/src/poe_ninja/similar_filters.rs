//! The filters of a poe.ninja builds search that match a build.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::names::{support_name, unique_item_name};
use super::{LinkedSupports, PoeNinjaSearch};
use crate::views::one_based_index;
use crate::views::skill_views::{GemView, SkillGroupView};
use crate::views::tree::nodes::TreeNodeKind;
use crate::{BuildSession, BuildView, SessionError};

/// The XML of a build without an ascendancy has `ascendClassName="None"`.
const NO_ASCENDANCY: &str = "None";

/// Source of the synthetic group of on-kill explosions (`EnemyExplode`) that upstream generates.
const EXPLODE_SOURCE: &str = "Explode";

/// A skill gem of a build with the support gems that are linked to it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SkillFilter {
    /// The name of the skill gem.
    pub name: String,
    /// Whether it is the main active skill of the main socket group.
    pub is_main: bool,
    /// Whether it reserves Spirit (`PoE` 2). poe.ninja has separate filters for these skills.
    pub is_spirit: bool,
    /// The support gems of its groups, as poe.ninja names them.
    pub supports: Vec<String>,
}

/// Filters of a poe.ninja builds search that match a build.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SimilarBuildFilters {
    /// The ascendancy, else the class. Empty when the build has neither.
    pub classes: Vec<String>,
    /// The active skill gems of the enabled groups, each with its support gems. The main skill is
    /// first.
    pub skills: Vec<SkillFilter>,
    /// The allocated keystones of the active tree spec.
    pub keystones: Vec<String>,
    /// The equipped unique items and the unique jewels in the tree sockets.
    pub uniques: Vec<String>,
}

impl SimilarBuildFilters {
    /// The candidate filters of a search for builds like `build`. `data` is the data of its game
    /// and the passive tree of its active spec. Without it, only cluster jewels give keystones, and
    /// no skill is a Spirit skill.
    #[must_use]
    pub fn of(build: &BuildView, data: Option<(&GameDataBundle, &PassiveTreeData)>) -> Self {
        Self {
            classes: class_filter(build),
            skills: skill_filters(build, data.map(|(data, _)| data)),
            keystones: keystone_names(build, data.map(|(_, tree)| tree)),
            uniques: unique_names(build),
        }
    }

    /// The filters that a search uses before the user changes them: the class and the main
    /// skill.
    #[must_use]
    pub fn default_selection(&self) -> Self {
        let main_skill = self.skills.iter().filter(|skill| skill.is_main);
        Self {
            classes: self.classes.clone(),
            skills: main_skill.map(SkillFilter::without_supports).collect(),
            ..Self::default()
        }
    }

    /// The poe.ninja search of these filters in `league`. poe.ninja knows linked support gems only
    /// for its main skills and its Spirit skills. It finds a skill without support gems, such as
    /// an aura, in any role.
    #[must_use]
    pub fn search(&self, game: Game, league: &str) -> PoeNinjaSearch {
        let mut search = PoeNinjaSearch {
            game,
            league: league.to_owned(),
            classes: self.classes.clone(),
            skills: Vec::new(),
            spirit_gems: Vec::new(),
            any_gems: Vec::new(),
            linked_supports: Vec::new(),
            keystones: self.keystones.clone(),
            items: self.uniques.clone(),
        };
        for skill in &self.skills {
            let names = if skill.is_spirit {
                &mut search.spirit_gems
            } else if skill.is_main || !skill.supports.is_empty() {
                &mut search.skills
            } else {
                &mut search.any_gems
            };
            names.push(skill.name.clone());
            if !skill.supports.is_empty() {
                search.linked_supports.push(LinkedSupports {
                    skill: skill.name.clone(),
                    is_spirit: skill.is_spirit,
                    supports: skill.supports.clone(),
                });
            }
        }
        search
    }
}

impl SkillFilter {
    /// The filter of only the skill gem.
    pub(super) fn without_supports(&self) -> Self {
        Self {
            supports: Vec::new(),
            ..self.clone()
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
        let filters = self.with_game_tree(build.game, |game_data, tree| {
            SimilarBuildFilters::of(build, Some((&game_data.data, tree)))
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

/// The main skill gem. When a support gem grants the main active skill, it is the first enabled
/// skill gem of the group.
fn main_skill_name(build: &BuildView) -> Option<String> {
    let group = build.skills.get(build.main_group_index()?)?;
    if is_explode(group) {
        return None;
    }
    let active = one_based_index(group.main_active_skill, group.active_skill_gems.len());
    let main = group.gems.get(*group.active_skill_gems.get(active)?)?;
    std::iter::once(main)
        .chain(group.gems.iter().filter(|gem| gem.enabled))
        .find(|gem| !gem.is_support)
        .and_then(gem_name)
}

/// Whether the skill of `gem` has a reservation. In `PoE` 2, only Spirit is reserved.
fn has_reservation(gem: &GemView, data: Option<&GameDataBundle>) -> bool {
    data.zip(gem.skill_id.as_deref())
        .and_then(|(data, id)| data.skill_by_id(id))
        .is_some_and(|skill| {
            skill
                .skill_types
                .iter()
                .any(|kind| kind == "HasReservation")
        })
}

/// The skill gems of the groups that are not explosions, each once, with the support gems of all
/// its groups. The main skill is first, and the others are in build order. The main group counts
/// also when it is disabled, as in the calculation.
fn skill_filters(build: &BuildView, data: Option<&GameDataBundle>) -> Vec<SkillFilter> {
    let main_skill = main_skill_name(build);
    let mut skills: Vec<SkillFilter> = Vec::new();
    for (index, group) in build.skills.iter().enumerate() {
        let is_used = group.enabled || build.main_group_index() == Some(index);
        if !is_used || is_explode(group) {
            continue;
        }
        let (supports, actives): (Vec<_>, Vec<_>) = group
            .gems
            .iter()
            .filter(|gem| gem.enabled)
            .filter_map(|gem| Some((gem, gem_name(gem)?)))
            .partition(|(gem, _)| gem.is_support);
        let supports: Vec<String> = supports
            .into_iter()
            .map(|(_, name)| support_name(build.game, &name))
            .collect();
        for (gem, name) in actives {
            let index = skills
                .iter()
                .position(|skill| skill.name == name)
                .unwrap_or_else(|| {
                    skills.push(SkillFilter {
                        is_main: main_skill.as_ref() == Some(&name),
                        is_spirit: build.game == Game::Poe2 && has_reservation(gem, data),
                        name,
                        supports: Vec::new(),
                    });
                    skills.len() - 1
                });
            let skill = &mut skills[index];
            let known = std::mem::take(&mut skill.supports);
            skill.supports = unique(known.into_iter().chain(supports.iter().cloned()));
        }
    }
    skills.sort_by_key(|skill| !skill.is_main);
    skills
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
