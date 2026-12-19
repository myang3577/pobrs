//! The computed content of an item card (`ItemsTabClass:AddItemTooltip`).

mod planner_text;

pub use self::planner_text::build_planner_item_text;

use pob_core::build_xml::RawItem;
use pob_core::item::card::{
    ArmorCard, CardLine, CardLineKind, CardProperty, CardSection, ItemCard, WeaponCard,
    is_zero_line, requirement_texts,
};
use pob_core::item::usage::{CardUsageLine, ConsumableCard, Recovery, Stat};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use super::lines::parse_per_socket;
use super::runes::RuneScaling;
use super::{
    allocated_name, apply_read_item, finalize_bonded_items, find_base, read_item, strip_bonded,
};
use crate::calc::setup::Env;
use crate::calc::tree::RadiusLine;
use crate::item::{Item, LineFlag, ModLine, Rarity, parse_item};
use crate::mod_parser::parse_mod;

/// Attributes that each class starts with.
const CLASS_ATTRIBUTE: f64 = 7.0;

/// Computes the card of `raw` for a character of `level`.
#[must_use]
pub fn item_card(
    raw: &RawItem,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    level: u32,
) -> ItemCard {
    let item = read_item(raw, data);
    let lines = lines(&item, data);
    let jewel_sockets = item.jewel_sockets;
    let Some(base) = find_base(data, &item) else {
        return ItemCard {
            lines,
            jewel_sockets,
            ..ItemCard::default()
        };
    };
    let mut env = Env {
        level,
        ..Env::new(constants)
    };
    let required_level = required_level(&item, base, data);
    let usage = usage_lines(&item, base);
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
    if is_spirit_item {
        let spirit = env
            .db
            .sum(ModType::Base, &["Spirit"], &EvalConfig::default());
        let base = base.spirit.unwrap_or_default();
        let text = pob_format::localize_number(&format!("{spirit:.0}"));
        properties.push(CardProperty::number("Spirit", spirit, base, text));
    }
    properties.extend(equipment_properties(&env, base));
    ItemCard {
        properties,
        usage,
        requirements: requirement_texts(required_level, attributes, CLASS_ATTRIBUTE),
        lines,
        jewel_sockets,
    }
}

/// What the flask or charm `item` does when it is used (`Item.lua:2746-2795`). Empty for other
/// items.
fn usage_lines(item: &Item, base: &BaseItemDef) -> Vec<CardUsageLine> {
    let (stats, is_charm) = match (&base.flask, &base.charm) {
        (Some(flask), _) => (flask, false),
        (None, Some(charm)) => (charm, true),
        (None, None) => return Vec::new(),
    };
    let mods: Vec<Mod> = item
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
        .flat_map(|line| parse_mod(&line.text()).mods)
        .collect();
    // `calcLocal`: plain modifiers of the item. `MORE` modifiers multiply.
    let local = |name: &str, mod_type: ModType| {
        let values = mods
            .iter()
            .filter(|m| m.name == name && m.mod_type == mod_type)
            .filter(|m| m.flags.is_empty() && m.keyword_flags.is_empty() && m.tags.is_empty())
            .filter_map(|m| m.value.as_number());
        if mod_type == ModType::More {
            values.map(|value| 1.0 + value / 100.0).product()
        } else {
            values.sum::<f64>()
        }
    };
    let quality = 1.0 + item.quality.unwrap_or(0.0) / 100.0;
    let duration_inc = 1.0 + local("Duration", ModType::Inc) / 100.0;
    let duration_more = local("Duration", ModType::More);
    let round = |value: f64| (value * 10.0).round() / 10.0;
    let duration = if is_charm {
        round(stats.duration * duration_inc * quality * duration_more)
    } else {
        let rate = 1.0 + local("FlaskRecoveryRate", ModType::Inc) / 100.0;
        round(stats.duration * duration_inc / rate * duration_more)
    };
    let instant = local("FlaskInstantRecovery", ModType::Base) / 100.0;
    let recovery_mod = 1.0 + local("FlaskRecovery", ModType::Inc) / 100.0;
    let resource = |base: f64| {
        let amount = base * quality * recovery_mod;
        (!is_charm && base > 0.0).then_some(Recovery {
            gradual: amount * (1.0 - instant),
            instant: amount * instant,
            total: Stat {
                value: amount,
                base,
            },
        })
    };
    let charges_max = (stats.charges_max + local("FlaskCharges", ModType::Base))
        * (1.0 + local("FlaskCharges", ModType::Inc) / 100.0);
    let charges_used =
        (stats.charges_used * (1.0 + local("FlaskChargesUsed", ModType::Inc) / 100.0)).floor();
    ConsumableCard {
        life: resource(stats.life),
        mana: resource(stats.mana),
        duration: Stat {
            value: duration,
            base: stats.duration,
        },
        charges_used: Stat {
            value: charges_used,
            base: stats.charges_used,
        },
        charges_max: Stat {
            value: charges_max,
            base: stats.charges_max,
        },
        buff: stats.buff.clone(),
    }
    .lines()
}

/// Level requirement of an item and of its runes (`Item.lua:1767-1795`).
fn required_level(item: &Item, base: &BaseItemDef, data: &GameDataBundle) -> u32 {
    let unique = data.uniques.iter().find(|unique| {
        matches!(item.rarity, Rarity::Unique | Rarity::Relic)
            && unique.base_name == base.name
            && item.name.split(", ").next() == Some(unique.name.as_str())
    });
    let own = match (unique, item.requirements.level) {
        (Some(unique), level) => {
            let natural = parse_item(&unique.raw).requirements.level;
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
        .properties();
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

fn lines(item: &Item, data: &GameDataBundle) -> Vec<CardLine> {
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
            supported: is_supported(&text),
            range_text: if line.has(LineFlag::Rune) {
                text.clone()
            } else {
                line.line.clone()
            },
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
fn is_supported(text: &str) -> bool {
    let body = strip_bonded(text).unwrap_or(text).trim();
    allocated_name(body).is_some()
        || body.eq_ignore_ascii_case("Reflects opposite Ring")
        || RadiusLine::parse(body).is_some()
        || parse_per_socket(body, "", 1)
            .unwrap_or_else(|| parse_mod(body))
            .is_complete()
}
