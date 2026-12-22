//! The computed content of an item card (`ItemsTabClass:AddItemTooltip`).

mod effective;
mod flavour;
mod notes;
mod planner_text;
mod usage;

pub use self::effective::ItemCardContext;
pub use self::planner_text::build_planner_item_text;

use pob_core::build_xml::RawItem;
use pob_core::item::card::{
    ArmorCard, CardLine, CardLineKind, CardProperty, CardSection, ItemCard, WeaponCard,
    is_zero_line,
};
use pob_core::item::requirements::CardRequirements;
use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};
use pob_core::tree_annotations::NodeGrantedSkill;
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use self::flavour::{flavour_entry, origin_badges, type_line};
use self::usage::usage;
use super::lines::parse_per_socket;
use super::runes::RuneScaling;
use super::{
    allocated_name, apply_read_item, bonded_body, finalize_bonded_items, find_base, read_item,
};
use crate::calc::setup::Env;
use crate::calc::skill::{granted_skill, resolve_byrnabas_storm_caster};
use crate::calc::tree::RadiusLine;
use crate::item::{Item, LineFlag, ModLine, Rarity, parse_item, renamed_unique_title};
use crate::mod_parser::ModParser;

/// Computes the card of `raw` for a character of `level`.
#[must_use]
pub fn item_card(
    raw: &RawItem,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    parser: &ModParser,
    level: u32,
) -> ItemCard {
    let item = read_item(raw, data, parser);
    let lines = lines(&item, data, parser);
    let jewel_sockets = item.jewel_sockets;
    let granted_skills = granted_skills(&item, data, parser);
    let class_restriction = item.class_restriction.clone();
    let catalyst = item
        .catalyst
        .as_deref()
        .and_then(|id| data.catalyst(id))
        .map(|catalyst| catalyst.name.clone());
    let base = find_base(data, &item);
    let entry = flavour_entry(&item, base, data);
    let badge_markers = origin_badges(entry);
    let flavour = entry.map_or_default(|entry| entry.text.clone());
    let Some(base) = base else {
        return ItemCard {
            badge_markers,
            lines,
            jewel_sockets,
            granted_skills,
            class_restriction,
            catalyst,
            flavour,
            ..ItemCard::default()
        };
    };
    let mut env = Env {
        level,
        ..Env::new(constants, parser)
    };
    let required_level = required_level(&item, base, data, parser);
    let (usage, consumable) = usage(&item, base, parser);
    let is_spirit_item = base.spirit.is_some();
    // A weapon in the main hand has local values.
    let deferred = apply_read_item(&mut env, "Weapon 1", item, None, data);
    finalize_bonded_items(&mut env, deferred.into_iter().collect(), data);
    let attributes = env
        .gear
        .item_reqs
        .first()
        .map_or([0.0; 3], |req| [req.str_req, req.dex_req, req.int_req]);
    let mut properties = Vec::new();
    let cfg = EvalConfig::default();
    if is_spirit_item
        && !env
            .db
            .tabulate(Some(ModType::Base), &["Spirit"], &cfg)
            .is_empty()
    {
        let spirit = env.db.sum(ModType::Base, &["Spirit"], &cfg);
        let base = base.spirit.unwrap_or_default();
        let text = pob_format::localize_number(&format!("{spirit:.0}"));
        properties.push(CardProperty::number("Spirit", spirit, base, text));
    }
    properties.extend(equipment_properties(&env, base));
    ItemCard {
        base_id: base.base_id.clone(),
        type_line: Some(type_line(base, entry, data)),
        badge_markers,
        properties,
        usage,
        requirements: CardRequirements {
            level: required_level,
            attributes,
            base_attributes: [base.req_str, base.req_dex, base.req_int].map(f64::from),
            class_attribute: f64::from(constants.characters.lowest_base_attribute()),
        },
        class_restriction,
        catalyst,
        lines,
        jewel_sockets,
        cluster_nodes: Vec::new(),
        granted_skills,
        flavour,
        consumable,
        build: None,
        effective: None,
    }
}

/// The skills that the lines of `item` grant (`item.grantedSkills`).
fn granted_skills(item: &Item, data: &GameDataBundle, parser: &ModParser) -> Vec<NodeGrantedSkill> {
    let mods = item
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
        .flat_map(|line| parser.parse_mod(&line.text()).mods);
    mods.filter(|m| m.name == "ExtraSkill")
        .filter_map(|m| {
            let skill = resolve_byrnabas_storm_caster(item, granted_skill(data, &m)?, data, parser);
            let ModValue::ListEntry(fields) = &m.value else {
                return None;
            };
            let level = fields.get("level").and_then(ModValue::as_number);
            let level = level.and_then(|level| format!("{level:.0}").parse().ok());
            Some(NodeGrantedSkill {
                skill_id: skill.id.clone(),
                level: level.unwrap_or(1).max(1),
            })
        })
        .collect()
}

/// Level requirement of an item and of its runes (`Item.lua:1767-1795`).
fn required_level(
    item: &Item,
    base: &BaseItemDef,
    data: &GameDataBundle,
    parser: &ModParser,
) -> u32 {
    let title = item.name.split(", ").next().map(renamed_unique_title);
    let unique = data.uniques.iter().find(|unique| {
        matches!(item.rarity, Rarity::Unique | Rarity::Relic)
            && unique.base_name == base.name
            && title == Some(unique.name.as_str())
    });
    let own = match (unique, item.requirements.level) {
        (Some(unique), level) => {
            let natural = parse_item(&unique.raw, parser).requirements.level;
            level.max(natural).max(base.req_level)
        }
        (None, 0) => base.req_level,
        (None, level) => level,
    };
    data.runes
        .iter()
        .filter(|rune| item.runes.contains(&rune.name))
        .flat_map(|rune| rune.slots.iter().map(|slot| slot.req_level))
        .fold(own, u32::max)
}

fn equipment_properties(env: &Env, base: &BaseItemDef) -> Vec<CardProperty> {
    if let (Some(weapon), Some(base)) = (&env.gear.weapon, &base.weapon) {
        let [physical, fire, cold, lightning, chaos] = weapon.damage[..] else {
            return Vec::new();
        };
        return WeaponCard {
            physical,
            elemental: [fire, cold, lightning],
            chaos,
            attack_rate: weapon.attack_rate,
            base_attack_rate: base.attack_rate_base,
            crit_chance: weapon.crit_chance,
            base_crit_chance: base.crit_chance_base,
            crit_label: "Critical Hit Chance",
            reload_time: weapon.reload_time.zip(base.reload_time_base),
            range: weapon.range,
        }
        .properties(pob_core::Game::Poe2);
    }
    if let (Some(defenses), Some(base)) = (env.gear.slots.first(), &base.armor) {
        return ArmorCard {
            block: (env.gear.block_chance, base.block_chance),
            armor: (defenses.armor, base.armor_min),
            evasion: (defenses.evasion, base.evasion_min),
            energy_shield: (defenses.energy_shield, base.energy_shield_min),
            ward: (defenses.ward, base.ward_min),
            ward_label: "Runic Ward",
        }
        .properties();
    }
    Vec::new()
}

fn lines(item: &Item, data: &GameDataBundle, parser: &ModParser) -> Vec<CardLine> {
    let scaling = RuneScaling::new(item, find_base(data, item).map(|base| (base, data)));
    let is_implicit = |line: &ModLine| item.implicit_lines.iter().any(|l| std::ptr::eq(l, line));
    let shown = scaling.lines(item).into_iter().map(|line| {
        let text = scaling.shown_text(line);
        let section = if line.has(LineFlag::Enchant) || line.has(LineFlag::Rune) {
            CardSection::Enchant
        } else if line.has(LineFlag::Implicit) || is_implicit(line) {
            CardSection::Implicit
        } else {
            CardSection::Explicit
        };
        CardLine {
            section,
            kind: kind(line, section),
            supported: is_supported(line, &text, data, parser),
            range_text: if line.has(LineFlag::Rune) {
                text.clone()
            } else {
                line.line.clone()
            },
            note: notes::line_note(&text, data, parser),
            text,
            disabled: line.has(LineFlag::Disabled),
            source: line.source,
        }
    });
    shown.filter(|line| !is_zero_line(&line.text)).collect()
}

fn kind(line: &ModLine, section: CardSection) -> CardLineKind {
    if line.has(LineFlag::Rune) {
        return CardLineKind::Rune;
    }
    if line.has(LineFlag::Fractured) {
        return CardLineKind::Fractured;
    }
    if line.has(LineFlag::Crafted) {
        return CardLineKind::Crafted;
    }
    match section {
        CardSection::Enchant => CardLineKind::Enchant,
        CardSection::Implicit => CardLineKind::Implicit,
        CardSection::Explicit => CardLineKind::Explicit,
    }
}

/// Whether the calculation reads the whole line.
fn is_supported(line: &ModLine, text: &str, data: &GameDataBundle, parser: &ModParser) -> bool {
    reads_item_line(bonded_body(line, text).unwrap_or(text), data, parser)
}

/// Whether the calculation reads the whole modifier line `text` of an item.
#[must_use]
pub fn reads_item_line(text: &str, data: &GameDataBundle, parser: &ModParser) -> bool {
    let body = text.trim();
    allocated_name(body).is_some()
        || body.eq_ignore_ascii_case("Reflects opposite Ring")
        || RadiusLine::parse(body).is_some()
        || parse_per_socket(body, "", 1, parser).map_or_else(
            || parser.parse_item_line(body, data).is_complete(),
            |r| r.is_complete(),
        )
}
