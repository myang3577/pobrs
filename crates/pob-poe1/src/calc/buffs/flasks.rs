//! Active flasks (`CalcSetup` flask slots and `CalcPerform` flask buffs).

use std::collections::BTreeMap;
use std::fmt::Write;

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

use super::merge_mods;
use crate::calc::gear;
use crate::calc::modlib::scale_mod_in_place;
use crate::item::{ItemRarity, ParseOptions, ParsedItem};
use crate::mod_parser::ModParser;

const FLASK_TYPE_EFFECT: [(&str, &str); 5] = [
    ("Iron Flask", "IronFlaskEffect"),
    ("Granite Flask", "GraniteFlaskEffect"),
    ("Ruby Flask", "RubyFlaskEffect"),
    ("Sapphire Flask", "SapphireFlaskEffect"),
    ("Topaz Flask", "TopazFlaskEffect"),
];

struct PendingFlask {
    base_name: String,
    name: String,
    rarity: ItemRarity,
    is_utility: bool,
    global: Vec<Mod>,
    buff_mods: Vec<Mod>,
    item_inc: f64,
}

fn mod_params_key(mods: &[Mod]) -> String {
    let mut key = String::new();
    for m in mods {
        let _ = write!(
            key,
            "{}:{:?}:{}:{}:{:?}&",
            m.name,
            m.mod_type,
            m.flags.bits(),
            m.keyword_flags.bits(),
            m.tags
        );
    }
    key
}

fn scale_mods(mods: Vec<Mod>, scale: f64) -> Vec<Mod> {
    mods.into_iter()
        .map(|mut m| {
            scale_mod_in_place(&mut m, scale);
            m
        })
        .collect()
}

fn collect_active_flask(
    db: &mut ModDB<'_>,
    raw: &pob_core::build_xml::RawItem,
    active: bool,
    data: &GameDataBundle,
    options: &ParseOptions,
    parser: &mut ModParser,
) -> Option<PendingFlask> {
    let parsed = ParsedItem::from_raw_item(raw, options);
    let base_name = parsed.base_name.clone().unwrap_or_default();
    let base = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    let clean_base = base_name.replace(' ', "");
    if !clean_base.is_empty() {
        db.state.set_condition(&format!("Have{clean_base}"), true);
    }
    let source = format!("Flask:{}", parsed.name);
    let mods = gear::item_mods_for(&parsed, parser, &source);
    if let Some(flask) = base.and_then(|def| def.flask.as_ref())
        && flask.life > 0.0
    {
        record_life_flask_stats(db, flask, f64::from(parsed.quality.unwrap_or(0)), &mods);
    }
    if !active {
        return None;
    }
    if !clean_base.is_empty() {
        db.state.set_condition(&format!("Using{clean_base}"), true);
    }
    let flask_def = base.and_then(|def| def.flask.as_ref());
    let is_life = flask_def.is_some_and(|f| f.life > 0.0);
    let is_mana = flask_def.is_some_and(|f| f.mana > 0.0);
    if is_life {
        db.state.set_condition("UsingLifeFlask", true);
    }
    if is_mana {
        db.state.set_condition("UsingManaFlask", true);
    }
    if base_name == "Silver Flask" {
        db.state.set_condition("Onslaught", true);
    }
    let (local, global) = mods.into_iter().partition::<Vec<Mod>, _>(|m| {
        matches!(m.name.as_str(), "FlaskEffect" | "LocalEffect") && m.tags.is_empty()
    });
    let item_inc: f64 = local
        .iter()
        .filter(|m| m.mod_type == ModType::Inc)
        .filter_map(|m| m.value.as_number())
        .sum();
    let buff = flask_def.map_or(&[][..], |flask| flask.buff.as_slice());
    let buff_mods: Vec<Mod> = buff
        .iter()
        .flat_map(|line| parser.parse(line).with_source(&source).mods)
        .collect();
    Some(PendingFlask {
        base_name,
        name: parsed.name,
        rarity: parsed.rarity,
        is_utility: !is_life && !is_mana,
        global,
        buff_mods,
        item_inc,
    })
}

fn flask_effect_inc(
    db: &ModDB<'_>,
    flask: &PendingFlask,
    player_cfg: &EvalConfig,
    player_inc: f64,
    magic_utility_inc: f64,
) -> f64 {
    let mut inc = player_inc + flask.item_inc;
    if let Some((_, stat)) = FLASK_TYPE_EFFECT
        .iter()
        .find(|(name, _)| *name == flask.base_name)
    {
        inc += db.sum(ModType::Inc, &[stat], player_cfg);
    }
    if flask.rarity == ItemRarity::Magic && flask.is_utility {
        inc += magic_utility_inc;
    }
    inc
}

fn merge_flask(
    db: &mut ModDB<'_>,
    flask: PendingFlask,
    inc: f64,
    merged: &mut BTreeMap<String, Vec<Mod>>,
) {
    let scale = (1.0 + inc / 100.0).max(0.0);
    if flask.base_name == "Silver Flask" {
        let current = db
            .state
            .stats
            .get("SilverFlaskEffectInc")
            .copied()
            .unwrap_or(f64::NEG_INFINITY);
        if inc > current {
            db.state.set_stat("SilverFlaskEffectInc", inc);
        }
    }
    if !flask.buff_mods.is_empty() {
        merge_mods(
            merged,
            format!("buff:{}", flask.base_name),
            scale_mods(flask.buff_mods, scale),
        );
    }
    if !flask.global.is_empty() {
        let item_key = if flask.rarity.is_unique() {
            format!("item:{}", flask.name)
        } else {
            format!("item:{}", mod_params_key(&flask.global))
        };
        merge_mods(merged, item_key, scale_mods(flask.global, scale));
    }
}

/// Adds the buffs and modifiers of active flasks and the `Have<Flask>` / `Using<Flask>`
/// conditions, scaling both base buffs and flask item modifiers by `FlaskEffect` and deduplicating
/// duplicate active flasks.
pub(in crate::calc) fn apply(
    db: &mut ModDB<'_>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    options: &ParseOptions,
    parser: &mut ModParser,
) {
    let pending: Vec<PendingFlask> = gear::flasks(doc)
        .into_iter()
        .filter_map(|(raw, active)| collect_active_flask(db, raw, active, data, options, parser))
        .collect();
    if !pending.is_empty() {
        db.state
            .conditions
            .entry("UsingFlask".to_owned())
            .or_insert(true);
    }
    let player_cfg = EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    };
    let player_inc = db.sum(ModType::Inc, &["FlaskEffect"], &player_cfg);
    let magic_utility_inc = db.sum(ModType::Inc, &["MagicUtilityFlaskEffect"], &player_cfg);
    let mut merged: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for flask in pending {
        let inc = flask_effect_inc(db, &flask, &player_cfg, player_inc, magic_utility_inc);
        merge_flask(db, flask, inc, &mut merged);
    }
    for mods in merged.into_values() {
        for m in mods {
            db.add_mod(m);
        }
    }
}

fn record_life_flask_stats(
    db: &mut ModDB<'_>,
    flask: &pob_data_gen::game_data::FlaskStats,
    quality: f64,
    mods: &[Mod],
) {
    let rec_inc: f64 = mods
        .iter()
        .filter(|m| m.name == "FlaskRecovery" && m.mod_type == ModType::Inc && m.tags.is_empty())
        .filter_map(|m| m.value.as_number())
        .sum();
    let charges_add: f64 = mods
        .iter()
        .filter(|m| m.name == "FlaskCharges" && m.mod_type == ModType::Base && m.tags.is_empty())
        .filter_map(|m| m.value.as_number())
        .sum();
    let life_total = flask.life * (1.0 + quality / 100.0) * (1.0 + rec_inc / 100.0);
    let charges_max = flask.charges_max + charges_add;
    let prev_rec = db
        .state
        .multipliers
        .get("LifeFlaskRecovery")
        .copied()
        .unwrap_or(0.0);
    db.state
        .set_multiplier("LifeFlaskRecovery", prev_rec.max(life_total));
    let prev_ch = db
        .state
        .multipliers
        .get("LifeFlaskCharges")
        .copied()
        .unwrap_or(0.0);
    db.state
        .set_multiplier("LifeFlaskCharges", prev_ch.max(charges_max));
}
