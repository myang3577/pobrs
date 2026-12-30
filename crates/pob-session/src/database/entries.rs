//! The rows of each category.

use std::collections::{BTreeSet, HashSet};

use pob_build::{AffixType, BaseItemOption, GameData, MonsterLibrary, UniqueItemOption};
use pob_core::keywords::{Keyword, Segment};
use pob_data_gen::game_data::{RuneDef, TattooDef};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeClass, TreeNode};

use super::details::{enchantments, foulborn};
use super::mechanics::{affinities, charms, timeless, viscera};
use super::modifiers::pools;
use super::special::{self, synthesis};
use super::{Attribute, DatabaseCategory, DatabaseEntry, EntryArt, EntryFilter, atlas};
use crate::views::items::crafting::affixes::is_base_pool;
use crate::views::skill_views::monsters::monster_category_label;
use crate::{BuildSession, SessionError};

/// The entries of `category`, in the order of the list.
pub(super) fn entries(
    session: &BuildSession,
    game_data: &GameData,
    category: DatabaseCategory,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    Ok(match category {
        DatabaseCategory::Gems => gems(session, game_data)?,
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
        DatabaseCategory::Runes => sorted(game_data.data.runes.iter().map(rune).collect()),
        DatabaseCategory::Tattoos => sorted(game_data.data.tattoos.iter().map(tattoo).collect()),
        DatabaseCategory::Pantheon => pantheon(game_data),
        DatabaseCategory::Monsters => monsters(session, game_data)?,
    })
}

pub(super) fn sorted(mut entries: Vec<DatabaseEntry>) -> Vec<DatabaseEntry> {
    entries.sort_by(|a, b| (&a.name, &a.key).cmp(&(&b.name, &b.key)));
    entries
}

fn gems(session: &BuildSession, game_data: &GameData) -> Result<Vec<DatabaseEntry>, SessionError> {
    let data = &game_data.data;
    let gems = session.list_gems(game_data.game)?;
    Ok(gems
        .into_iter()
        .map(|gem| {
            let tags = data
                .gem_by_id(&gem.gem_id)
                .map_or_default(|gem| gem.tag_string.clone());
            let kind = if gem.is_support {
                "Support gem"
            } else {
                "Skill gem"
            };
            let filters = [EntryFilter::Kind(kind.to_owned())]
                .into_iter()
                .chain(Attribute::of_color(&gem.color).map(EntryFilter::Attribute))
                .chain(
                    tags.split(", ")
                        .filter(|tag| !tag.is_empty())
                        .map(|tag| EntryFilter::Tag(tag.to_owned())),
                )
                .collect();
            let description = data
                .skill_by_id(&gem.skill_id)
                .and_then(|skill| skill.description.clone());
            DatabaseEntry {
                detail: tags,
                filters,
                lines: description.into_iter().collect(),
                legacy_lines: Vec::new(),
                art: EntryArt::Gem {
                    base_id: gem.base_id,
                    color: gem.color,
                },
                key: gem.gem_id,
                name: gem.name,
            }
        })
        .collect())
}

/// The key of a unique item. Uniques such as Grand Spectrum share a name.
pub(super) fn unique_key(name: &str, base_name: &str) -> String {
    format!("{name}, {base_name}")
}

/// The modifier lines of the item text `raw`, without the tags in braces.
pub(super) fn item_lines(raw: &str) -> Vec<String> {
    raw.lines()
        .skip(3)
        .map(|line| line.rsplit_once('}').map_or(line, |(_, text)| text))
        .map(str::to_owned)
        .collect()
}

/// Whether the item text `raw` has the modifier `line` in one of its variants.
pub(super) fn has_line(raw: &str, line: &str) -> bool {
    raw.lines().any(|known| known.ends_with(line))
}

/// The uniques of `uniques` with the modifier `line` in one of their variants.
pub(super) fn uniques_with_line<'a>(
    uniques: &'a [UniqueItemOption],
    line: &'a str,
) -> impl Iterator<Item = &'a UniqueItemOption> {
    let uniques = uniques.iter();
    uniques.filter(move |unique| has_line(&unique.item.raw, line))
}

fn uniques(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let uniques = session.list_uniques(game_data.game)?;
    Ok(uniques
        .into_iter()
        .map(|option| {
            let item = option.item;
            DatabaseEntry {
                key: unique_key(&item.name, &item.base_name),
                lines: item_lines(&item.raw)
                    .into_iter()
                    .chain(charms::empowerment(game_data, &item.name))
                    .chain(foulborn::search_lines(game_data, &item.name))
                    .chain(timeless::search_lines(game_data, &item.raw))
                    .collect(),
                name: item.name,
                detail: item.base_name,
                filters: vec![EntryFilter::Kind(item.item_type)],
                legacy_lines: Vec::new(),
                art: EntryArt::Unique {
                    raw: item.raw,
                    base_id: option.base_id,
                },
            }
        })
        .collect())
}

/// The key of a base. The kinds of a Two-Stone Ring share an ID, and some bases share a name.
pub(super) fn base_key(base_id: Option<&str>, name: &str) -> String {
    format!("{}, {name}", base_id.unwrap_or_default())
}

fn bases(session: &BuildSession, game_data: &GameData) -> Result<Vec<DatabaseEntry>, SessionError> {
    let bases = session.list_base_items(game_data.game)?;
    let mut viscera = viscera::items_by_base(session, game_data.game)?;
    Ok(bases
        .into_iter()
        .filter_map(|base| {
            if base.item_type == viscera::ITEM_TYPE {
                let items = viscera.remove(&base.name)?;
                return Some(viscera::entry(base, items));
            }
            Some(base_entry(game_data, base))
        })
        .collect())
}

fn base_entry(game_data: &GameData, base: BaseItemOption) -> DatabaseEntry {
    DatabaseEntry {
        key: base_key(base.base_id.as_deref(), &base.name),
        detail: match &base.sub_type {
            Some(sub_type) => format!("{sub_type}, level {}", base.req_level.max(1)),
            None => format!("Level {}", base.req_level.max(1)),
        },
        lines: std::iter::once(base.search_text)
            .chain(charms::empowerment(game_data, &base.name))
            .chain(enchantments::search_lines(game_data, &base.name))
            .collect(),
        name: base.label,
        filters: vec![EntryFilter::Kind(base.item_type)],
        legacy_lines: Vec::new(),
        art: base.base_id.map_or(EntryArt::None, EntryArt::Base),
    }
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
            legacy_lines: special.legacy,
            key,
            name: pool.name,
        })
    });
    Ok(entries.collect())
}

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
        | NodeKind::AscendancyStart => "Small passive",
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
            let effects = node
                .mastery_effect_ids
                .iter()
                .filter_map(|&id| tree.mastery_effect_stats(id))
                .flatten();
            let lines: Vec<String> = node.stats.iter().chain(effects).cloned().collect();
            if node.name.is_empty() || lines.is_empty() {
                return None;
            }
            let kind = passive_kind(node);
            if !seen.insert((&node.name, kind, &node.ascendancy_name, lines.clone())) {
                return None;
            }
            let classes = node
                .ascendancy_name
                .iter()
                .flat_map(|name| classes_of(tree, name));
            let filters = [EntryFilter::Kind(kind.to_owned())]
                .into_iter()
                .chain(classes.map(EntryFilter::Class))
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

fn rune(rune: &RuneDef) -> DatabaseEntry {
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
            .collect(),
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
            legacy_lines: Vec::new(),
            art: EntryArt::None,
        }
    })
    .collect()
}

fn monsters(
    session: &BuildSession,
    game_data: &GameData,
) -> Result<Vec<DatabaseEntry>, SessionError> {
    let catalog = session.list_monsters(game_data.game, MonsterLibrary::Specters)?;
    Ok(catalog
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
                filters: vec![EntryFilter::Kind(kind.to_owned())],
                lines: monster
                    .spawn_locations
                    .into_iter()
                    .chain(monster.skill_names)
                    .collect(),
                legacy_lines: Vec::new(),
                art: EntryArt::None,
            }
        })
        .collect())
}
