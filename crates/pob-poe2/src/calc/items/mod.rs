//! Equipped items (`CalcSetup.lua` item loop and `Item.lua` `BuildModList` upstream).

mod breakdown;
mod consumables;
mod gear;
mod lines;
mod local_mods;
mod rune_infer;
mod runes;

pub(super) use breakdown::breakdown_item_source;
pub(super) use consumables::{ActiveConsumable, ConsumableKind, ConsumableRarity};
use consumables::{record_active_consumable, record_flask};
pub(super) use gear::{FlaskInputs, Gear, SlotDefence, WEAPON_DAMAGE, Weapon};
use gear::{Locals, record_base_equipment};
use local_mods::{is_local_item_mod, needs_hand_condition};
use pob_core::build_xml::{BuildDocument, ItemSet, RawItem, SlotAssignment};
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};
use runes::RuneScaling;
pub use runes::{compatible_runes, resolved_runes};
use std::collections::BTreeMap;

use self::lines::parse_per_socket;
use super::setup::{Env, active_item_set};
use super::tree::RadiusLine;
use crate::item::{Item, LineFlag};
use crate::mod_parser::parse_mod_with_source;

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
    let item = read_item(raw);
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
    for slot in set.slots.iter().filter(|s| s.item_id != 0) {
        record_consumable_slot(env, doc, data, &slot.name, slot.item_id, slot.active);
        apply_item_socketed_jewel(env, doc, set, slot);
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

/// Applies the jewel of a `<slot> Jewel Socket <n>` slot if the item in the parent slot has at
/// least `n` jewel sockets (`CalcSetup.lua:1445-1453`). Jewels in the sockets of an item of the
/// inactive weapon set do not apply (`ItemsTab.lua:219-223`, `CalcSetup.lua:1255`).
fn apply_item_socketed_jewel(
    env: &mut Env,
    doc: &BuildDocument,
    set: &ItemSet,
    slot: &SlotAssignment,
) {
    let Some((parent, number)) = slot.name.split_once(" Jewel Socket ") else {
        return;
    };
    let Ok(number) = number.parse::<u32>() else {
        return;
    };
    if !slot_in_use(parent, set.use_second_weapon_set) {
        return;
    }
    let parent_sockets = set
        .slots
        .iter()
        .find(|s| s.name == parent)
        .and_then(|s| doc.items.iter().find(|i| i.id == s.item_id))
        .map_or(0, |raw| read_item(raw).jewel_sockets);
    if number <= parent_sockets {
        apply_jewel(env, doc, slot.item_id);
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
    for text in enabled_lines(raw) {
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

/// Enabled modifier lines of an item, with rune scaling applied. Rune lines stay as the item
/// lists them.
pub(super) fn enabled_lines(raw: &RawItem) -> Vec<String> {
    let item = read_item(raw);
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

fn read_item(raw: &RawItem) -> Item {
    Item::from_raw_item(raw)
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

/// What an item is held as, for weapon-local mods and the quiver bonus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Weapon,
    /// A quiver in the `Weapon 2` slot (`EffectOfBonusesFromQuiver`).
    Quiver,
    Other,
}

/// Facts about one item that decide where its modifier lines go.
struct ItemContext {
    source: String,
    sockets: u32,
    is_armour: bool,
    is_shield: bool,
    held: Held,
    spirit_source: SpiritSource,
    hand_condition: Option<&'static str>,
}

impl ItemContext {
    fn is_weapon(&self) -> bool {
        self.held == Held::Weapon
    }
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
    let is_kalandra = item.name.contains("Kalandra's Touch");
    let source_item = if is_kalandra {
        opposite_ring(slot, set, doc)
            .map(read_item)
            .filter(|other| !other.name.contains("Kalandra's Touch"))
    } else {
        None
    };
    let base = find_base(data, &item);
    let filled_source = source_item.as_ref().unwrap_or(&item);
    let filled = filled_source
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
        held: if base.is_some_and(|b| b.weapon.is_some()) {
            Held::Weapon
        } else if matches!(slot, "Weapon 2" | "Weapon 2 Swap")
            && base.is_some_and(|b| b.item_type == "Quiver")
        {
            Held::Quiver
        } else {
            Held::Other
        },
        spirit_source,
        hand_condition: hand_condition_for_slot(slot),
    };
    let mut locals = Locals::default();
    let mut bonded_lines = Vec::new();
    if is_kalandra {
        if let Some(other) = &source_item {
            let other_base = find_base(data, other).map(|b| (b, data));
            apply_item_lines(env, &ctx, other_base, other, &mut locals, &mut bonded_lines);
        }
        apply_extra_skill_only(env, &ctx, base.map(|b| (b, data)), &item);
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
    for line in scaling
        .lines(source_item)
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        let text = scaling.line_text(line);
        if text.trim().eq_ignore_ascii_case("Reflects opposite Ring") {
            continue;
        }
        if let Some(body) = strip_bonded(&text) {
            bonded_lines.push((text.clone(), body.to_owned(), scaling.mod_scale(line)));
        } else {
            apply_line(env, ctx, &text, locals, scaling.mod_scale(line));
        }
    }
}

fn apply_extra_skill_only(
    env: &mut Env,
    ctx: &ItemContext,
    base_data: Option<(&BaseItemDef, &GameDataBundle)>,
    item: &Item,
) {
    let scaling = RuneScaling::new(item, base_data);
    for line in scaling
        .lines(item)
        .into_iter()
        .filter(|l| !l.has(LineFlag::Disabled))
    {
        let text = scaling.line_text(line);
        let parsed = parse_mod_with_source(&text, &ctx.source);
        if parsed.is_complete() {
            for m in parsed.mods {
                if m.name == "ExtraSkill" {
                    env.db.add_mod(m);
                }
            }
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
    if ctx.held == Held::Quiver {
        env.gear.quiver_mods.push(m.clone());
    }
    env.db.add_mod(m);
}

/// Adds the quiver modifiers again, scaled by `EffectOfBonusesFromQuiver`.
pub(super) fn apply_quiver_bonus(env: &mut Env) {
    let effect = env.db.sum(
        ModType::Inc,
        &["EffectOfBonusesFromQuiver"],
        &EvalConfig::default(),
    );
    if effect != 0.0 {
        let mods = std::mem::take(&mut env.gear.quiver_mods);
        env.db.scale_add_list(&mods, effect / 100.0);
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
