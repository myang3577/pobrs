//! Equipped items (`CalcSetup.lua` item loop and `Item.lua` `BuildModList` upstream).

mod base;
mod bonus_effect;
mod breakdown;
mod card;
mod consumables;
mod gear;
mod item_counts;
mod lines;
mod local_mods;
mod resist_modifiers;
mod runes;
mod slot_tags;
mod slots;
mod worn;

pub use base::find_base;
pub(crate) use base::is_base_skill_implicit;
pub(super) use bonus_effect::apply as apply_bonus_effects;
pub(super) use breakdown::{breakdown_item_source, colored_item_name};
pub use card::{build_planner_item_text, item_card};
pub(super) use consumables::{ActiveConsumable, ConsumableKind, ConsumableRarity};
use consumables::{record_active_consumable, record_flask};
pub(super) use gear::{FlaskInputs, Gear, SlotDefence, WEAPON_DAMAGE, Weapon};
use gear::{Locals, record_base_equipment};
use local_mods::{is_local_item_mod, needs_hand_condition};
use pob_core::build_xml::{BuildDocument, ItemSet, RawItem};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};
use runes::RuneScaling;
pub use runes::{character as character_runes, compatible_runes, resolved_runes, rune_influences};
pub use slots::{
    SlotUnlocks, base_weapon_slot_name, equipment_off_hand_compatible, equipment_slot_available,
    jewel_socket_accepts, jewel_socket_count, weapon_set_slot_name, weapon_slot_in_use,
    weapon_slot_set,
};
use slots::{disabled_slots, item_slot};
pub(super) use slots::{
    hands_empty, item_socketed_jewel, record_slot_flags, slot_in_use, valid_slot,
};
use std::collections::BTreeMap;
pub(super) use worn::worn_items;

use self::lines::parse_per_socket;
use super::setup::{Env, active_item_set};
use super::tree::RadiusLine;
use crate::item::{Item, LineFlag, ModLine};
use crate::mod_parser::parse_mod_with_source;

/// Line of an item whose idols do not need `CanUseBonded`.
const BONDED_IDOLS: &str =
    "Idols socketed in this item gain the benefits of their Bonded modifiers";

/// An equipped item whose `Bonded:` lines and gear totals await `CanUseBonded` resolution.
pub(super) struct DeferredBondedItem {
    slot: String,
    item: Item,
    ctx: ItemContext,
    locals: Locals,
    bonded_lines: Vec<(String, String, f64)>,
}

fn record_consumable_slot(
    env: &mut Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    slot_name: &str,
    item_id: u32,
    active: bool,
) {
    let is_flask = slot_name.starts_with("Flask");
    let is_charm = slot_name.starts_with("Charm");
    if !is_flask && !is_charm {
        return;
    }
    let Some(raw) = doc.items.iter().find(|i| i.id == item_id) else {
        return;
    };
    let item = read_item(raw, data);
    let Some(base) = find_base(data, &item) else {
        return;
    };
    if is_flask {
        record_flask(env, slot_name, &item, base);
    }
    if active {
        record_active_consumable(env, slot_name, &item, base, is_charm);
    }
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
    // At this point, all modifiers come from passive skills and custom modifiers. Only they can
    // give extra ring, weapon set, or Prospero's Coin slots and change the bonuses from a focus.
    env.gear.focus_bonus = bonus_effect::increased(env, "Focus");
    let unlocks = SlotUnlocks {
        third_ring: env.has_flag("AdditionalRingSlot"),
        third_weapon_set: set.weapon_set == 3 || env.has_flag("AdditionalWeaponSet"),
        prosperos_coins: env.has_flag("EnableProsperosCoins"),
    };
    let disabled = disabled_slots(env, doc, set, data);
    runes::character::apply(env, set, data);
    for slot in set.slots.iter().filter(|s| s.item_id != 0) {
        if !equipment_slot_available(&slot.name, unlocks)
            || disabled.contains(item_slot(&slot.name))
        {
            continue;
        }
        record_consumable_slot(env, doc, data, &slot.name, slot.item_id, slot.active);
        if let Some(jewel) = item_socketed_jewel(doc, set, slot, env.weapon_set) {
            apply_jewel(env, doc, data, jewel);
        }
        if !slot_in_use(&slot.name, env.weapon_set)
            || !valid_slot(doc, set, slot, data, |name| env.has_flag(name))
        {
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
    env.calc_warnings.augment_limit = item_counts::augment_limits(&env.gear.augments, &data.runes);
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
    let tree_cfg = EvalConfig {
        source: Some("Tree".to_owned()),
        ..EvalConfig::default()
    };
    let can_use_bonded = env.db.flag(&["CanUseBonded"], &tree_cfg);
    for mut item in deferred {
        if can_use_bonded {
            for (raw_line, body, scale) in &item.bonded_lines {
                apply_mod_body(env, &item.ctx, raw_line, body, &mut item.locals, *scale);
            }
        }
        let base = find_base(data, &item.item);
        finalize_item(env, &item.slot, &item.item, base, &item.ctx, &item.locals);
    }
}

/// Adds the mods of the jewel in a socket. Jewels have no local mods.
pub(super) fn apply_jewel(env: &mut Env, doc: &BuildDocument, data: &GameDataBundle, item_id: u32) {
    let Some(raw) = doc.items.iter().find(|i| i.id == item_id) else {
        return;
    };
    let item = read_item(raw, data);
    let source = format!("Item:{}", item.name);
    if item.name.contains("Grand Spectrum") {
        let spectrum_mod =
            Mod::number("Multiplier:GrandSpectrum", ModType::Base, 1.0).with_source(&source);
        env.db.add_mod(spectrum_mod);
        let mod_entry = BTreeMap::from([
            (
                "name".to_owned(),
                ModValue::Text("Multiplier:GrandSpectrum".to_owned()),
            ),
            ("type".to_owned(), ModValue::Text("BASE".to_owned())),
            ("value".to_owned(), ModValue::Number(1.0)),
            ("source".to_owned(), ModValue::Text(source.clone())),
        ]);
        let list_entry = BTreeMap::from([("mod".to_owned(), ModValue::ListEntry(mod_entry))]);
        env.db.add_mod(
            Mod::new(
                "MinionModifier",
                ModType::List,
                ModValue::ListEntry(list_entry),
            )
            .with_source(&source),
        );
    }
    for text in enabled_lines(raw, data) {
        if let Some(name) = allocated_name(&text) {
            env.allocates.push(name.to_owned());
        } else if RadiusLine::parse(&text).is_none() {
            // Radius lines act on the nodes in the radius, see `calc::tree`.
            env.add_line(&text, &source);
        }
    }
}

/// Name of the notable or keystone that an `Allocates <name>` line allocates.
pub(super) fn allocated_name(text: &str) -> Option<&str> {
    text.trim().strip_prefix("Allocates ").map(str::trim)
}

/// Enabled modifier lines of an item. Catalysts, magnitudes, and runes do not scale their values.
pub(super) fn unscaled_lines(raw: &RawItem) -> Vec<String> {
    Item::from_raw_item(raw, None)
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
        .map(ModLine::text)
        .collect()
}

/// Enabled modifier lines of an item, with rune scaling applied. Rune lines stay as the item
/// lists them.
pub(super) fn enabled_lines(raw: &RawItem, data: &GameDataBundle) -> Vec<String> {
    let item = read_item(raw, data);
    let scaling = RuneScaling::new(&item, None);
    scaling
        .lines(&item)
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
        .map(|line| scaling.line_text(line))
        .collect()
}

/// Label of the `Radius:` line of a jewel, such as `Very Large`.
pub(super) fn jewel_radius_label(raw: &RawItem) -> Option<String> {
    raw.text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Radius:"))
        .map(|label| label.trim().to_owned())
}

fn read_item(raw: &RawItem, data: &GameDataBundle) -> Item {
    let mut item = Item::from_raw_item(raw, Some(data));
    item.resolve_values(&data.mod_scalability);
    item
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpiritSource {
    None,
    Header,
    Base,
}

/// What an item is held as, for weapon-local mods.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Weapon,
    Other,
}

/// Facts about one item that decide where its modifier lines go.
struct ItemContext {
    source: String,
    slot: String,
    sockets: u32,
    is_armour: bool,
    is_shield: bool,
    held: Held,
    spirit_source: SpiritSource,
    hand_condition: Option<&'static str>,
    /// Name of the `EffectOfBonusesFrom<name>` modifier that changes the bonuses of the item.
    bonus: Option<&'static str>,
    /// The minions get the bonuses of the item instead of the player.
    for_minions: bool,
}

impl ItemContext {
    fn is_weapon(&self) -> bool {
        self.held == Held::Weapon
    }
}

fn hand_condition_for_slot(slot: &str) -> Option<&'static str> {
    match base_weapon_slot_name(slot) {
        "Weapon 1" => Some("MainHandAttack"),
        "Weapon 2" => Some("OffHandAttack"),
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
    let item = read_item(raw, data);
    let mirrored = opposite_ring(slot, set, doc)
        .filter(|_| item.name.contains("Kalandra's Touch"))
        .map(|raw| read_item(raw, data))
        .filter(|other| !other.name.contains("Kalandra's Touch"));
    apply_read_item(env, slot, item, mirrored.as_ref(), data)
}

/// Adds the mods of one item. `source_item` is the ring whose mods Kalandra's Touch reflects.
fn apply_read_item(
    env: &mut Env,
    slot: &str,
    item: Item,
    source_item: Option<&Item>,
    data: &GameDataBundle,
) -> Option<DeferredBondedItem> {
    resist_modifiers::count_item(env, &item);
    let is_kalandra = item.name.contains("Kalandra's Touch");
    let base = find_base(data, &item);
    let plain_slot = base_weapon_slot_name(slot);
    item_counts::count_item(env, &item, base, plain_slot);
    item_counts::count_augments(env, &item, plain_slot, &data.runes);
    env.gear.off_hand_item |= slot.starts_with("Weapon 2");
    let filled_source = source_item.unwrap_or(&item);
    let filled = filled_source
        .runes
        .iter()
        .filter(|r| !r.is_empty() && *r != "None");
    let spirit_source = if base.and_then(|b| b.spirit).is_some() {
        SpiritSource::Base
    } else if item.spirit.is_some() {
        SpiritSource::Header
    } else {
        SpiritSource::None
    };
    let ctx = ItemContext {
        source: format!("Item:{}", item.name),
        slot: plain_slot.to_owned(),
        sockets: u32::try_from(filled.count()).unwrap_or(0),
        is_armour: base.is_some_and(|b| b.armour.is_some()),
        is_shield: base
            .and_then(|b| b.armour.as_ref())
            .is_some_and(|a| a.block_chance > 0.0),
        held: if base.is_some_and(|b| b.weapon.is_some()) {
            Held::Weapon
        } else {
            Held::Other
        },
        spirit_source,
        hand_condition: hand_condition_for_slot(slot),
        bonus: base.and_then(|b| bonus_effect::bonus_name(slot, &b.item_type)),
        for_minions: slot == "Amulet" && env.applied_keystones.contains("Necromantic Talisman"),
    };
    let mut locals = Locals::of_item(&item.name);
    let mut bonded_lines = Vec::new();
    if is_kalandra {
        if let Some(other) = source_item {
            let other_base = find_base(data, other).map(|b| (b, data));
            apply_item_lines(env, &ctx, other_base, other, &mut locals, &mut bonded_lines);
        }
    } else {
        let item_base = base.map(|b| (b, data));
        apply_item_lines(env, &ctx, item_base, &item, &mut locals, &mut bonded_lines);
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

fn apply_item_lines(
    env: &mut Env,
    ctx: &ItemContext,
    base_data: Option<(&BaseItemDef, &GameDataBundle)>,
    source_item: &Item,
    locals: &mut Locals,
    bonded_lines: &mut Vec<(String, String, f64)>,
) {
    let scaling = RuneScaling::new(source_item, base_data);
    let mut lines = scaling.lines(source_item);
    lines.retain(|line| !line.has(LineFlag::Disabled));
    let idols_are_bonded = lines
        .iter()
        .any(|line| line.line.trim().eq_ignore_ascii_case(BONDED_IDOLS));
    for line in lines {
        let text = scaling.line_text(line);
        if text.trim().eq_ignore_ascii_case("Reflects opposite Ring") {
            continue;
        }
        let is_idol = line.augment_kind.as_deref() == Some("Idol");
        if let Some(body) = strip_bonded(&text) {
            if idols_are_bonded && is_idol {
                apply_line(env, ctx, body, locals, scaling.mod_scale(line));
                continue;
            }
            bonded_lines.push((text.clone(), body.to_owned(), scaling.mod_scale(line)));
        } else {
            apply_line(env, ctx, &text, locals, scaling.mod_scale(line));
        }
    }
}

fn finalize_item(
    env: &mut Env,
    slot: &str,
    item: &Item,
    base: Option<&BaseItemDef>,
    ctx: &ItemContext,
    locals: &Locals,
) {
    let spirit_value = base.and_then(|b| b.spirit).map_or(item.spirit, |bs| {
        let base_spirit = bs + locals.get("Spirit", ModType::Base);
        let inc = locals.get("Spirit", ModType::Inc);
        Some((base_spirit * (1.0 + inc / 100.0)).round())
    });
    // Only allocated passives can forbid the Spirit of items (`CalcSetup.lua:1749`).
    let spirit_value = spirit_value.filter(|_| !env.tree_flag("CannotGainSpiritFromEquipment"));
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
            item,
            ctx.hand_condition,
        );
    }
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
    if ctx.is_weapon()
        && m.name == "Accuracy"
        && m.mod_type == ModType::Base
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && m.tags.is_empty()
        && let Some(val) = m.value.as_number()
    {
        locals.weapon_accuracy += val;
    }
    if ctx.is_weapon()
        && let Some(cond) = ctx.hand_condition
        && needs_hand_condition(&m)
    {
        m.tags.push(ModTag::condition(cond));
    }
    if let Some(name) = ctx.bonus {
        env.gear.bonus_mods.entry(name).or_default().push(m.clone());
    }
    if ctx.for_minions {
        env.talisman_mods.push(m);
    } else {
        env.db.add_mod(m);
    }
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
    scale: f64,
) {
    let result = parse_per_socket(body, &ctx.source, ctx.sockets)
        .unwrap_or_else(|| parse_mod_with_source(body, &ctx.source));
    if !result.is_complete() {
        env.add_parsed(&result, raw_line);
        return;
    }
    let lower = body.to_lowercase();
    for m in result.mods {
        let Some(m) = slot_tags::resolve(m, &ctx.slot) else {
            continue;
        };
        // Upstream keeps the original modifier and adds a second one scaled by the effect
        // (`Item.lua:2831`). `PercentStat` rounds each of them up separately.
        let mut extra = m.clone();
        if let ModValue::Number(value) = &mut extra.value
            && scale.abs() > f64::EPSILON
        {
            *value = ((*value * scale * 100.0 + 0.5).floor() / 100.0).trunc();
            route_weapon_or_global(env, ctx, extra, locals, &lower);
        }
        route_weapon_or_global(env, ctx, m, locals, &lower);
    }
}

/// Reads one non-bonded line of an item. Local mods go to `locals`, others to the database.
fn apply_line(env: &mut Env, ctx: &ItemContext, text: &str, locals: &mut Locals, scale: f64) {
    if let Some(name) = allocated_name(text) {
        env.allocates.push(name.to_owned());
        return;
    }
    apply_mod_body(env, ctx, text, text, locals, scale);
}
