//! The details of the entries that are not gems or items.

use pob_build::{GameData, MonsterLibrary, MonsterOption};
use pob_core::Game;
use pob_core::keywords::Segment;
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_data_gen::game_data::MonsterCategory;

use super::gems::number;
use super::skills::{granted_skills, tattoo_skill};
use super::{
    DetailSection, EntryCard, EntryDetails, PassiveCard, SectionBody, Table, TextBlock, quality,
};
use crate::database::DatabaseCategory;
use crate::database::entries::{tattoo_target, title_case};
use crate::database::mechanics::{bonded, buffs, passives, runes, unlocks};
use crate::views::skill_views::monsters::compute_monster_stats;
use crate::views::tree::node_choices::variant_choice;
use crate::views::tree::nodes::{NodeChoice, TreeNodeView, add_text_tooltips, tree_node_view};
use crate::{BuildSession, SessionError};

fn block(heading: Option<String>, lines: Vec<String>) -> TextBlock {
    TextBlock { heading, lines }
}

const fn text(blocks: Vec<TextBlock>) -> EntryDetails {
    EntryDetails {
        card: EntryCard::Text(blocks),
        sections: Vec::new(),
    }
}

/// The skills that `node` grants, and those of each of its options.
fn skills_with_options(game_data: &GameData, node: &TreeNodeView) -> Vec<NodeGrantedSkill> {
    let mut skills = node.granted_skills.clone();
    if let Some(NodeChoice::Variant { variants }) = &node.choice {
        for variant in variants {
            let lines: Vec<String> = variant
                .extra_stats(&node.stats)
                .map(|(_, line)| line.clone())
                .collect();
            skills.extend(game_data.node_granted_skills(&lines));
        }
    }
    skills
}

pub(super) fn passive(
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let Some(node) = key.parse().ok().and_then(|id| game_data.tree.node(id)) else {
        return Ok(None);
    };
    let stats = node.stats.iter().map(String::as_str);
    let sections = quality::passive_section(game_data, node)
        .into_iter()
        .chain(buffs::sections(game_data, stats))
        .chain(bonded::granted(game_data, node))
        .chain(unlocks::sections(&game_data.tree, node))
        .collect();
    let choice = variant_choice(node, game_data);
    let mut views = [tree_node_view(&game_data.tree, node, (0.0, 0.0))];
    add_text_tooltips(&mut views, game_data);
    let [mut node] = views;
    node.choice = choice;
    let skills = granted_skills(game_data, &skills_with_options(game_data, &node))?;
    Ok(Some(EntryDetails {
        card: EntryCard::Passive(Box::new(PassiveCard { node, skills })),
        sections,
    }))
}

pub(super) fn keyword(game_data: &GameData, key: &str) -> Option<EntryDetails> {
    let keyword = game_data.keywords.get(key)?;
    let mut linked: Vec<(String, String)> = Vec::new();
    for segment in &keyword.segments {
        if let Segment::Link { id, .. } = segment
            && let Some(other) = game_data.keywords.get(id)
            && other.id != keyword.id
            && !linked.iter().any(|(known, _)| *known == other.id)
        {
            linked.push((other.id.clone(), other.name.clone()));
        }
    }
    Some(EntryDetails {
        card: EntryCard::Keyword(Box::new(keyword.clone())),
        sections: DetailSection::links("Related keywords", DatabaseCategory::Keywords, linked)
            .into_iter()
            .collect(),
    })
}

pub(super) fn rune(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let mut runes = game_data.data.runes.iter();
    let Some(rune) = runes.find(|rune| rune.base_id == key) else {
        return Ok(None);
    };
    let mut blocks = Vec::new();
    for slot in &rune.slots {
        let name = title_case(&slot.slot);
        if !slot.lines.is_empty() {
            blocks.push(block(Some(name.clone()), slot.lines.clone()));
        }
        if !slot.bonded.is_empty() {
            blocks.push(block(Some(format!("{name}, bonded")), slot.bonded.clone()));
        }
    }
    let mut limits = Vec::new();
    if let Some(level) = rune.slots.iter().map(|slot| slot.req_level).max()
        && level > 1
    {
        limits.push(format!("Requires level {level}"));
    }
    if let Some(limit) = rune.slots.iter().find_map(|slot| slot.limit) {
        limits.push(format!("Limited to {limit}"));
    }
    if !limits.is_empty() {
        blocks.push(block(None, limits));
    }
    let lines = blocks.iter().flat_map(|block| &block.lines);
    let mut sections: Vec<_> = passives::section(game_data, lines.map(String::as_str))
        .into_iter()
        .collect();
    sections.extend(runes::sections(session, game_data, rune)?);
    Ok(Some(EntryDetails {
        card: EntryCard::Text(blocks),
        sections,
    }))
}

/// Each soul or tattoo has its own list of modifiers.
fn with_reminders(game_data: &GameData, lines: &[String]) -> Vec<String> {
    let Ok(parser) = game_data.poe1_parser() else {
        return lines.to_vec();
    };
    let mut reminders = parser.card_reminders(false);
    let mut shown = Vec::new();
    for line in lines {
        shown.push(line.clone());
        shown.extend(reminders(line));
    }
    shown
}

pub(super) fn tattoo(
    game_data: &GameData,
    key: &str,
) -> Result<Option<EntryDetails>, SessionError> {
    let Some(tattoo) = game_data
        .data
        .tattoos
        .iter()
        .find(|tattoo| tattoo.name == key)
    else {
        return Ok(None);
    };
    let mut rules = vec![format!("Replaces: {}", tattoo_target(tattoo))];
    if tattoo.min_connected > 0 {
        rules.push(format!(
            "The passive needs {} or more connections",
            tattoo.min_connected
        ));
    }
    if tattoo.legacy {
        rules.push("No longer drops".to_owned());
    }
    let stats = with_reminders(game_data, &tattoo.stats);
    let blocks = vec![block(None, stats), block(None, rules)];
    let skills = granted_skills(game_data, tattoo_skill(game_data, tattoo).as_slice())?;
    Ok(Some(EntryDetails {
        card: EntryCard::Tattoo { blocks, skills },
        sections: Vec::new(),
    }))
}

pub(super) fn god(game_data: &GameData, key: &str) -> Option<EntryDetails> {
    let god = game_data.data.pantheon(key)?;
    let souls = god.souls.iter();
    Some(text(
        souls
            .map(|soul| {
                block(
                    Some(soul.name.clone()),
                    with_reminders(game_data, &soul.lines),
                )
            })
            .collect(),
    ))
}

/// The values of `monster` that do not depend on its level.
fn monster_lines(monster: &MonsterOption, game: Game) -> Vec<String> {
    let resistances = [
        ("Fire", monster.fire_resist),
        ("Cold", monster.cold_resist),
        ("Lightning", monster.lightning_resist),
        ("Chaos", monster.chaos_resist),
    ];
    let mut lines = resistances
        .map(|(kind, value)| format!("{kind} Resistance: {}%", number(value)))
        .to_vec();
    lines.push(format!("Damage: {}%", number(monster.damage * 100.0)));
    lines.push(format!("Attack Time: {} s", number(monster.attack_time)));
    if game == Game::Poe2 {
        let spirit = [
            ("Spectre", monster.specter_reservation, ""),
            (
                "Companion",
                monster
                    .companion_reservation
                    .filter(|_| monster.category == MonsterCategory::Beast),
                "%",
            ),
        ];
        lines.extend(
            spirit
                .into_iter()
                .filter_map(|(role, amount, unit)| Some((role, amount?, unit)))
                .map(|(role, amount, unit)| {
                    format!("Spirit as a {role}: {}{unit}", number(amount))
                }),
        );
    }
    lines
}

pub(super) fn monster(
    session: &BuildSession,
    game_data: &GameData,
    key: &str,
) -> Result<Option<(String, EntryDetails)>, SessionError> {
    let game = game_data.game;
    let catalog = session.list_monsters(game, MonsterLibrary::Specters)?;
    let Some(monster) = catalog.monsters.iter().find(|monster| monster.id == key) else {
        return Ok(None);
    };
    let whole = |value: i64| pob_format::localize_number(&value.to_string());
    let rows = (1..)
        .zip(&catalog.level_tables)
        .map(|(level, _)| {
            let stats = compute_monster_stats(monster, game, &catalog, level);
            vec![
                level.to_string(),
                whole(stats.life),
                whole(stats.energy_shield),
                whole(stats.armor),
                whole(stats.evasion),
            ]
        })
        .collect();
    let mut skills = monster.skill_names.clone();
    skills.dedup();
    let sections = [
        DetailSection::lines("Found in", monster.spawn_locations.clone()),
        DetailSection::lines("Skills", skills),
        Some(DetailSection {
            title: "As a Spectre".to_owned(),
            body: SectionBody::Table(Table {
                columns: ["Gem level", "Life", "Energy Shield", "Armour", "Evasion"]
                    .map(str::to_owned)
                    .to_vec(),
                rows,
            }),
        }),
    ];
    let details = EntryDetails {
        card: EntryCard::Text(vec![block(None, monster_lines(monster, game))]),
        sections: sections.into_iter().flatten().collect(),
    };
    Ok(Some((monster.name.trim().to_owned(), details)))
}
