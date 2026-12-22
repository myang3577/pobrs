//! Local-item modifier classification and hand-scoping rules (`Item.lua` upstream).

use pob_core::mod_db::{KeywordFlags, Mod, ModFlags, ModTag, ModType};

use super::gear::{Locals, WEAPON_DAMAGE};
use super::{ItemContext, SpiritSource};

/// Stat names that change the defenses of an armor piece when they are local to it.
const LOCAL_DEFENSES: &[&str] = &[
    "Armour",
    "Evasion",
    "EnergyShield",
    "ArmourAndEvasion",
    "ArmourAndEnergyShield",
    "EvasionAndEnergyShield",
    "Ward",
    "Defences",
    "EvasionPerLevel",
    "EnergyShieldPerLevel",
    "WardPerLevel",
];

pub(super) fn needs_hand_condition(m: &Mod) -> bool {
    let valid_kw = m.keyword_flags.is_empty() || m.keyword_flags == KeywordFlags::ATTACK;
    if !valid_kw {
        return false;
    }
    let single_crit = m.tags.len() == 1
        && matches!(&m.tags[0], ModTag::Condition { var, neg: false } if var == "CriticalStrike");
    if matches!(m.name.as_str(), "PoisonChance" | "BleedChance")
        && !m.flags.contains(ModFlags::SPELL)
        && (m.tags.is_empty() || single_crit)
    {
        return true;
    }
    if !m.tags.is_empty() {
        return false;
    }
    (matches!(m.name.as_str(), "Accuracy" | "CritMultiplier") && m.flags.is_empty())
        || (m.name == "ImpaleChance" && !m.flags.contains(ModFlags::SPELL))
        || (matches!(
            m.name.as_str(),
            "LifeOnHit" | "ManaOnHit" | "PhysicalDamageLifeLeech" | "PhysicalDamageManaLeech"
        ) && m.flags == ModFlags::ATTACK)
}

fn is_local_block(m: &Mod, lower: &str) -> bool {
    m.name == "BlockChance"
        && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && !lower.contains("global")
        && !lower.contains("equipped")
}

pub(super) fn is_local_item_mod(
    ctx: &ItemContext,
    m: &Mod,
    locals: &mut Locals,
    lower: &str,
) -> bool {
    if is_local_spirit(m) && add_local_spirit(ctx, m, locals) {
        return true;
    }
    if ctx.is_weapon() && locals.add_base_data("WeaponData", m)
        || ctx.is_armor && locals.add_base_data("ArmourData", m)
    {
        return true;
    }
    if add_item_rule(m, locals) {
        return true;
    }
    if is_local_req(m)
        || (ctx.is_armor && is_local_defense(m, lower))
        || (ctx.is_shield && is_local_block(m, lower))
        || (ctx.is_weapon() && is_local_weapon(m, lower))
    {
        locals.add(m);
        return true;
    }
    false
}

/// Adds a modifier that changes a rule of the item. Returns `false` for another modifier.
fn add_item_rule(m: &Mod, locals: &mut Locals) -> bool {
    match (m.name.as_str(), m.mod_type) {
        ("NoAttributeRequirements", ModType::Flag) => locals.no_attr_reqs = true,
        ("AttributeRequirementsConverted", ModType::Flag) => locals.attr_reqs_converted = true,
        ("NoSpirit", ModType::Flag) => locals.no_spirit = true,
        ("SocketedAugmentItemEffect" | "SocketedRuneEffect" | "SocketedSoulCoreEffect", _) => {}
        _ => return false,
    }
    true
}

/// Adds a spirit modifier to the spirit of the item. Returns `false` for an item without spirit.
fn add_local_spirit(ctx: &ItemContext, m: &Mod, locals: &mut Locals) -> bool {
    if ctx.spirit_source == SpiritSource::Base {
        locals.add(m);
    }
    ctx.spirit_source != SpiritSource::None
}

fn is_local_req(m: &Mod) -> bool {
    matches!(
        m.name.as_str(),
        "StrRequirement"
            | "DexRequirement"
            | "IntRequirement"
            | "AttributeRequirementsConvertedToStrength"
            | "AttributeRequirementsConvertedToDexterity"
            | "AttributeRequirementsConvertedToIntelligence"
    ) && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.tags.is_empty()
}

/// Spirit mods on an item with a spirit value are part of that value (`spiritValue` upstream).
fn is_local_spirit(m: &Mod) -> bool {
    m.name == "Spirit"
        && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.flags.is_empty()
        && m.tags.is_empty()
}

fn is_local_defense(m: &Mod, lower_text: &str) -> bool {
    LOCAL_DEFENSES.contains(&m.name.as_str())
        && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && !lower_text.contains("global")
        && !lower_text.contains("equipped")
        && !lower_text.contains("increased maximum energy shield")
}

fn is_local_weapon(m: &Mod, lower_text: &str) -> bool {
    if !m.tags.is_empty() || !m.keyword_flags.is_empty() || lower_text.contains("global") {
        return false;
    }
    let is_damage_add = m.mod_type == ModType::Base
        && m.flags.is_empty()
        && WEAPON_DAMAGE
            .iter()
            .any(|kind| m.name == format!("{kind}Min") || m.name == format!("{kind}Max"));
    let is_phys_inc =
        m.mod_type == ModType::Inc && m.name == "PhysicalDamage" && m.flags.is_empty();
    let is_speed = m.mod_type == ModType::Inc && m.name == "Speed" && m.flags == ModFlags::ATTACK;
    let is_reload_speed =
        m.mod_type == ModType::Inc && m.name == "ReloadSpeed" && m.flags == ModFlags::ATTACK;
    let is_crit = m.name == "CritChance" && m.flags.is_empty() && lower_text.contains("critical");
    let is_local_inc = m.mod_type == ModType::Inc
        && (m.name == "LocalElementalDamage"
            || WEAPON_DAMAGE
                .iter()
                .any(|kind| m.name == format!("Local{kind}Damage")));
    let is_range = m.mod_type == ModType::Base
        && matches!(m.name.as_str(), "WeaponRange" | "WeaponRangeMetre");
    is_damage_add
        || is_phys_inc
        || is_speed
        || is_reload_speed
        || is_crit
        || is_local_inc
        || is_range
        || m.name.starts_with("AlternateQualityLocal")
}

#[cfg(test)]
mod tests {
    use super::is_local_weapon;
    use crate::mod_parser::ModParser;

    #[test]
    fn only_plain_added_damage_is_local_to_a_weapon() {
        let parser = ModParser::empty();
        let local = |line: &str| {
            let mods = parser.parse_mod(line).mods;
            !mods.is_empty()
                && mods
                    .iter()
                    .all(|m| is_local_weapon(m, &line.to_lowercase()))
        };
        assert!(local("Adds 4 to 8 Physical Damage"));
        assert!(!local("Adds 4 to 8 Physical Damage to Attacks"));
        assert!(!local("4 to 8 Physical Thorns damage"));
    }
}
