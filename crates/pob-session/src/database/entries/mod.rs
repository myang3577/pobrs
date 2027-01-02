//! The rows of each category.

mod bases;
mod gems;
mod passives;
mod reference;
mod uniques;

use std::collections::{BTreeSet, HashSet};

use pob_build::{AffixType, GameData, MonsterLibrary};
use pob_core::keywords::{Keyword, Segment};
use pob_data_gen::game_data::{MonsterCategory, RuneDef, TattooDef};
use pob_data_gen::reference::ReferenceCategory;
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};

use self::bases::bases;
pub(super) use self::bases::{base_defs, base_key, best_first, group_name};
pub(super) use self::gems::gem_options;
use self::gems::gems;
pub(super) use self::passives::{PassiveText, lines_with_options, option_nodes};
use self::reference::reference;
use self::uniques::uniques;
pub(super) use self::uniques::{has_line, item_lines, unique_key, uniques_with_line};
use super::details::enchantments;
use super::mechanics::{affinities, runes, viscera};
use super::modifiers::pools;
use super::special::{self, synthesis};
use super::{DatabaseCategory, DatabaseEntry, EntryArt, EntryFilter, atlas};
use crate::views::items::crafting::affixes::is_base_pool;
use crate::views::skill_views::monsters::{monster_category_icon, monster_category_label};
use crate::{BuildSession, SessionError};

/// The entries of `category`, in the order of the list.
pub(super) fn entries(
    session: &BuildSession,
    game_data: &GameData,
    category: DatabaseCategory,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    Ok(match category {
        DatabaseCategory::Gems => gems(game_data),
        DatabaseCategory::Uniques => uniques(session, game_data)?,
        DatabaseCategory::Bases => bases(session, game_data)?,
        DatabaseCategory::Modifiers => {
            let mut entries = modifiers(session, game_data)?;
            entries.extend(affinities::entries(session, game_data)?);
            entries.extend(synthesis::entry(game_data));
            entries
        }
        DatabaseCategory::Passives => passives(game_data),
        DatabaseCategory::Atlas => atlas::entries(game_data)?,
        DatabaseCategory::Keywords => game_data.keywords.all().into_iter().map(keyword).collect(),
        DatabaseCategory::Runes => {
            let runes = game_data.data.runes.iter();
            sorted(runes.map(|def| rune(game_data, def)).collect())
        }
        DatabaseCategory::Tattoos => sorted(game_data.data.tattoos.iter().map(tattoo).collect()),
        DatabaseCategory::Pantheon => pantheon(game_data),
        DatabaseCategory::Monsters => monsters(session, game_data)?,
        DatabaseCategory::Reference(category) => {
            reference(&*session.reference_data(game_data.game)?, category)
        }
    })
}

pub(super) fn sorted(mut entries: Vec<DatabaseEntry>) -> Vec<DatabaseEntry> {
    entries.sort_by(|a, b| (&a.name, &a.key).cmp(&(&b.name, &b.key)));
    entries
}

/// The pools of modifiers. A search finds a pool by its modifiers and by its bases.
fn modifiers(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let entries = pools(session, game_data)?.into_iter().filter_map(|pool| {
        let first = pool.bases.first()?;
        // The modifiers for any item have a weight for a Viscera, but a Viscera is always normal.
        if first.item_type == viscera::ITEM_TYPE {
            return None;
        }
        let affixes = pool.affixes(game_data, None);
        let influences = affixes
            .influences
            .into_iter()
            .flat_map(|(_, groups)| groups);
        let drops = affixes.groups.iter();
        let count = |affix_type| {
            let is_counted = |source, kind| affix_type == kind && is_base_pool(source);
            drops
                .clone()
                .filter(|group| is_counted(group.source, group.affix_type))
                .count()
        };
        let (prefixes, suffixes) = (count(AffixType::Prefix), count(AffixType::Suffix));
        if prefixes + suffixes == 0 {
            return None;
        }
        let key = pool.key();
        let special = special::search_text(game_data, pool.def);
        let groups = affixes.groups.into_iter().chain(influences);
        let labels: BTreeSet<String> = groups.map(|group| group.display_label).collect();
        Some(DatabaseEntry {
            detail: format!("Prefixes: {prefixes}, suffixes: {suffixes}"),
            filters: vec![EntryFilter::Kind(first.item_type.clone())],
            art: first.base_id.clone().map_or(EntryArt::None, EntryArt::Base),
            lines: labels
                .into_iter()
                .chain(pool.bases.iter().map(|base| base.label.clone()))
                .chain(enchantments::search_lines(game_data, &first.name))
                .chain(special.current)
                .collect(),
            group: None,
            level: None,
            legacy_lines: special.legacy,
            key,
            name: pool.name,
        })
    });
    Ok(entries.collect())
}

/// The kind of a passive that is no keystone, notable, or mastery.
pub(super) const SMALL_PASSIVE: &str = "Small passive";

/// The type of a passive.
pub(super) fn passive_kind(node: &TreeNode) -> &'static str {
    match node.kind {
        _ if node.ascendancy_name.is_some() => "Ascendancy passive",
        NodeKind::Keystone => "Keystone",
        NodeKind::Notable => "Notable",
        NodeKind::Mastery => "Mastery",
        NodeKind::Normal
        | NodeKind::JewelSocket
        | NodeKind::ClassStart
        | NodeKind::AscendancyStart => SMALL_PASSIVE,
    }
}

/// The classes that can have the passives of the ascendancy `ascendancy`. A bloodline has none.
fn classes_of<'a>(
    tree: &'a PassiveTreeData,
    ascendancy: &'a str,
) -> impl Iterator<Item = String> + 'a {
    let has_ascendancy = move |class: &&TreeClass| {
        class.ascendancies.iter().any(|known| {
            known.name == ascendancy || known.node_ascendancy.as_deref() == Some(ascendancy)
        })
    };
    let classes = tree.classes.iter().filter(has_ascendancy);
    classes.map(|class| class.name.clone())
}

/// The passives with an effect. Passives with the same name and the same lines are one entry.
fn passives(game_data: &GameData) -> Vec<DatabaseEntry> {
    let tree = &game_data.tree;
    let mut seen = HashSet::new();
    let entries = tree
        .nodes
        .iter()
        .filter_map(|node| {
            let text = PassiveText::of(tree, node);
            let (kind, lines) = (text.kind, text.lines.clone());
            if node.name.is_empty() || lines.is_empty() || !seen.insert(text) {
                return None;
            }
            let classes = node
                .ascendancy_name
                .iter()
                .flat_map(|name| classes_of(tree, name));
            let filters = [EntryFilter::Kind(kind.to_owned())]
                .into_iter()
                .chain(classes.map(EntryFilter::Class))
                .chain(node.ascendancy_name.clone().map(EntryFilter::Ascendancy))
                .collect();
            Some(DatabaseEntry {
                key: node.id.to_string(),
                name: node.name.clone(),
                detail: node
                    .ascendancy_name
                    .clone()
                    .unwrap_or_else(|| kind.to_owned()),
                filters,
                lines: lines.into_iter().chain(node.recipe.clone()).collect(),
                group: None,
                level: None,
                legacy_lines: Vec::new(),
                art: node
                    .active_icon
                    .clone()
                    .or_else(|| node.icon.clone())
                    .map_or(EntryArt::None, EntryArt::TreeIcon),
            })
        })
        .collect();
    sorted(entries)
}

fn keyword(keyword: &Keyword) -> DatabaseEntry {
    let text: String = keyword
        .segments
        .iter()
        .map(|segment| match segment {
            Segment::Text(text) => text.as_str(),
            Segment::Link { label, .. } => label.as_str(),
        })
        .collect();
    DatabaseEntry {
        key: keyword.id.clone(),
        name: keyword.name.clone(),
        detail: text.lines().next().unwrap_or_default().to_owned(),
        filters: Vec::new(),
        lines: vec![text],
        group: None,
        level: None,
        legacy_lines: Vec::new(),
        art: EntryArt::None,
    }
}

/// `SoulCore` as `Soul Core`.
fn spaced(id: &str) -> String {
    let mut text = String::with_capacity(id.len() + 2);
    for letter in id.chars() {
        if letter.is_ascii_uppercase() && !text.is_empty() {
            text.push(' ');
        }
        text.push(letter);
    }
    text
}

/// `body armour` as `Body Armour`.
pub(super) fn title_case(text: &str) -> String {
    text.split(' ')
        .map(|word| {
            let mut letters = word.chars();
            letters
                .next()
                .map_or_default(|first| first.to_ascii_uppercase().to_string() + letters.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn rune(game_data: &GameData, rune: &RuneDef) -> DatabaseEntry {
    let slots: Vec<String> = rune
        .slots
        .iter()
        .map(|slot| title_case(&slot.slot))
        .collect();
    DatabaseEntry {
        key: rune.base_id.clone(),
        name: rune.name.clone(),
        detail: slots.join(", "),
        filters: rune
            .slots
            .first()
            .map(|slot| EntryFilter::Kind(spaced(&slot.kind)))
            .into_iter()
            .collect(),
        lines: rune
            .slots
            .iter()
            .flat_map(|slot| slot.lines.iter().chain(&slot.bonded).cloned())
            .chain(runes::search_lines(game_data, rune))
            .collect(),
        group: None,
        level: None,
        legacy_lines: Vec::new(),
        art: EntryArt::Base(rune.base_id.clone()),
    }
}

/// The passive that `tattoo` replaces, for example `Small Strength passive`.
pub(super) fn tattoo_target(tattoo: &TattooDef) -> String {
    if tattoo.target_type.starts_with("Small ") {
        format!("{} passive", tattoo.target_type)
    } else {
        tattoo.target_type.clone()
    }
}

fn tattoo(tattoo: &TattooDef) -> DatabaseEntry {
    DatabaseEntry {
        key: tattoo.name.clone(),
        name: tattoo.name.clone(),
        detail: format!("Replaces: {}", tattoo_target(tattoo)),
        filters: vec![EntryFilter::Kind(
            if tattoo.is_runegraft() {
                "Runegraft"
            } else {
                "Tattoo"
            }
            .to_owned(),
        )],
        lines: tattoo.stats.clone(),
        group: None,
        level: None,
        legacy_lines: Vec::new(),
        art: EntryArt::TreeIcon(tattoo.icon.clone()),
    }
}

fn pantheon(game_data: &GameData) -> Vec<DatabaseEntry> {
    let gods = game_data.data.pantheons.iter();
    gods.map(|god| {
        let kind = if god.major { "Major god" } else { "Minor god" };
        DatabaseEntry {
            key: god.id.clone(),
            name: god.name().to_owned(),
            detail: kind.to_owned(),
            filters: vec![EntryFilter::Kind(kind.to_owned())],
            lines: god
                .souls
                .iter()
                .flat_map(|soul| std::iter::once(&soul.name).chain(&soul.lines).cloned())
                .collect(),
            group: None,
            level: None,
            legacy_lines: Vec::new(),
            art: EntryArt::None,
        }
    })
    .collect()
}

/// The kind of a monster that the player can raise.
const SPECTRE: &str = "Spectre";

/// The monsters, by name. The ones that the player can raise have the values of a Spectre.
fn monsters(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let game = game_data.game;
    let catalog = session.list_monsters(game, MonsterLibrary::Specters)?;
    let spectres: Vec<_> = catalog
        .monsters
        .into_iter()
        .map(|monster| {
            let kind = monster_category_label(monster.category);
            DatabaseEntry {
                key: monster.id,
                name: monster.name,
                detail: monster
                    .spawn_locations
                    .first()
                    .map_or_else(|| kind.to_owned(), |place| format!("{kind}, {place}")),
                filters: [kind, SPECTRE]
                    .map(|kind| EntryFilter::Kind(kind.to_owned()))
                    .to_vec(),
                lines: monster
                    .spawn_locations
                    .into_iter()
                    .chain(monster.skill_names)
                    .collect(),
                group: None,
                level: None,
                legacy_lines: Vec::new(),
                art: EntryArt::Kind(monster_category_icon(game, monster.category).to_owned()),
            }
        })
        .collect();
    let known: HashSet<_> = spectres
        .iter()
        .map(|entry| entry.name.trim().to_owned())
        .collect();
    let data = session.reference_data(game)?;
    let others = reference(&data, ReferenceCategory::Monsters).into_iter();
    let others = others.filter(|entry| !known.contains(&entry.name));
    let others = others.map(|entry| DatabaseEntry {
        group: None,
        art: MonsterCategory::ALL
            .into_iter()
            .find(|category| entry.kind() == Some(monster_category_label(*category)))
            .map_or(EntryArt::None, |category| {
                EntryArt::Kind(monster_category_icon(game, category).to_owned())
            }),
        ..entry
    });
    Ok(sorted(spectres.into_iter().chain(others).collect()))
}
