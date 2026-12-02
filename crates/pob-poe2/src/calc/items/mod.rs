//! Equipped items (`CalcSetup.lua` item loop and `Item.lua` `BuildModList` upstream).

mod gear;

pub(super) use gear::{Gear, SlotDefence, WEAPON_DAMAGE, Weapon};
use gear::{Locals, record_base_equipment, record_flask};
use pob_core::build_xml::{BuildDocument, ItemSet, RawItem};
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
    "WardPerLevel",
];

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

/// An equipped item whose `Bonded:` lines and gear totals await `CanUseBonded` resolution.
pub(super) struct DeferredBondedItem {
    slot: String,
    item: Item,
    ctx: ItemContext,
    locals: Locals,
    bonded_lines: Vec<(String, String)>,
}

/// Adds the mods of every equipped item, returning items with `Bonded:` lines to finalize
/// after tree allocations and all item slots have been processed.
pub(super) fn apply_items(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
) -> Vec<DeferredBondedItem> {
    let mut deferred = Vec::new();
    let Some(set) = active_item_set(doc) else {
        return deferred;
    };
    env.gear.charms_equipped = u32::try_from(
        set.slots
            .iter()
            .filter(|s| s.item_id != 0 && s.name.starts_with("Charm") && s.active)
            .count(),
    )
    .unwrap_or(0);
    for slot in set.slots.iter().filter(|s| s.item_id != 0) {
        if slot.name.starts_with("Flask")
            && let Some(raw) = doc.items.iter().find(|i| i.id == slot.item_id)
        {
            let item = read_item(raw);
            if let Some(base) = find_base(data, &item) {
                record_flask(env, &slot.name, &item, base);
            }
        }
        if !slot_in_use(&slot.name, set.use_second_weapon_set) {
            continue;
        }
        let Some(raw) = doc.items.iter().find(|i| i.id == slot.item_id) else {
            env.warnings.push(format!(
                "slot {} uses missing item {}",
                slot.name, slot.item_id
            ));
            continue;
        };
        if let Some(item) = apply_item(env, set, doc, &slot.name, raw, data) {
            deferred.push(item);
        }
    }
    deferred
}

/// Applies deferred `Bonded:` lines if `CanUseBonded` is active, then emits gear totals.
pub(super) fn finalize_bonded_items(
    env: &mut Env,
    deferred: Vec<DeferredBondedItem>,
    data: &GameDataBundle,
) {
    if deferred.is_empty() {
        return;
    }
    let can_use_bonded = env.db.flag(&["CanUseBonded"], &EvalConfig::default());
    for mut item in deferred {
        if can_use_bonded {
            for (raw_line, body) in &item.bonded_lines {
                apply_mod_body(env, &item.ctx, raw_line, body, &mut item.locals);
            }
        }
        let base = find_base(data, &item.item);
        finalize_item(env, &item.slot, &item.item, base, &item.ctx, &item.locals);
    }
}

/// Adds the mods of the jewel in a socket. Jewels have no local mods.
pub(super) fn apply_jewel(env: &mut Env, doc: &BuildDocument, item_id: u32) {
    let Some(raw) = doc.items.iter().find(|i| i.id == item_id) else {
        return;
    };
    let item = read_item(raw);
    let source = format!("Item:{}", item.name);
    if item.name.contains("Grand Spectrum") {
        env.db.add_mod(
            Mod::number("Multiplier:GrandSpectrum", ModType::Base, 1.0).with_source(&source),
        );
    }
    let socketed = socketed_effect(&item);
    for line in item
        .active_lines()
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        let text = line_text(line, socketed);
        if let Some(name) = text.trim().strip_prefix("Allocates ") {
            env.allocates.push(name.trim().to_owned());
        } else {
            env.add_line(&text, &source);
        }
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

fn opposite_ring<'a>(slot: &str, set: &ItemSet, doc: &'a BuildDocument) -> Option<&'a RawItem> {
    let other_slot = match slot {
        "Ring 1" => "Ring 2",
        "Ring 2" => "Ring 1",
        _ => return None,
    };
    let slot_entry = set
        .slots
        .iter()
        .find(|s| s.name == other_slot && s.item_id != 0)?;
    doc.items.iter().find(|i| i.id == slot_entry.item_id)
}

fn apply_item(
    env: &mut Env,
    set: &ItemSet,
    doc: &BuildDocument,
    slot: &str,
    raw: &RawItem,
    data: &GameDataBundle,
) -> Option<DeferredBondedItem> {
    let item = read_item(raw);
    let source_item = if item.name.contains("Kalandra's Touch") {
        opposite_ring(slot, set, doc)
            .map(read_item)
            .filter(|other| !other.name.contains("Kalandra's Touch"))
    } else {
        None
    };
    let mod_item = source_item.as_ref().unwrap_or(&item);
    let base = find_base(data, &item);
    let filled = mod_item
        .runes
        .iter()
        .filter(|r| !r.is_empty() && *r != "None");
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
    let mut bonded_lines = Vec::new();
    let socketed = socketed_effect(mod_item);
    for line in mod_item
        .active_lines()
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        let text = line_text(line, socketed);
        if text.trim().eq_ignore_ascii_case("Reflects opposite Ring") {
            continue;
        }
        if let Some(body) = strip_bonded(&text) {
            bonded_lines.push((text.clone(), body.to_owned()));
        } else {
            apply_line(env, &ctx, &text, &mut locals);
        }
    }
    if !bonded_lines.is_empty() {
        return Some(DeferredBondedItem {
            slot: slot.to_owned(),
            item,
            ctx,
            locals,
            bonded_lines,
        });
    }
    finalize_item(env, slot, &item, base, &ctx, &locals);
    None
}

fn finalize_item(
    env: &mut Env,
    slot: &str,
    item: &Item,
    base: Option<&BaseItemDef>,
    ctx: &ItemContext,
    locals: &Locals,
) {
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
    if let Some(base_def) = base {
        record_base_equipment(
            env,
            slot,
            &ctx.source,
            base_def,
            locals,
            item.quality.unwrap_or(0.0),
            ctx.hand_condition,
        );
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

fn is_local_item_mod(ctx: &ItemContext, m: &Mod, locals: &mut Locals, lower: &str) -> bool {
    if is_local_spirit(m) {
        match ctx.spirit_source {
            SpiritSource::Header => return true,
            SpiritSource::Base => {
                locals.add(m);
                return true;
            }
            SpiritSource::None => {}
        }
    }
    if m.name == "NoAttributeRequirements" && m.mod_type == ModType::Flag {
        locals.no_attr_reqs = true;
        return true;
    }
    if m.name == "AttributeRequirementsConverted" && m.mod_type == ModType::Flag {
        locals.attr_reqs_converted = true;
        return true;
    }
    if is_local_req(m) {
        locals.add(m);
        return true;
    }
    let local_block = m.name == "BlockChance"
        && matches!(m.mod_type, ModType::Base | ModType::Inc)
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && !lower.contains("global")
        && !lower.contains("equipped");
    if (ctx.is_armour && is_local_defence(m, lower))
        || (ctx.is_shield && local_block)
        || (ctx.is_weapon && is_local_weapon(m, lower))
    {
        locals.add(m);
        return true;
    }
    false
}

fn route_weapon_or_global(
    env: &mut Env,
    ctx: &ItemContext,
    mut m: Mod,
    locals: &mut Locals,
    lower: &str,
) {
    if is_local_item_mod(ctx, &m, locals, lower) {
        return;
    }
    if ctx.is_weapon
        && m.name == "Accuracy"
        && m.mod_type == ModType::Base
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && let Some(val) = m.value.as_number()
    {
        locals.weapon_accuracy += val;
    }
    if ctx.is_weapon
        && let Some(cond) = ctx.hand_condition
        && needs_hand_condition(&m)
    {
        m.tags.push(ModTag::condition(cond));
    }
    env.db.add_mod(m);
}

fn strip_bonded(text: &str) -> Option<&str> {
    let trimmed = text.trim();
    trimmed
        .strip_prefix("Bonded: ")
        .or_else(|| trimmed.strip_prefix("bonded: "))
}

fn apply_mod_body(
    env: &mut Env,
    ctx: &ItemContext,
    raw_line: &str,
    body: &str,
    locals: &mut Locals,
) {
    let result = parse_per_socket(body, &ctx.source, ctx.sockets)
        .unwrap_or_else(|| parse_mod_with_source(body, &ctx.source));
    if !result.is_complete() {
        env.add_parsed(&result, raw_line);
        return;
    }
    let lower = body.to_lowercase();
    for m in result.mods {
        route_weapon_or_global(env, ctx, m, locals, &lower);
    }
}

/// Reads one non-bonded line of an item. Local mods go to `locals`, others to the database.
fn apply_line(env: &mut Env, ctx: &ItemContext, text: &str, locals: &mut Locals) {
    if let Some(name) = text.trim().strip_prefix("Allocates ") {
        env.allocates.push(name.trim().to_owned());
        return;
    }
    apply_mod_body(env, ctx, text, text, locals);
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
