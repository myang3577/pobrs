//! Gear totals, item requirements, armor slot data, and local weapon computation.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use pob_core::mod_db::{Mod, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::game_data::{BaseItemDef, WeaponStats, WeaponTypeDef};

use super::super::setup::Env;
use super::ItemContext;
use super::breakdown::colored_name;
use super::consumables::ActiveConsumable;
use crate::item::Item;

/// Damage types of a weapon, with the upstream stat name prefix.
pub(in crate::calc) const WEAPON_DAMAGE: &[&str] =
    &["Physical", "Fire", "Cold", "Lightning", "Chaos"];

/// Defenses and weapon data of the equipped items.
#[derive(Debug, Default)]
pub(in crate::calc) struct Gear {
    /// Defenses of each armor piece, with local modifiers.
    pub slots: Vec<SlotDefense>,
    /// Sum of the block chance of all shields, in percent.
    pub block_chance: f64,
    /// Distinct item IDs of equipped charms, active or not.
    pub equipped_charms: BTreeSet<u32>,
    /// True when the active offhand slot (`Weapon 2` / `Weapon 2 Swap`) holds a shield.
    pub has_shield: bool,
    /// Whether any item is in the active off-hand slot.
    pub off_hand_item: bool,
    /// Main hand weapon.
    pub weapon: Option<Weapon>,
    /// Off-hand weapon, when dual wielding.
    pub offhand: Option<Weapon>,
    /// Modifiers of the equipped items whose effect `EffectOfBonusesFrom<name>` changes, by name.
    pub bonus_mods: BTreeMap<&'static str, Vec<Mod>>,
    /// Increased bonuses from a focus, in percent. Only passive skills change them.
    pub focus_bonus: f64,
    /// Unscaled local attribute requirements of equipped items (`requirementsTableItems`).
    pub item_reqs: Vec<ItemRequirement>,
    /// Highest `lifeTotal` across equipped life flasks (`LifeFlaskRecovery` upstream).
    pub life_flask_recovery: Option<f64>,
    /// Maximum charges of equipped flasks keyed by `<SubType><Slot>MaxCharges`.
    pub flask_max_charges: Vec<(String, f64)>,
    /// Active flasks (`slot.active == true`) in slot order.
    pub active_flasks: Vec<ActiveConsumable>,
    /// Active charms (`slot.active == true`) in slot order.
    pub active_charms: Vec<ActiveConsumable>,
    /// The unique titles or base names of equipped charms by their lowercase form
    /// (`WildwoodEmpowermentsFromCharms`).
    pub charm_empowerments: BTreeMap<String, String>,
    /// Flask effect and duration mods, read before skill buffs. `None` until the flask buff pass.
    pub flask_inputs: Option<FlaskInputs>,
    /// Count of each augment in the items and on the character (`augmentCounts`).
    pub augments: BTreeMap<String, u32>,
}

/// Flask mods that upstream reads once, before skill buffs change the mod database
/// (`CalcPerform.lua:1580-1588`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::calc) struct FlaskInputs {
    /// Increased flask effect of the player.
    pub effect_inc: f64,
    /// Increased effect of magic utility flasks of the player.
    pub effect_inc_magic: f64,
    /// Increased flask duration.
    pub duration_inc: f64,
    /// Increased flask recovery rate.
    pub total_rate_inc: f64,
}

/// Unscaled attribute requirements of one equipped item slot (`Item.lua:2876-2894`).
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct ItemRequirement {
    /// Name of the item.
    pub name: String,
    /// Name of the item in the color of its rarity, as the Calcs tab shows it.
    pub label: String,
    /// Slot name without any `" Swap"` suffix.
    pub slot: String,
    /// True when the item base is a weapon.
    pub is_weapon: bool,
    /// True when the item base is a melee weapon.
    pub is_melee_weapon: bool,
    /// Required strength after local modifiers, before global multipliers.
    pub str_req: f64,
    /// Required dexterity after local modifiers, before global multipliers.
    pub dex_req: f64,
    /// Required intelligence after local modifiers, before global multipliers.
    pub int_req: f64,
}

/// Defenses of one armor piece.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct SlotDefense {
    /// Slot name, for example `Body Armour`.
    pub slot: String,
    /// Armor.
    pub armor: f64,
    /// Evasion rating.
    pub evasion: f64,
    /// Energy shield.
    pub energy_shield: f64,
    /// Runic ward.
    pub ward: f64,
}

/// Local values of a weapon after its own modifiers.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::calc) struct Weapon {
    /// Item class of the base, for example `Bow`.
    pub kind: String,
    /// The weapon type info of [`Self::kind`] (`data.weaponTypeInfo`). `None` for an unarmed hand
    /// and a shield.
    pub type_info: Option<WeaponTypeDef>,
    /// Average damage `(min, max)` by type, in [`WEAPON_DAMAGE`] order.
    pub damage: Vec<(f64, f64)>,
    /// Critical hit chance in percent.
    pub crit_chance: f64,
    /// Attacks per second.
    pub attack_rate: f64,
    /// Increased attack speed on the weapon itself, in percent (`AttackSpeedInc`).
    pub local_speed_inc: f64,
    /// Base weapon range.
    pub range: f64,
    /// Base reload time in seconds, if this weapon is a crossbow.
    pub reload_time: Option<f64>,
    /// Local flat accuracy on the weapon (`AccuracyOnWeapon`).
    pub accuracy: f64,
}

/// Modifiers that apply to one item only.
#[derive(Debug, Default)]
pub(super) struct Locals {
    sums: HashMap<(String, ModType), f64>,
    pub no_attr_reqs: bool,
    pub attr_reqs_converted: bool,
    pub no_spirit: bool,
    pub weapon_accuracy: f64,
    /// Values of the base that lines set (`WeaponData` and `ArmourData`). `None` for a value that
    /// is removed.
    pub base_data: HashMap<String, Option<f64>>,
}

impl Locals {
    /// Modifiers of the item `name` that no line of the item has (`Item.lua:3016`).
    pub(super) fn of_item(name: &str) -> Self {
        let mut locals = Self::default();
        if name.starts_with("Geofri's Sanctuary") {
            locals
                .base_data
                .insert("EnergyShield".to_owned(), Some(0.0));
        }
        locals
    }

    /// Adds a value of the list `list` that replaces one of the base. Returns `false` for another
    /// modifier.
    pub(super) fn add_base_data(&mut self, list: &str, m: &Mod) -> bool {
        let ModValue::ListEntry(entry) = &m.value else {
            return false;
        };
        let Some(ModValue::Text(key)) = entry.get("key").filter(|_| m.name == list) else {
            return false;
        };
        let value = match entry.get("value") {
            Some(ModValue::Bool(set)) => Some(f64::from(u8::from(*set))),
            value => value.and_then(ModValue::as_number),
        };
        self.base_data.insert(key.clone(), value);
        true
    }

    /// Number that replaces the value `key` of the base.
    fn base_value(&self, key: &str) -> Option<f64> {
        self.base_data.get(key).copied().flatten()
    }

    /// Bonus of a line for each `step` percent of `quality` (`AlternateQualityLocal<name>`).
    fn per_quality(&self, name: &str, mod_type: ModType, step: f64, quality: f64) -> f64 {
        let name = format!("AlternateQualityLocal{name}");
        (quality / step * self.get(&name, mod_type)).floor()
    }

    pub(super) fn add(&mut self, m: &Mod) {
        if let Some(value) = m.value.as_number() {
            *self.sums.entry((m.name.clone(), m.mod_type)).or_default() += value;
        }
    }

    pub(super) fn get(&self, name: &str, mod_type: ModType) -> f64 {
        self.sums
            .get(&(name.to_owned(), mod_type))
            .copied()
            .unwrap_or_default()
    }
}

/// Rounds half away from zero to `places` decimals, as `PoB` `round` does.
pub(super) fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

/// The name of the item that gives modifiers with `source`. The name of a rare or unique item does
/// not have the name of its base.
fn item_name(source: &str, base: &BaseItemDef) -> String {
    let name = source.strip_prefix("Item:").unwrap_or(source);
    if name.contains(&base.name) {
        name.to_owned()
    } else {
        format!("{name}, {}", base.name)
    }
}

/// Computes local item attribute requirements (`Item.lua:2876-2894`). `weapon_type` is the weapon
/// type of the base.
pub(super) fn item_requirement(
    (name, slot): (&str, &str),
    base: &BaseItemDef,
    weapon_type: Option<&WeaponTypeDef>,
    l: &Locals,
) -> ItemRequirement {
    let clean_slot = super::base_weapon_slot_name(slot).to_owned();
    let is_weapon = base.weapon.is_some();
    let is_melee_weapon = is_weapon && weapon_type.is_some_and(|kind| kind.melee);
    let (str_req, dex_req, int_req) = if l.no_attr_reqs {
        (0.0, 0.0, 0.0)
    } else if l.attr_reqs_converted {
        let base_s = f64::from(base.req_str);
        let base_d = f64::from(base.req_dex);
        let base_i = f64::from(base.req_int);
        let c_s = l.get("AttributeRequirementsConvertedToStrength", ModType::Base) / 100.0;
        let c_d = l.get("AttributeRequirementsConvertedToDexterity", ModType::Base) / 100.0;
        let c_i = l.get(
            "AttributeRequirementsConvertedToIntelligence",
            ModType::Base,
        ) / 100.0;
        let i_base = c_i * (base_s + base_d) + (base_i + l.get("IntRequirement", ModType::Base))
            - base_i * (c_s + c_d);
        let d_base = c_d * (base_s + base_i) + (base_d + l.get("DexRequirement", ModType::Base))
            - base_d * (c_s + c_i);
        let s_base = c_s * (base_i + base_d) + (base_s + l.get("StrRequirement", ModType::Base))
            - base_s * (c_d + c_i);
        (
            (s_base * (1.0 + l.get("StrRequirement", ModType::Inc) / 100.0)).floor(),
            (d_base * (1.0 + l.get("DexRequirement", ModType::Inc) / 100.0)).floor(),
            (i_base * (1.0 + l.get("IntRequirement", ModType::Inc) / 100.0)).floor(),
        )
    } else {
        let calc = |base_val: u32, stat: &str| {
            let total = f64::from(base_val) + l.get(stat, ModType::Base);
            (total * (1.0 + l.get(stat, ModType::Inc) / 100.0)).floor()
        };
        (
            calc(base.req_str, "StrRequirement"),
            calc(base.req_dex, "DexRequirement"),
            calc(base.req_int, "IntRequirement"),
        )
    };
    ItemRequirement {
        name: name.to_owned(),
        label: String::new(),
        slot: clean_slot,
        is_weapon,
        is_melee_weapon,
        str_req,
        dex_req,
        int_req,
    }
}

/// Adds the defenses of one armor piece (`Item.lua` `armourData`).
#[expect(clippy::too_many_arguments, reason = "Base stats of one armour piece.")]
pub(super) fn add_armor(
    env: &mut Env,
    slot: &str,
    armor: f64,
    evasion: f64,
    energy_shield: f64,
    ward: f64,
    l: &Locals,
    quality: f64,
) {
    let base = |name: &str| l.get(name, ModType::Base);
    let inc = |name: &str| l.get(name, ModType::Inc);
    let defenses = inc("Defences");
    let scale = if base("AlternateQualityArmour") > 0.0 {
        1.0
    } else {
        1.0 + quality / 100.0
    };
    let multiplier = |own: &str, pair_a: &str, pair_b: &str| {
        1.0 + (inc(own) + inc(pair_a) + inc(pair_b) + defenses) / 100.0
    };
    // Upstream multiplies the increases and the quality before the flat value, except for armor
    // (`armourData.<name>Scale`). The order changes the rounding of a value such as 202.5.
    let value = |flat: f64, own: &str, pair_a: &str, pair_b: &str, per_level: &str| {
        let level_bonus = (base(per_level) * f64::from(env.level)).floor();
        let total_base = flat + base(own) + base(pair_a) + base(pair_b) + level_bonus;
        (total_base * (multiplier(own, pair_a, pair_b) * scale)).round()
    };
    let armor_base =
        armor + base("Armour") + base("ArmourAndEvasion") + base("ArmourAndEnergyShield");
    let defense = SlotDefense {
        // Upstream keeps swapped weapons in the plain `Weapon 1` and `Weapon 2` slots.
        slot: super::base_weapon_slot_name(slot).to_owned(),
        armor: (armor_base
            * multiplier("Armour", "ArmourAndEvasion", "ArmourAndEnergyShield")
            * scale)
            .round(),
        evasion: value(
            evasion,
            "Evasion",
            "ArmourAndEvasion",
            "EvasionAndEnergyShield",
            "EvasionPerLevel",
        ),
        energy_shield: l.base_value("EnergyShield").unwrap_or_else(|| {
            value(
                energy_shield,
                "EnergyShield",
                "ArmourAndEnergyShield",
                "EvasionAndEnergyShield",
                "EnergyShieldPerLevel",
            )
        }),
        ward: value(ward, "Ward", "", "", "WardPerLevel"),
    };
    env.gear.slots.push(defense);
}

/// Sets the conditions of the active off-hand armor (`CalcPerform.lua:272-277`).
fn record_offhand_condition(env: &mut Env, item_type: &str) {
    match item_type {
        "Shield" => {
            env.gear.has_shield = true;
            env.db.state.set_condition("UsingShield", true);
        }
        "Focus" => env.db.state.set_condition("UsingFocus", true),
        _ => {}
    }
}

/// Applies armor block/movement penalty, weapon stats, and item requirements for one item.
pub(super) fn record_base_equipment(
    env: &mut Env,
    slot: &str,
    base: &BaseItemDef,
    locals: &Locals,
    item: &Item,
    ctx: &ItemContext,
) {
    let (source, hand_condition) = (ctx.source.as_str(), ctx.hand_condition);
    let weapon_type = ctx.weapon_type.as_ref();
    let quality = item.quality.unwrap_or(0.0);
    let name = item_name(source, base);
    let mut req = item_requirement((&name, slot), base, weapon_type, locals);
    req.label = colored_name(item);
    if req.str_req > 0.0 || req.dex_req > 0.0 || req.int_req > 0.0 {
        env.gear.item_reqs.push(req);
    }
    if let Some(armor) = base.armor.as_ref() {
        if hand_condition == Some("OffHandAttack") {
            record_offhand_condition(env, &base.item_type);
        }
        if armor.block_chance > 0.0 {
            let local_base = locals.get("BlockChance", ModType::Base);
            let local_inc = locals.get("BlockChance", ModType::Inc);
            let block_chance =
                ((armor.block_chance + local_base) * (1.0 + local_inc / 100.0)).floor();
            env.gear.block_chance += locals.base_value("BlockChance").unwrap_or(block_chance);
        }
        if armor.movement_penalty > 0.0 {
            env.db.add_mod(
                Mod::number("MovementSpeed", ModType::Base, -armor.movement_penalty)
                    .with_tag(ModTag::not_condition("IgnoreMovementPenalties"))
                    .with_source(source),
            );
        }
        add_armor(
            env,
            slot,
            armor.armor_min,
            armor.evasion_min,
            armor.energy_shield_min,
            armor.ward_min,
            locals,
            quality,
        );
    } else if let Some(weapon) = base.weapon.as_ref() {
        let built = weapon_data(weapon, (&base.item_type, weapon_type), locals, quality);
        match hand_condition {
            Some("MainHandAttack") => {
                if locals.base_data.contains_key("countsAsDualWielding") {
                    env.gear.offhand = Some(built.clone());
                }
                env.gear.weapon = Some(built);
            }
            Some("OffHandAttack") => env.gear.offhand = Some(built),
            _ => {}
        }
    }
}

/// Computes the weapon values (`Item.lua` `weaponData`) of a base of the item type `kind` and the
/// weapon type `weapon_type`.
pub(super) fn weapon_data(
    base: &WeaponStats,
    (kind, weapon_type): (&str, Option<&WeaponTypeDef>),
    l: &Locals,
    quality: f64,
) -> Weapon {
    let bases = [
        (base.phys_min, base.phys_max),
        (base.fire_min, base.fire_max),
        (base.cold_min, base.cold_max),
        (base.lightning_min, base.lightning_max),
        (base.chaos_min, base.chaos_max),
    ];
    let local_elemental = l.get("LocalElementalDamage", ModType::Inc);
    let damage = WEAPON_DAMAGE
        .iter()
        .zip(bases)
        .map(|(kind, (min, max))| {
            let (increased, quality) = match *kind {
                "Physical" => (l.get("PhysicalDamage", ModType::Inc), quality),
                "Chaos" => (0.0, 0.0),
                _ => (
                    l.get(&format!("Local{kind}Damage"), ModType::Inc) + local_elemental,
                    0.0,
                ),
            };
            let scale = |value: f64| value * (1.0 + increased / 100.0) * (1.0 + quality / 100.0);
            let damage = |bound: &str, base: f64| {
                let name = format!("{kind}{bound}");
                let added = l.get(&name, ModType::Base);
                match l.base_data.get(&name) {
                    Some(value) => value.unwrap_or(0.0),
                    None => scale(base + added).round(),
                }
            };
            (damage("Min", min), damage("Max", max))
        })
        .collect();
    let crit_base = base.crit_chance_base + l.get("CritChance", ModType::Base);
    let crit_inc = l.get("CritChance", ModType::Inc)
        + l.per_quality("CritChancePer4Quality", ModType::Inc, 4.0, quality);
    let crit_chance = round_to(crit_base * (1.0 + crit_inc / 100.0), 2);
    let speed_inc = l.get("Speed", ModType::Inc)
        + l.per_quality("AttackSpeedPer8Quality", ModType::Inc, 8.0, quality);
    let range_bonus = l.get("WeaponRange", ModType::Base)
        + 10.0 * l.get("WeaponRangeMetre", ModType::Base)
        + l.per_quality("WeaponRangePer10Quality", ModType::Base, 10.0, quality);
    let reload_inc = l.get("ReloadSpeed", ModType::Inc) + speed_inc;
    let reload_time = base
        .reload_time_base
        .map(|base_reload| round_to(base_reload / (1.0 + reload_inc / 100.0).max(1e-6), 2));
    Weapon {
        kind: kind.to_owned(),
        type_info: weapon_type.cloned(),
        damage,
        crit_chance: l.base_value("CritChance").unwrap_or(crit_chance),
        attack_rate: round_to(base.attack_rate_base * (1.0 + speed_inc / 100.0), 2),
        local_speed_inc: speed_inc,
        range: base.range + range_bonus,
        reload_time,
        accuracy: l.weapon_accuracy,
    }
}
