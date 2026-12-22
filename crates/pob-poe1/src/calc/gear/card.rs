//! The computed content of an item card (`ItemsTabClass:AddItemTooltip`).

mod flavour;

use pob_core::build_xml::RawItem;
use pob_core::item::card::{
    ArmorCard, CardLine, CardLineKind, CardProperty, CardSection, ItemCard, WeaponCard,
    is_zero_line,
};
use pob_core::item::requirements::{CardBuild, CardRequirements};
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};
use pob_data_gen::tree::PassiveTreeData;

use self::flavour::flavour_text;
use super::{SlotItem, active_item_lines, process};
use crate::calc::Poe1CalcOutput;
use crate::calc::buffs::flasks::{ConsumableEffects, consumable_data, usage_lines};
use crate::calc::cluster;
use crate::calc::setup::{Env, is_jewel_line, node_granted_skills};
use crate::item::{ItemBases, ItemModLine, ParsedItem};
use crate::mod_parser::ModParser;

/// Computes the card of `raw`. `bases` is the base table of `data`, `tree` has the notables of
/// cluster jewels, and `constants` has the attributes that the classes start with. The reminder
/// notes have the texts of Ruthless when `ruthless`.
#[must_use]
pub fn item_card(
    raw: &RawItem,
    data: &GameDataBundle,
    bases: &ItemBases,
    (tree, constants): (&PassiveTreeData, &Poe1Constants),
    parser: &ModParser,
    ruthless: bool,
) -> ItemCard {
    // A weapon in the main hand has local values.
    let (item, parsed, _) = process("Weapon 1", raw, data, bases, parser);
    let base = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    let level = parsed.level_req.or_else(|| base.map(|base| base.req_level));
    let base_attributes = [parsed.str_req, parsed.dex_req, parsed.int_req].map(f64::from);
    let mut lines = lines(&parsed, parser);
    parser.item_reminders().set_notes(&mut lines, ruthless);
    ItemCard {
        base_id: base.and_then(|base| base.base_id.clone()),
        type_line: base.and_then(|base| weapon_type_line(base, data)),
        badge_markers: Vec::new(),
        properties: base.map_or_default(|base| properties(&item, base)),
        usage: base.map_or_default(|base| usage_lines(&parsed, base, parser)),
        requirements: CardRequirements {
            level: level.unwrap_or(0),
            attributes: item.req,
            base_attributes,
            class_attribute: f64::from(constants.characters.lowest_base_attribute()),
        },
        class_restriction: parsed.class_restriction.clone(),
        catalyst: parsed
            .catalyst
            .as_deref()
            .and_then(|id| data.catalyst(id))
            .map(|catalyst| catalyst.name.clone()),
        flavour: flavour_text(&parsed, base, &lines, data),
        lines,
        jewel_sockets: item.abyssal_sockets,
        cluster_nodes: cluster::card_nodes(&parsed, tree, parser),
        granted_skills: node_granted_skills(data, &active_item_lines(&parsed, parser), parser),
        consumable: base.and_then(|base| consumable_data(&parsed, base, parser)),
        build: None,
        effective: None,
    }
}

/// What a calculated build gives the cards of items: what the requirements compare with and the
/// sums that the effective stats of flasks and tinctures read.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemCardContext {
    build: CardBuild,
    consumables: ConsumableEffects,
}

impl ItemCardContext {
    /// The context of the build of `env` after the calculation of `output`.
    pub(in crate::calc) fn of(env: &Env<'_>, output: &Poe1CalcOutput) -> Self {
        let character = (env.doc.meta.level, env.doc.meta.class_name.clone());
        Self {
            build: CardBuild::of(character, &env.db, |name| output.stat(name)),
            consumables: ConsumableEffects::of(env, output),
        }
    }

    /// Puts what the build gives into `card`.
    pub fn apply(&self, card: &mut ItemCard) {
        card.set_build(&self.build, |data| self.consumables.stats(data));
    }
}

/// Weapon type line shown above weapon properties (`ItemsTabClass:AddItemTooltip`,
/// `weaponTypeInfo[base.type].label or base.subType or base.type`).
fn weapon_type_line(base: &BaseItemDef, data: &GameDataBundle) -> Option<String> {
    base.weapon.as_ref()?;
    let label = data
        .weapon_type(&base.item_type)
        .and_then(|kind| kind.label.as_deref());
    Some(
        label
            .or(base.sub_type.as_deref())
            .unwrap_or(&base.item_type)
            .to_owned(),
    )
}

fn properties(item: &SlotItem, base: &BaseItemDef) -> Vec<CardProperty> {
    if let (Some(weapon), Some(base)) = (&item.weapon, &base.weapon) {
        let [physical, lightning, cold, fire, chaos] = weapon.damage;
        return WeaponCard {
            physical,
            elemental: [fire, cold, lightning],
            chaos,
            attack_rate: weapon.attack_rate,
            base_attack_rate: base.attack_rate_base,
            crit_chance: weapon.crit_chance,
            base_crit_chance: base.crit_chance_base,
            crit_label: "Critical Strike Chance",
            reload_time: None,
            range: weapon.range.unwrap_or(base.range),
        }
        .properties(pob_core::Game::Poe1);
    }
    if let (Some(defenses), Some(base)) = (&item.defenses, &base.armor) {
        return ArmorCard {
            block: (defenses.block, base.block_chance),
            armor: (defenses.armor, base.armor_max),
            evasion: (defenses.evasion, base.evasion_max),
            energy_shield: (defenses.energy_shield, base.energy_shield_max),
            ward: (defenses.ward, base.ward_max),
            ward_label: "Ward",
        }
        .properties();
    }
    Vec::new()
}

fn lines(item: &ParsedItem, parser: &ModParser) -> Vec<CardLine> {
    let mut out = Vec::new();
    for (section, list) in [
        (CardSection::Enchant, &item.enchants),
        (CardSection::Enchant, &item.scourge_mods),
        (CardSection::Implicit, &item.implicit_mods),
        (CardSection::Explicit, &item.explicit_mods),
        (CardSection::Explicit, &item.crucible_mods),
    ] {
        for line in list {
            let shown = CardLine {
                section,
                kind: kind(line, section),
                text: item.mod_line_value(line),
                range_text: line.text.clone(),
                supported: true,
                disabled: line.tags.disabled,
                source: line.source,
                note: None,
            };
            let count = item.mod_line_variant_count(&line.tags);
            out.extend(std::iter::repeat_n(shown, count));
        }
    }
    mark_unsupported(item, &mut out, parser);
    out.retain(|line| !is_zero_line(&line.text));
    out
}

fn kind(line: &ItemModLine, section: CardSection) -> CardLineKind {
    if line.tags.fractured {
        return CardLineKind::Fractured;
    }
    if line.tags.crafted {
        return CardLineKind::Crafted;
    }
    match section {
        CardSection::Enchant => CardLineKind::Enchant,
        CardSection::Implicit => CardLineKind::Implicit,
        CardSection::Explicit => CardLineKind::Explicit,
    }
}

/// Marks the lines that the calculation does not read. A modifier can use two lines
/// (`Item.lua:1199-1216`).
fn mark_unsupported(item: &ParsedItem, lines: &mut [CardLine], parser: &ModParser) {
    let is_cluster = cluster::is_cluster_jewel(item, parser);
    let alone = |text: &str| {
        parser.parse_line(text).is_complete()
            || (is_cluster && cluster::is_descriptor_line(text, parser))
            || is_jewel_line(text, parser)
    };
    let mut next_is_read = false;
    for index in 0..lines.len() {
        let read = std::mem::take(&mut next_is_read) || alone(&lines[index].text);
        if !read && let Some(next) = lines.get(index + 1) {
            next_is_read = alone(&format!("{} {}", lines[index].text, next.text));
        }
        lines[index].supported = read || next_is_read;
    }
}
