//! Equipped items (`CalcSetup.lua` item loop and `Item.lua` `BuildModList` upstream).

use std::collections::HashMap;

use pob_core::build_xml::{BuildDocument, RawItem};
use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModFlags, ModStore, ModTag, ModType};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use super::lines::parse_per_socket;
use super::setup::{Env, active_item_set};
use crate::item::{Item, LineFlag, ModLine, apply_range};
use crate::mod_parser::parse_mod_with_source;

/// Stat names that change the defences of an armour piece when they are local to it.
const LOCAL_DEFENCES: &[&str] = &[
    "Armour",
    "Evasion",
    "EnergyShield",
    "ArmourAndEvasion",
    "ArmourAndEnergyShield",
    "EvasionAndEnergyShield",
    "Defences",
    "EvasionPerLevel",
    "EnergyShieldPerLevel",
];

/// Damage types of a weapon, with the upstream stat name prefix.
const WEAPON_DAMAGE: &[&str] = &["Physical", "Fire", "Cold", "Lightning", "Chaos"];

/// Defences and weapon data of the equipped items.
#[derive(Debug, Default)]
pub(super) struct Gear {
    /// Defences of each armour piece, with local modifiers.
    pub slots: Vec<SlotDefence>,
    /// Sum of the block chance of all shields, in percent.
    pub block_chance: f64,
    /// Number of equipped charms.
    pub charms_equipped: u32,
    /// Main hand weapon.
    pub weapon: Option<Weapon>,
    /// Off-hand weapon, when dual wielding.
    pub offhand: Option<Weapon>,
}

/// Defences of one armour piece.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SlotDefence {
    /// Slot name, for example `Body Armour`.
    pub slot: String,
    /// Armour.
    pub armour: f64,
    /// Evasion rating.
    pub evasion: f64,
    /// Energy shield.
    pub energy_shield: f64,
    /// Runic ward.
    pub ward: f64,
}

/// Local values of a weapon after its own modifiers.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Weapon {
    /// Item class of the base, for example `Bow`.
    pub kind: String,
    /// Average damage `(min, max)` by type, in [`WEAPON_DAMAGE`] order.
    pub damage: Vec<(f64, f64)>,
    /// Critical hit chance in percent.
    pub crit_chance: f64,
    /// Attacks per second.
    pub attack_rate: f64,
    /// Base weapon range.
    pub range: f64,
    /// Base reload time in seconds, if this weapon is a crossbow.
    pub reload_time: Option<f64>,
}

/// Modifiers that apply to one item only.
#[derive(Debug, Default)]
struct Locals {
    sums: HashMap<(String, ModType), f64>,
}

impl Locals {
    fn add(&mut self, m: &Mod) {
        if let Some(value) = m.value.as_number() {
            *self.sums.entry((m.name.clone(), m.mod_type)).or_default() += value;
        }
    }

    fn get(&self, name: &str, mod_type: ModType) -> f64 {
        self.sums
            .get(&(name.to_owned(), mod_type))
            .copied()
            .unwrap_or_default()
    }
}

/// Rounds half away from zero to `places` decimals, as `PoB` `round` does.
fn round_to(value: f64, places: i32) -> f64 {
    let scale = 10f64.powi(places);
    (value * scale).round() / scale
}

/// Returns whether a slot counts for the active weapon set.
pub(super) fn slot_in_use(name: &str, second_set: bool) -> bool {
    if name.contains("Jewel Socket") || name.starts_with("Flask") || name.starts_with("Charm") {
        return false;
    }
    if name.ends_with("Swap") {
        return second_set;
    }
    !(second_set && matches!(name, "Weapon 1" | "Weapon 2"))
}

/// Adds the mods of every equipped item.
pub(super) fn apply_items(env: &mut Env, doc: &BuildDocument, data: &GameDataBundle) {
    let Some(set) = active_item_set(doc) else {
        return;
    };
    env.gear.charms_equipped = u32::try_from(
        set.slots
            .iter()
            .filter(|s| s.item_id != 0 && s.name.starts_with("Charm"))
            .count(),
    )
    .unwrap_or(0);
    for slot in set
        .slots
        .iter()
        .filter(|s| s.item_id != 0 && slot_in_use(&s.name, set.use_second_weapon_set))
    {
        let Some(raw) = doc.items.iter().find(|i| i.id == slot.item_id) else {
            env.warnings.push(format!(
                "slot {} uses missing item {}",
                slot.name, slot.item_id
            ));
            continue;
        };
        apply_item(env, &slot.name, raw, data);
    }
}

/// Adds the mods of the jewel in a socket. Jewels have no local mods.
pub(super) fn apply_jewel(env: &mut Env, doc: &BuildDocument, item_id: u32) {
    let Some(raw) = doc.items.iter().find(|i| i.id == item_id) else {
        return;
    };
    let item = read_item(raw);
    let source = format!("Item:{}", item.name);
    let socketed = socketed_effect(&item);
    for line in item
        .active_lines()
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        env.add_line(&line_text(line, socketed), &source);
    }
}

fn read_item(raw: &RawItem) -> Item {
    Item::from_raw_item(raw)
}

/// Effect factor of rune and soul core lines: `N% increased effect of Socketed Items`.
fn socketed_effect(item: &Item) -> f64 {
    let percent: f64 = item
        .active_lines()
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
        .filter_map(|l| {
            let text = l.text();
            let (number, rest) = text.split_once("% ")?;
            let sign = match rest.split_whitespace().next()? {
                "increased" => 1.0,
                "reduced" => -1.0,
                _ => return None,
            };
            rest.ends_with("effect of Socketed Items")
                .then(|| number.trim().parse::<f64>().ok().map(|n| n * sign))?
        })
        .sum();
    1.0 + percent / 100.0
}

/// Text of one line. Rune lines scale with the effect of socketed items.
fn line_text(line: &ModLine, socketed: f64) -> String {
    if line.has(LineFlag::Rune) && !line.has(LineFlag::Unscalable) && (socketed - 1.0).abs() > 1e-9
    {
        apply_range(&line.line, line.range.unwrap_or(0.5), socketed)
    } else {
        line.text()
    }
}

/// Finds the base of an item. A magic item has no base name, so the longest base name that its
/// name contains wins.
fn find_base<'a>(data: &'a GameDataBundle, item: &Item) -> Option<&'a BaseItemDef> {
    if let Some(base) = item.base_name.as_deref().and_then(|n| data.base_by_name(n)) {
        return Some(base);
    }
    data.bases
        .iter()
        .filter(|base| item.name.contains(&base.name))
        .max_by_key(|base| base.name.len())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpiritSource {
    None,
    Header,
    Base,
}

/// Facts about one item that decide where its modifier lines go.
struct ItemContext {
    source: String,
    sockets: u32,
    is_armour: bool,
    is_shield: bool,
    is_weapon: bool,
    spirit_source: SpiritSource,
    hand_condition: Option<&'static str>,
}

fn hand_condition_for_slot(slot: &str) -> Option<&'static str> {
    match slot {
        "Weapon 1" | "Weapon 1 Swap" => Some("MainHandAttack"),
        "Weapon 2" | "Weapon 2 Swap" => Some("OffHandAttack"),
        _ => None,
    }
}

fn apply_item(env: &mut Env, slot: &str, raw: &RawItem, data: &GameDataBundle) {
    let item = read_item(raw);
    let base = find_base(data, &item);
    let filled = item.runes.iter().filter(|r| !r.is_empty() && *r != "None");
    let spirit_source = if item.spirit.is_some() {
        SpiritSource::Header
    } else if base.and_then(|b| b.spirit).is_some() {
        SpiritSource::Base
    } else {
        SpiritSource::None
    };
    let ctx = ItemContext {
        source: format!("Item:{}", item.name),
        sockets: u32::try_from(filled.count()).unwrap_or(0),
        is_armour: base.is_some_and(|b| b.armour.is_some()),
        is_shield: base
            .and_then(|b| b.armour.as_ref())
            .is_some_and(|a| a.block_chance > 0.0),
        is_weapon: base.is_some_and(|b| b.weapon.is_some()),
        spirit_source,
        hand_condition: hand_condition_for_slot(slot),
    };
    let mut locals = Locals::default();
    let socketed = socketed_effect(&item);
    for line in item
        .active_lines()
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        apply_line(env, &ctx, &line_text(line, socketed), &mut locals);
    }
    let spirit_value = item.spirit.or_else(|| {
        base.and_then(|b| b.spirit).map(|bs| {
            let base_spirit = bs + locals.get("Spirit", ModType::Base);
            let inc = locals.get("Spirit", ModType::Inc);
            (base_spirit * (1.0 + inc / 100.0)).round()
        })
    });
    if let Some(spirit) = spirit_value {
        env.db
            .add_mod(Mod::number("Spirit", ModType::Base, spirit).with_source(&ctx.source));
    }
    let quality = item.quality.unwrap_or(0.0);
    if let Some(armour) = base.and_then(|b| b.armour.as_ref()) {
        if armour.block_chance > 0.0 {
            let local_base = locals.get("BlockChance", ModType::Base);
            let local_inc = locals.get("BlockChance", ModType::Inc);
            env.gear.block_chance +=
                ((armour.block_chance + local_base) * (1.0 + local_inc / 100.0)).floor();
        }
        if armour.movement_penalty > 0.0 {
            env.db.add_mod(
                Mod::number("MovementSpeed", ModType::Base, -armour.movement_penalty)
                    .with_tag(ModTag::not_condition("IgnoreMovementPenalties"))
                    .with_source(&ctx.source),
            );
        }
        add_armour(
            env,
            slot,
            armour.armour_min,
            armour.evasion_min,
            armour.energy_shield_min,
            armour.ward_min,
            &locals,
            quality,
        );
    } else if let Some(weapon) = base.and_then(|b| b.weapon.as_ref()) {
        let built = weapon_data(weapon, base.map_or("", |b| &b.item_type), &locals, quality);
        match ctx.hand_condition {
            Some("MainHandAttack") => env.gear.weapon = Some(built),
            Some("OffHandAttack") => env.gear.offhand = Some(built),
            _ => {}
        }
    }
}

fn needs_hand_condition(m: &Mod) -> bool {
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

fn route_weapon_or_global(
    env: &mut Env,
    ctx: &ItemContext,
    mut m: Mod,
    locals: &mut Locals,
    lower: &str,
) {
    if is_local_spirit(&m) {
        match ctx.spirit_source {
            SpiritSource::Header => return,
            SpiritSource::Base => {
                locals.add(&m);
                return;
            }
            SpiritSource::None => {}
        }
    }
    let local_block = m.name == "BlockChance"
        && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && !lower.contains("global")
        && !lower.contains("equipped");
    let local = (ctx.is_armour && is_local_defence(&m, lower))
        || (ctx.is_shield && local_block)
        || (ctx.is_weapon && is_local_weapon(&m, lower));
    if local {
        locals.add(&m);
        return;
    }
    if ctx.is_weapon
        && let Some(cond) = ctx.hand_condition
        && needs_hand_condition(&m)
    {
        m.tags.push(ModTag::condition(cond));
    }
    env.db.add_mod(m);
}

/// Reads one line of an item. Local mods go to `locals`, the rest to the global database.
fn apply_line(env: &mut Env, ctx: &ItemContext, text: &str, locals: &mut Locals) {
    let trimmed = text.trim();
    if let Some(name) = trimmed.strip_prefix("Allocates ") {
        env.allocates.push(name.trim().to_owned());
        return;
    }
    let body = if let Some(rest) = trimmed
        .strip_prefix("Bonded: ")
        .or_else(|| trimmed.strip_prefix("bonded: "))
    {
        if !env.db.flag(&["CanUseBonded"], &EvalConfig::default()) {
            return;
        }
        rest
    } else {
        text
    };
    let result = parse_per_socket(body, &ctx.source, ctx.sockets)
        .unwrap_or_else(|| parse_mod_with_source(body, &ctx.source));
    if !result.is_complete() {
        env.add_parsed(&result, text);
        return;
    }
    let lower = body.to_lowercase();
    for m in result.mods {
        route_weapon_or_global(env, ctx, m, locals, &lower);
    }
}

/// Spirit mods on an item with a spirit value are part of that value (`spiritValue` upstream).
fn is_local_spirit(m: &Mod) -> bool {
    m.name == "Spirit"
        && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.flags.is_empty()
        && m.tags.is_empty()
}

fn is_local_defence(m: &Mod, lower_text: &str) -> bool {
    LOCAL_DEFENCES.contains(&m.name.as_str())
        && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && !lower_text.contains("global")
        && !lower_text.contains("equipped")
}

fn is_local_weapon(m: &Mod, lower_text: &str) -> bool {
    if !m.tags.is_empty() || lower_text.contains("global") {
        return false;
    }
    let is_damage_add = m.mod_type == ModType::Base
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
    is_damage_add || is_phys_inc || is_speed || is_reload_speed || is_crit || is_local_inc
}

/// Adds the defences of one armour piece (`Item.lua` `armourData`).
#[expect(clippy::too_many_arguments, reason = "Base stats of one armour piece.")]
fn add_armour(
    env: &mut Env,
    slot: &str,
    armour: f64,
    evasion: f64,
    energy_shield: f64,
    ward: f64,
    l: &Locals,
    quality: f64,
) {
    let base = |name: &str| l.get(name, ModType::Base);
    let inc = |name: &str| l.get(name, ModType::Inc);
    let defences = inc("Defences");
    let scale = 1.0 + quality / 100.0;
    let value = |flat: f64, own: &str, pair_a: &str, pair_b: &str| {
        let total_base = flat + base(own) + base(pair_a) + base(pair_b);
        let total_inc = inc(own) + inc(pair_a) + inc(pair_b) + defences;
        (total_base * (1.0 + total_inc / 100.0) * scale).round()
    };
    // `Has +N to <defence> per player level` adds after rounding (`GetArmourDataValue` upstream).
    let per_level = |name: &str| (base(name) * f64::from(env.level)).round();
    let defence = SlotDefence {
        slot: slot.to_owned(),
        armour: value(
            armour,
            "Armour",
            "ArmourAndEvasion",
            "ArmourAndEnergyShield",
        ),
        evasion: value(
            evasion,
            "Evasion",
            "ArmourAndEvasion",
            "EvasionAndEnergyShield",
        ) + per_level("EvasionPerLevel"),
        energy_shield: value(
            energy_shield,
            "EnergyShield",
            "ArmourAndEnergyShield",
            "EvasionAndEnergyShield",
        ) + per_level("EnergyShieldPerLevel"),
        ward: ((ward + base("Ward")) * (1.0 + (inc("Ward") + defences) / 100.0) * scale).round(),
    };
    env.gear.slots.push(defence);
}

/// Computes the weapon values (`Item.lua` `weaponData`).
fn weapon_data(
    base: &pob_data_gen::game_data::WeaponStats,
    kind: &str,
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
            let scale = match *kind {
                "Physical" => {
                    (1.0 + l.get("PhysicalDamage", ModType::Inc) / 100.0) * (1.0 + quality / 100.0)
                }
                "Chaos" => 1.0,
                _ => {
                    1.0 + (l.get(&format!("Local{kind}Damage"), ModType::Inc) + local_elemental)
                        / 100.0
                }
            };
            let add_min = l.get(&format!("{kind}Min"), ModType::Base);
            let add_max = l.get(&format!("{kind}Max"), ModType::Base);
            // Whole numbers, as upstream `round` does.
            (
                ((min + add_min) * scale).round(),
                ((max + add_max) * scale).round(),
            )
        })
        .collect();
    let crit_base = base.crit_chance_base + l.get("CritChance", ModType::Base);
    let crit_inc = l.get("CritChance", ModType::Inc);
    let speed_inc = l.get("Speed", ModType::Inc);
    let reload_inc = l.get("ReloadSpeed", ModType::Inc) + speed_inc;
    let reload_time = base
        .reload_time_base
        .map(|base_reload| round_to(base_reload / (1.0 + reload_inc / 100.0).max(1e-6), 2));
    Weapon {
        kind: kind.to_owned(),
        damage,
        crit_chance: round_to(crit_base * (1.0 + crit_inc / 100.0), 2),
        attack_rate: round_to(base.attack_rate_base * (1.0 + speed_inc / 100.0), 2),
        range: base.range,
        reload_time,
    }
}
