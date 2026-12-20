//! Active flasks (`CalcSetup` flask slots and `CalcPerform` flask buffs).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use pob_core::CalcMode;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::GameDataBundle;

mod card;
mod effective;
mod life_flask;
mod recovery;
mod tincture;

pub(in crate::calc) use self::card::{consumable_data, usage_lines};
pub(in crate::calc) use self::effective::ConsumableEffects;
use self::recovery::{FlaskRecovery, flask_recovery};
use self::tincture::PendingTinctures;
use super::merge_mods;
use crate::calc::gear;
use crate::calc::modlib::scale_mod_with;
use crate::item::{ItemBases, ItemRarity, ParsedItem};
use crate::mod_parser::parse_stat_lines;

const FLASK_TYPE_EFFECT: [(&str, &str); 5] = [
    ("Iron Flask", "IronFlaskEffect"),
    ("Granite Flask", "GraniteFlaskEffect"),
    ("Ruby Flask", "RubyFlaskEffect"),
    ("Sapphire Flask", "SapphireFlaskEffect"),
    ("Topaz Flask", "TopazFlaskEffect"),
];

/// Active life or mana flask data kept for the post-buff recovery pass (`CalcPerform.lua:3219`).
pub(in crate::calc) struct ActiveFlaskRecovery {
    name: String,
    base_name: String,
    kind: FlaskKind,
    item_inc: f64,
    recovery: FlaskRecovery,
}

/// Pre-condition flask charge generation snapshot (`CalcPerform.lua:1653-1674`).
#[derive(Clone, Copy, Default)]
pub(in crate::calc) struct FlaskChargeGen {
    pub(in crate::calc) total: f64,
    pub(in crate::calc) life: f64,
    pub(in crate::calc) mana: f64,
    pub(in crate::calc) utility: f64,
    /// Chance to gain a charge on a critical strike. Upstream reads it before flask buffs apply.
    pub(in crate::calc) on_crit_chance: f64,
}

/// Pre-buff flask globals, active recovery flasks, and active tinctures
/// (`CalcPerform.lua:1642, 1650-1651, 1653-1674, 1910-1912, 3219`).
#[derive(Default)]
pub(in crate::calc) struct PendingFlaskRecoveries {
    player_inc: f64,
    duration_inc: f64,
    total_rate_inc: f64,
    pub(in crate::calc) charge_gen: FlaskChargeGen,
    flasks: Vec<ActiveFlaskRecovery>,
    tinctures: PendingTinctures,
    /// Modifiers that the flasks give to a minion, and the conditions of their use.
    pub(in crate::calc) minion_mods: Vec<Mod>,
    pub(in crate::calc) minion_conditions: Vec<String>,
}

impl PendingFlaskRecoveries {
    /// Increased effect of tinctures, without the conditions of the active flasks.
    pub(in crate::calc) fn tincture_effect(&self) -> f64 {
        self.tinctures.effect_inc
    }

    /// Highest number of active tinctures.
    pub(in crate::calc) const fn tincture_limit(&self) -> f64 {
        self.tinctures.limit
    }
}

struct PendingFlask {
    base_name: String,
    clean_base: String,
    name: String,
    rarity: ItemRarity,
    kind: FlaskKind,
    xml_active: bool,
    global: Vec<Mod>,
    buff_mods: Vec<Mod>,
    item_inc: f64,
    quality: f64,
    recovery: FlaskRecovery,
}

/// Tinctures share the flask slots but are not flasks (`item.type == "Tincture"`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum FlaskKind {
    Life,
    Mana,
    /// Recovers both life and mana.
    Hybrid,
    Tincture,
    Utility,
}

impl PendingFlask {
    fn is_utility(&self) -> bool {
        self.kind == FlaskKind::Utility
    }

    fn is_life(&self) -> bool {
        matches!(self.kind, FlaskKind::Life | FlaskKind::Hybrid)
    }

    fn is_mana(&self) -> bool {
        matches!(self.kind, FlaskKind::Mana | FlaskKind::Hybrid)
    }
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

/// Scales with the high-precision places of `db` (`ModStore:ScaleAddMod`).
fn scale_mods(mods: Vec<Mod>, scale: f64, db: &ModDB<'_>) -> Vec<Mod> {
    mods.into_iter()
        .map(|mut m| {
            scale_mod_with(&mut m, scale, &db.state);
            m
        })
        .collect()
}

/// Plain modifiers that only change the flask item itself (`Item.lua:2452-2490`).
fn is_flask_local(m: &Mod) -> bool {
    const LOCAL: [(&str, ModType); 10] = [
        ("Duration", ModType::Inc),
        ("Duration", ModType::More),
        ("FlaskInstantRecovery", ModType::Base),
        ("FlaskLowLifeInstantRecovery", ModType::Base),
        ("FlaskRecovery", ModType::Inc),
        ("FlaskRecoveryRate", ModType::Inc),
        ("FlaskAdditionalLifeRecovery", ModType::Base),
        ("FlaskCharges", ModType::Base),
        ("FlaskChargesUsed", ModType::Inc),
        ("FlaskChargeRecovery", ModType::Inc),
    ];
    is_local_mod(m, &LOCAL)
}

fn is_local_mod(m: &Mod, stats: &[(&str, ModType)]) -> bool {
    m.tags.is_empty()
        && m.flags.is_empty()
        && m.keyword_flags.is_empty()
        && stats.contains(&(m.name.as_str(), m.mod_type))
}

/// Source of the modifiers of a flask or a tincture.
pub(in crate::calc) fn mod_source(parsed: &ParsedItem, is_tincture: bool) -> String {
    let kind = if is_tincture { "Tincture" } else { "Flask" };
    format!("{kind}:{}", parsed.name)
}

fn collect_flask(
    db: &mut ModDB<'_>,
    raw: &pob_core::build_xml::RawItem,
    active: bool,
    data: &GameDataBundle,
    options: &ItemBases,
) -> PendingFlask {
    let parsed = ParsedItem::from_raw_item(raw, options);
    let base_name = parsed.base_name.clone().unwrap_or_default();
    let base = parsed
        .base_name
        .as_deref()
        .and_then(|name| data.base_by_name(name));
    let clean_base = base_name.replace(' ', "");
    let flask_def = base.and_then(|def| def.flask.as_ref());
    let kind = match (
        flask_def.is_some_and(|f| f.life > 0.0),
        flask_def.is_some_and(|f| f.mana > 0.0),
    ) {
        (true, true) => FlaskKind::Hybrid,
        (true, false) => FlaskKind::Life,
        (false, true) => FlaskKind::Mana,
        (false, false) if base.is_some_and(|def| def.tincture.is_some()) => FlaskKind::Tincture,
        (false, false) => FlaskKind::Utility,
    };
    if kind != FlaskKind::Tincture && !clean_base.is_empty() {
        db.state.set_condition(&format!("Have{clean_base}"), true);
    }
    let source = mod_source(&parsed, kind == FlaskKind::Tincture);
    let quality = f64::from(parsed.quality.unwrap_or(0));
    let mods = gear::item_mods_for(&parsed, &source);
    if let Some(flask) = flask_def
        && kind == FlaskKind::Life
    {
        life_flask::record(db, flask, quality, &mods);
    }
    let recovery = flask_def.map_or_else(FlaskRecovery::default, |flask| {
        flask_recovery(flask, quality, &mods)
    });
    let effect_name = if kind == FlaskKind::Tincture {
        "TinctureEffect"
    } else {
        "FlaskEffect"
    };
    let (local, global) = mods.into_iter().partition::<Vec<Mod>, _>(|m| {
        (m.name == effect_name || m.name == "LocalEffect")
            && m.mod_type == ModType::Inc
            && m.flags.is_empty()
            && m.keyword_flags.is_empty()
            && m.tags.is_empty()
    });
    // `calcLocal` removes the modifiers it reads from the flask/tincture item (`Item.lua:2227`).
    let global: Vec<Mod> = global
        .into_iter()
        .filter(|m| {
            if kind == FlaskKind::Tincture {
                !tincture::is_tincture_local(m)
            } else {
                !is_flask_local(m)
            }
        })
        .collect();
    let item_inc: f64 = local
        .iter()
        .filter(|m| m.mod_type == ModType::Inc)
        .filter_map(|m| m.value.as_number())
        .sum();
    let buff: Vec<&str> = flask_def
        .map_or(&[][..], |flask| flask.buff.as_slice())
        .iter()
        .map(String::as_str)
        .collect();
    let buff_mods = parse_stat_lines(&buff, &source);
    PendingFlask {
        base_name,
        clean_base,
        name: parsed.name,
        rarity: parsed.rarity,
        kind,
        xml_active: active,
        global,
        buff_mods,
        item_inc,
        quality,
        recovery,
    }
}

fn flask_type_effect(db: &ModDB<'_>, base_name: &str, player_cfg: &EvalConfig) -> f64 {
    FLASK_TYPE_EFFECT
        .iter()
        .find(|(name, _)| *name == base_name)
        .map_or(0.0, |(_, stat)| db.sum(ModType::Inc, &[stat], player_cfg))
}

fn flask_effect_inc(
    db: &ModDB<'_>,
    flask: &PendingFlask,
    player_cfg: &EvalConfig,
    player_inc: f64,
    magic_utility_inc: f64,
) -> f64 {
    let mut inc = player_inc + flask.item_inc + flask_type_effect(db, &flask.base_name, player_cfg);
    if flask.rarity == ItemRarity::Magic && flask.is_utility() {
        inc += magic_utility_inc;
    }
    inc
}

/// Keeps the largest effect of the Silver Flasks, which scales Onslaught.
fn record_silver_flask(db: &mut ModDB<'_>, flask: &PendingFlask, inc: f64) {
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
}

fn merge_flask(
    db: &ModDB<'_>,
    flask: &PendingFlask,
    inc: f64,
    merged: &mut BTreeMap<String, Vec<Mod>>,
) {
    let scale = (1.0 + inc / 100.0).max(0.0);
    if !flask.buff_mods.is_empty() {
        merge_mods(
            merged,
            format!("buff:{}", flask.base_name),
            scale_mods(flask.buff_mods.clone(), scale, db),
        );
    }
    if !flask.global.is_empty() {
        let item_key = if flask.rarity.is_unique() {
            format!("item:{}", flask.name)
        } else {
            format!("item:{}", mod_params_key(&flask.global))
        };
        merge_mods(
            merged,
            item_key,
            scale_mods(flask.global.clone(), scale, db),
        );
    }
}

/// Adds the buffs and modifiers of active flasks and the `Have<Flask>` / `Using<Flask>`
/// conditions, scaling both base buffs and flask item modifiers by `FlaskEffect` and deduplicating
/// duplicate active flasks.
fn clamped_count(val: f64, max: usize) -> usize {
    (0..max)
        .take_while(|&i| f64::from(u32::try_from(i).unwrap_or(u32::MAX)) < val)
        .count()
}

fn resolve_active_flasks(db: &ModDB<'_>, pending: &[PendingFlask]) -> Vec<bool> {
    let cfg = EvalConfig::default();
    let mut active: Vec<bool> = pending.iter().map(|f| f.xml_active).collect();
    let left = db
        .sum(ModType::Base, &["LeftActiveMagicUtilityFlasks"], &cfg)
        .max(0.0);
    let right = db
        .sum(ModType::Base, &["RightActiveMagicUtilityFlasks"], &cfg)
        .max(0.0);
    if left > 0.0 || right > 0.0 {
        let magic_utility: Vec<usize> = pending
            .iter()
            .enumerate()
            .filter(|(_, f)| f.rarity == ItemRarity::Magic && f.is_utility())
            .map(|(i, _)| i)
            .collect();
        let l_cnt = clamped_count(left, magic_utility.len());
        let r_cnt = clamped_count(right, magic_utility.len());
        for &idx in &magic_utility[..l_cnt] {
            active[idx] = true;
        }
        for &idx in &magic_utility[magic_utility.len() - r_cnt..] {
            active[idx] = true;
        }
    }
    active
}

/// Keeps the flasks that apply to the player. The other flasks can still apply to minions.
fn retain_player_flasks(db: &ModDB<'_>, flasks: &mut Vec<PendingFlask>) {
    let cfg = EvalConfig::default();
    if db.flag(&["FlasksDoNotApplyToPlayer"], &cfg) {
        flasks.clear();
    }
    if db.flag(&["UtilityFlasksDoNotApplyToPlayer"], &cfg) {
        flasks.retain(|flask| !flask.is_utility());
    }
}

fn snapshot_charge_gen(
    db: &ModDB<'_>,
    active_flask_count: usize,
    cfg: &EvalConfig,
) -> FlaskChargeGen {
    let base = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let empty = 5_usize.saturating_sub(active_flask_count);
    let per_empty =
        base("FlaskChargesGeneratedPerEmptyFlask") * f64::from(u32::try_from(empty).unwrap_or(5));
    let total = base("FlaskChargesGenerated") + per_empty;
    FlaskChargeGen {
        total,
        life: total + base("LifeFlaskChargesGenerated"),
        mana: total + base("ManaFlaskChargesGenerated"),
        utility: total + base("UtilityFlaskChargesGenerated"),
        on_crit_chance: base("FlaskChargeOnCritChance").min(100.0),
    }
}

/// Conditions of the use of the active flasks.
fn active_conditions(pending: &[PendingFlask]) -> Vec<String> {
    let mut conditions = Vec::new();
    if !pending.is_empty() {
        conditions.push("UsingFlask".to_owned());
    }
    for f in pending {
        if !f.clean_base.is_empty() {
            conditions.push(format!("Using{}", f.clean_base));
        }
        if f.is_life() {
            conditions.push("UsingLifeFlask".to_owned());
        }
        if f.is_mana() {
            conditions.push("UsingManaFlask".to_owned());
        }
        if f.base_name == "Silver Flask" {
            conditions.push("Onslaught".to_owned());
        }
    }
    conditions
}

pub(in crate::calc) fn apply(
    db: &mut ModDB<'_>,
    doc: &BuildDocument,
    data: &GameDataBundle,
    options: &ItemBases,
    disabled_slots: &BTreeSet<String>,
    mode: CalcMode,
) -> PendingFlaskRecoveries {
    let mut active_tinctures = Vec::new();
    let mut all_flasks = Vec::new();
    for (raw, slot) in gear::flasks(doc) {
        if disabled_slots.contains(&slot.name) {
            life_flask::record_disabled(db, &ParsedItem::from_raw_item(raw, options), data);
            continue;
        }
        let flask = collect_flask(db, raw, slot.active, data, options);
        if flask.kind != FlaskKind::Tincture {
            all_flasks.push(flask);
        } else if slot.active {
            active_tinctures.push((&slot.name, flask));
        }
    }
    active_tinctures.sort_by_key(|(slot, _)| *slot);
    let flags = resolve_active_flasks(db, &all_flasks);
    let mut pending: Vec<PendingFlask> = all_flasks
        .into_iter()
        .zip(flags)
        .filter_map(|(f, is_active)| is_active.then_some(f))
        .collect();
    let default_cfg = EvalConfig::default();
    let player_cfg = EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    };
    let player_inc = db.sum(ModType::Inc, &["FlaskEffect"], &player_cfg);
    let magic_utility_inc = db.sum(ModType::Inc, &["MagicUtilityFlaskEffect"], &player_cfg);
    let duration_inc = db.sum(ModType::Inc, &["FlaskDuration"], &default_cfg);
    let total_rate_inc = db.sum(ModType::Inc, &["FlaskRecoveryRate"], &default_cfg);
    let mut tinctures = PendingTinctures {
        effect_inc: db.sum(ModType::Inc, &["TinctureEffect"], &player_cfg),
        magic_effect_inc: db.sum(ModType::Inc, &["MagicTinctureEffect"], &player_cfg),
        limit: db.sum(ModType::Base, &["TinctureLimit"], &default_cfg),
        items: active_tinctures.into_iter().map(|(_, item)| item).collect(),
    };
    let charge_gen = snapshot_charge_gen(db, pending.len(), &default_cfg);
    if !mode.combat() {
        pending.clear();
        tinctures.items.clear();
    }
    let minion_mods = minion_mods(db, &pending);
    let minion_conditions = active_conditions(&pending);
    retain_player_flasks(db, &mut pending);
    for condition in active_conditions(&pending) {
        db.state.set_condition(&condition, true);
    }
    let mut merged: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    let mut flasks = Vec::new();
    for flask in pending {
        let inc = flask_effect_inc(db, &flask, &player_cfg, player_inc, magic_utility_inc);
        if flask.is_life() || flask.is_mana() {
            flasks.push(ActiveFlaskRecovery {
                name: flask.name.clone(),
                base_name: flask.base_name.clone(),
                kind: flask.kind,
                item_inc: flask.item_inc,
                recovery: flask.recovery.clone(),
            });
        }
        record_silver_flask(db, &flask, inc);
        merge_flask(db, &flask, inc, &mut merged);
    }
    for mods in merged.into_values() {
        for m in mods {
            db.add_mod(m);
        }
    }
    PendingFlaskRecoveries {
        player_inc,
        duration_inc,
        total_rate_inc,
        charge_gen,
        flasks,
        tinctures,
        minion_mods,
        minion_conditions,
    }
}

/// Modifiers that the flasks give to a minion. Effects that only apply to the player do not scale
/// them (`effectModNonPlayer`).
fn minion_mods(db: &ModDB<'_>, flasks: &[PendingFlask]) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    let inc = |name: &str| db.sum(ModType::Inc, &[name], &cfg);
    let (all, magic_utility) = (inc("FlaskEffect"), inc("MagicUtilityFlaskEffect"));
    let mut merged = BTreeMap::new();
    for flask in flasks {
        let inc = flask_effect_inc(db, flask, &cfg, all, magic_utility);
        merge_flask(db, flask, inc, &mut merged);
    }
    merged.into_values().flatten().collect()
}

/// Applies active tinctures after mana reservation (`CalcPerform.lua:2187`).
pub(in crate::calc) fn apply_tinctures(
    db: &mut ModDB<'_>,
    pending: &PendingFlaskRecoveries,
    mana_unreserved: f64,
) {
    tincture::apply(db, &pending.tinctures, mana_unreserved);
}

/// Applies active life and mana flask recovery after the buffs are collected, and before the curses
/// on the player and the buffs apply (`CalcPerform.lua:3216`).
/// Reuses the pre-buff `FlaskEffect`, `FlaskDuration`, and `FlaskRecoveryRate` sums captured in
/// [`apply`] (`CalcPerform.lua:1642, 1650-1651`).
pub(in crate::calc) fn apply_recovery(db: &mut ModDB<'_>, pending: &PendingFlaskRecoveries) {
    if pending.flasks.is_empty() {
        return;
    }
    let player_cfg = EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    };
    let recoveries = pending
        .flasks
        .iter()
        .map(|flask| {
            let inc = pending.player_inc
                + flask.item_inc
                + flask_type_effect(db, &flask.base_name, &player_cfg);
            (flask.name.clone(), flask.recovery.clone(), flask.kind, inc)
        })
        .collect();
    recovery::add_mods(
        db,
        recoveries,
        recovery::PreBuffFlaskTotals {
            player_effect: pending.player_inc,
            duration_inc: pending.duration_inc,
            total_rate_inc: pending.total_rate_inc,
        },
    );
}
