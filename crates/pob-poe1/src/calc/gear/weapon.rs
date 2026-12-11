//! Weapon data of an equipped item (`weaponData` in `Item:BuildModList`).

use pob_core::mod_db::{Mod, ModFlags, ModTag, ModType, ModValue};
use pob_data_gen::game_data::WeaponStats;

use super::super::modlib::round;

/// Damage types in `dmgTypeList` order.
pub(in crate::calc) const DAMAGE_TYPES: [&str; 5] =
    ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

/// Returns `true` for the elemental damage types.
pub(in crate::calc) fn is_elemental(kind: &str) -> bool {
    matches!(kind, "Lightning" | "Cold" | "Fire")
}

/// Local weapon values after item modifiers.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct WeaponData {
    /// Base item type, for example `One Handed Sword`.
    pub(in crate::calc) item_type: String,
    /// Minimum and maximum damage for each of [`DAMAGE_TYPES`].
    pub(in crate::calc) damage: [(f64, f64); 5],
    /// Attacks per second.
    pub(in crate::calc) attack_rate: f64,
    /// Increased attack speed of the weapon itself, in percent (`AttackSpeedInc`).
    pub(in crate::calc) attack_speed_inc: f64,
    /// Critical strike chance in percent.
    pub(in crate::calc) crit_chance: f64,
    /// Base weapon reach (`range`), if present.
    pub(in crate::calc) range: Option<f64>,
    /// Range that the modifiers of the weapon add.
    pub(in crate::calc) range_bonus: f64,
    /// Whether the weapon counts as every one handed melee weapon type (`countsAsAll1H`).
    pub(in crate::calc) counts_as_all_1h: bool,
}

impl WeaponData {
    /// Applies an entry of the `WeaponData` list.
    fn apply_data(&mut self, key: &str, value: Option<f64>) {
        match key {
            "PhysicalMin" => self.damage[0].0 = value.unwrap_or(0.0),
            "PhysicalMax" => self.damage[0].1 = value.unwrap_or(0.0),
            "CritChance" => self.crit_chance = value.unwrap_or(0.0),
            "countsAsAll1H" => self.counts_as_all_1h = true,
            _ => {}
        }
    }
}

/// Weapon types that `countsAsAll1H` weapons count as.
pub(in crate::calc) const ONE_HANDED_MELEE: [&str; 5] = [
    "Claw",
    "Dagger",
    "One Handed Axe",
    "One Handed Mace",
    "One Handed Sword",
];

/// Weapon type flag, two-handedness, and melee use of a base item type (`weaponTypeInfo`).
pub(in crate::calc) fn type_info(item_type: &str) -> Option<(ModFlags, bool, bool)> {
    let (flag, one_hand, melee) = match item_type {
        "Bow" => (ModFlags::BOW, false, false),
        "Claw" => (ModFlags::CLAW, true, true),
        "Dagger" | "Rune Dagger" => (ModFlags::DAGGER, true, true),
        "Staff" | "Warstaff" => (ModFlags::STAFF, false, true),
        "Wand" => (ModFlags::WAND, true, false),
        "One Handed Axe" => (ModFlags::AXE, true, true),
        "One Handed Mace" | "Sceptre" => (ModFlags::MACE, true, true),
        "One Handed Sword" | "Thrusting One Handed Sword" => (ModFlags::SWORD, true, true),
        "Two Handed Axe" => (ModFlags::AXE, false, true),
        "Two Handed Mace" => (ModFlags::MACE, false, true),
        "Two Handed Sword" => (ModFlags::SWORD, false, true),
        _ => return None,
    };
    Some((flag, one_hand, melee))
}

/// Two one handed weapons of different classes (`WieldingDifferentWeaponTypes`). GGG treats
/// thrusting one handed swords as one handed swords.
pub(in crate::calc) fn wields_different_one_handed(
    main: Option<&WeaponData>,
    off: Option<&WeaponData>,
) -> bool {
    let (Some(main), Some(off)) = (main, off) else {
        return false;
    };
    let label = |w: &WeaponData| match w.item_type.as_str() {
        "Thrusting One Handed Sword" => "One Handed Sword".to_owned(),
        other => other.to_owned(),
    };
    let one_hand = |w: &WeaponData| type_info(&w.item_type).is_some_and(|(_, one, _)| one);
    label(main) != label(off) && one_hand(main) && one_hand(off)
}

fn local(mods: &[Mod], name: &str, mod_type: ModType, flags: ModFlags) -> f64 {
    mods.iter()
        .filter(|m| m.name == name && m.mod_type == mod_type && m.flags == flags)
        .filter_map(|m| m.value.as_number())
        .sum()
}

/// The key and the value of each `name` list modifier, such as `WeaponData`.
pub(in crate::calc) fn data_entries<'m>(
    mods: &'m [Mod],
    name: &'m str,
) -> impl Iterator<Item = (&'m str, Option<&'m ModValue>)> {
    mods.iter().filter_map(move |m| match &m.value {
        ModValue::ListEntry(entry) if m.name == name => match entry.get("key") {
            Some(ModValue::Text(key)) => Some((key.as_str(), entry.get("value"))),
            _ => None,
        },
        _ => None,
    })
}

/// Whether the attacks of a weapon use it in both hands.
pub(in crate::calc) fn counts_as_dual_wielding(mods: &[Mod]) -> bool {
    data_entries(mods, "WeaponData").any(|(key, _)| key == "countsAsDualWielding")
}

/// Returns true for modifiers that only change the weapon itself.
pub(in crate::calc) fn is_local(m: &Mod) -> bool {
    if !m.keyword_flags.is_empty() {
        return false;
    }
    let damage = DAMAGE_TYPES.iter().any(|t| {
        m.name == format!("{t}Min")
            || m.name == format!("{t}Max")
            || m.name == format!("Local{t}Damage")
    });
    match m.tags[..] {
        [] => {}
        // "Adds 1 to 2 Fire Damage in Main Hand"
        [ModTag::SlotNumber { .. }] if damage && m.mod_type == ModType::Base => {}
        _ => return false,
    }
    match (m.name.as_str(), m.mod_type) {
        ("LocalElementalDamage" | "WeaponData", _)
        | ("AlternateQualityWeapon" | "WeaponRange" | "WeaponRangeMetre", ModType::Base)
        | (
            "AlternateQualityLocalAttackSpeedPer8Quality"
            | "AlternateQualityLocalCritChancePer4Quality",
            ModType::Inc,
        ) => true,
        ("PhysicalDamage", ModType::Inc) | ("CritChance", ModType::Inc | ModType::Base) => {
            m.flags == ModFlags::NONE
        }
        ("Speed", ModType::Inc) => m.flags == ModFlags::ATTACK,
        (_, ModType::Base | ModType::Inc) if damage => m.flags == ModFlags::NONE,
        _ => false,
    }
}

/// Builds the weapon data from the base item, quality, and local modifiers.
pub(in crate::calc) fn build(
    item_type: &str,
    base: &WeaponStats,
    quality: f64,
    mods: &[Mod],
) -> WeaponData {
    let alternate_quality = |name: &str, per: f64| {
        (quality / per * local(mods, name, ModType::Inc, ModFlags::NONE)).floor()
    };
    let speed_inc = local(mods, "Speed", ModType::Inc, ModFlags::ATTACK)
        + alternate_quality("AlternateQualityLocalAttackSpeedPer8Quality", 8.0);
    let attack_rate = (base.attack_rate_base * (1.0 + speed_inc / 100.0) * 100.0).round() / 100.0;
    let ele_inc = local(mods, "LocalElementalDamage", ModType::Inc, ModFlags::NONE);
    let base_ranges = [
        (base.phys_min, base.phys_max),
        (base.lightning_min, base.lightning_max),
        (base.cold_min, base.cold_max),
        (base.fire_min, base.fire_max),
        (base.chaos_min, base.chaos_max),
    ];
    let mut damage = [(0.0, 0.0); 5];
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let min =
            base_ranges[i].0 + local(mods, &format!("{kind}Min"), ModType::Base, ModFlags::NONE);
        let max =
            base_ranges[i].1 + local(mods, &format!("{kind}Max"), ModType::Base, ModFlags::NONE);
        let scale = match *kind {
            "Physical" => {
                let inc = local(mods, "PhysicalDamage", ModType::Inc, ModFlags::NONE);
                let phys_quality = if local(
                    mods,
                    "AlternateQualityWeapon",
                    ModType::Base,
                    ModFlags::NONE,
                ) > 0.0
                {
                    0.0
                } else {
                    quality
                };
                (1.0 + inc / 100.0) * (1.0 + phys_quality / 100.0)
            }
            "Chaos" => 1.0,
            _ => {
                let inc = local(
                    mods,
                    &format!("Local{kind}Damage"),
                    ModType::Inc,
                    ModFlags::NONE,
                );
                1.0 + (inc + ele_inc) / 100.0
            }
        };
        let (min, max) = (round(min * scale), round(max * scale));
        if min > 0.0 && max > 0.0 {
            damage[i] = (min, max);
        }
    }
    let crit_base =
        base.crit_chance_base + local(mods, "CritChance", ModType::Base, ModFlags::NONE);
    let crit_inc = local(mods, "CritChance", ModType::Inc, ModFlags::NONE)
        + alternate_quality("AlternateQualityLocalCritChancePer4Quality", 4.0);
    let crit_chance = (crit_base * (1.0 + crit_inc / 100.0) * 100.0).round() / 100.0;
    let range_bonus = local(mods, "WeaponRange", ModType::Base, ModFlags::NONE)
        + 10.0 * local(mods, "WeaponRangeMetre", ModType::Base, ModFlags::NONE);
    let mut weapon = WeaponData {
        item_type: item_type.to_owned(),
        damage,
        attack_rate,
        attack_speed_inc: speed_inc,
        crit_chance,
        range: Some(base.range + range_bonus),
        range_bonus,
        counts_as_all_1h: false,
    };
    for (key, value) in data_entries(mods, "WeaponData") {
        weapon.apply_data(key, value.and_then(ModValue::as_number));
    }
    weapon
}
