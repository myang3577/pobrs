//! Active flask and charm buff application (`CalcPerform.lua:1580-1865`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModList, ModStore, ModType};

use super::super::buffs::merge_mod;
use super::super::defense::charm_limits;
use super::super::items::{
    ActiveConsumable, ConsumableKind, ConsumableRarity, FlaskInputs, slot_order,
};
use super::super::setup::Env;

fn scale_mods(parent: &dyn ModStore, mods: &[Mod], effect_mod: f64) -> Vec<Mod> {
    if (effect_mod - 1.0).abs() < 1e-12 {
        return mods.to_vec();
    }
    let mut list = ModList::with_parent(parent);
    list.scale_add_list(mods, effect_mod);
    list.mods().to_vec()
}

fn push_scaled_buff(
    env: &Env,
    mods: &[Mod],
    effect_mod: f64,
    dest: &mut BTreeMap<String, Vec<Mod>>,
    key: String,
) {
    if mods.is_empty() {
        return;
    }
    let bucket = dest.entry(key).or_default();
    for m in scale_mods(&env.db, mods, effect_mod) {
        merge_mod(bucket, m);
    }
}

fn mod_list_key(mods: &[Mod]) -> String {
    mods.iter()
        .map(|m| format!("{}:{:?}:{:?}", m.name, m.mod_type, m.value))
        .collect::<Vec<_>>()
        .join("&")
}

fn recovery_kind_name(flask: &ActiveConsumable) -> Option<&'static str> {
    match flask.kind {
        ConsumableKind::Life => Some("Life"),
        ConsumableKind::Mana => Some("Mana"),
        ConsumableKind::Utility => None,
    }
}

fn flask_effect_persists(env: &Env, flask: &ActiveConsumable, cfg: &EvalConfig) -> bool {
    match flask.kind {
        ConsumableKind::Life => {
            flask.life_effect_not_removed || env.db.flag(&["LifeFlaskEffectNotRemoved"], cfg)
        }
        ConsumableKind::Mana => {
            flask.mana_effect_not_removed || env.db.flag(&["ManaFlaskEffectNotRemoved"], cfg)
        }
        ConsumableKind::Utility => false,
    }
}

/// Local flask duration in seconds, rounded to one decimal (`Item.lua:2616`).
fn local_duration(flask: &ActiveConsumable) -> f64 {
    let duration = flask.duration * (1.0 + flask.duration_inc / 100.0)
        / (1.0 + flask.rate_inc / 100.0).max(1e-6)
        * flask.duration_more;
    (duration * 10.0).round() / 10.0
}

fn flask_recovery_per_sec(
    env: &Env,
    flask: &ActiveConsumable,
    kind: &str,
    inputs: FlaskInputs,
    cfg: &EvalConfig,
) -> f64 {
    let FlaskInputs {
        effect_inc,
        duration_inc: flask_dur_inc,
        total_rate_inc: flask_total_rate_inc,
        ..
    } = inputs;
    let rate_stat = format!("Flask{kind}RecoveryRate");
    let flask_rate_inc = env.db.sum(ModType::Inc, &[&rate_stat], cfg);
    let dur_local = local_duration(flask);
    let mut total = flask_recovery_total(
        env,
        flask,
        kind,
        (flask_dur_inc, 1.0 - flask.instant_perc / 100.0),
        cfg,
    );
    let dur = (dur_local * (1.0 + flask_dur_inc / 100.0)
        / (1.0 + flask_total_rate_inc / 100.0).max(1e-6)
        / (1.0 + flask_rate_inc / 100.0).max(1e-6))
    .max(1e-6);
    if flask.kind == ConsumableKind::Life {
        let low_life_more = env.db.more(&["FlaskLifeRecoveryLowLife"], cfg);
        if low_life_more > 1.0 {
            total *= (low_life_more - 1.0) / (1.0 + effect_inc / 100.0).max(1e-6) + 1.0;
        }
    }
    total / dur
}

fn flask_recovery_total(
    env: &Env,
    flask: &ActiveConsumable,
    kind: &str,
    (duration_inc, portion): (f64, f64),
    cfg: &EvalConfig,
) -> f64 {
    let stat = format!("Flask{kind}Recovery");
    flask.base_recovery
        * (1.0 + flask.quality / 100.0)
        * (1.0 + flask.recovery_inc / 100.0)
        * flask.recovery_more
        * portion
        * (1.0 + env.db.sum(ModType::Inc, &[&stat], cfg) / 100.0)
        * env.db.more(&[&stat], cfg)
        * (1.0 + duration_inc / 100.0)
}

/// Guard uses the flask's full recovery, including its instant portion.
fn add_flask_guard(env: &mut Env, flask: &ActiveConsumable, duration_inc: f64) {
    let Some(kind) = recovery_kind_name(flask) else {
        return;
    };
    let cfg = EvalConfig::default();
    let stat = format!("GuardFrom{kind}FlaskRecovery");
    let percent = env.db.sum(ModType::Base, &[&stat], &cfg);
    if percent > 0.0 {
        let recovery = flask_recovery_total(env, flask, kind, (duration_inc, 1.0), &cfg);
        let source = format!("Item:{}", flask.title);
        env.db.add_list(&[
            Mod::number("GuardAbsorbRate", ModType::Base, 100.0).with_source(&source),
            Mod::number("GuardAbsorbLimit", ModType::Max, recovery * percent / 100.0)
                .with_source(&source),
        ]);
    }
}

fn flask_recovery_mods(env: &Env, flask: &ActiveConsumable, inputs: FlaskInputs) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    let Some(kind) = recovery_kind_name(flask) else {
        return Vec::new();
    };
    if !flask_effect_persists(env, flask, &cfg)
        || flask.base_recovery <= 0.0
        || flask.duration <= 0.0
    {
        return Vec::new();
    }
    let per_sec = flask_recovery_per_sec(env, flask, kind, inputs, &cfg);
    let source = format!("Item:{}", flask.title);
    let mut out = Vec::new();
    if !env.db.flag(&[&format!("{kind}FlaskDoesNotApply")], &cfg) {
        out.push(
            Mod::number(&format!("{kind}Recovery"), ModType::Base, per_sec).with_source(&source),
        );
    }
    if env
        .db
        .flag(&[&format!("{kind}FlaskAppliesToEnergyShield")], &cfg)
    {
        out.push(Mod::number("EnergyShieldRecovery", ModType::Base, per_sec).with_source(&source));
    }
    if env.db.flag(&[&format!("{kind}FlaskAppliesToLife")], &cfg) {
        out.push(Mod::number("LifeRecovery", ModType::Base, per_sec).with_source(&source));
    }
    if flask.kind == ConsumableKind::Life {
        let ward_pct = env
            .db
            .sum(ModType::Base, &["LifeFlaskRecoveryAppliesToWard"], &cfg);
        if ward_pct > 0.0 {
            out.push(
                Mod::number("WardRecovery", ModType::Base, per_sec * ward_pct / 100.0)
                    .with_source(&source),
            );
        }
    }
    out
}

fn consumable_item_key(entry: &ActiveConsumable) -> String {
    if entry.rarity == ConsumableRarity::UniqueOrRelic {
        entry.title.clone()
    } else {
        mod_list_key(&entry.item_mods)
    }
}

fn flask_effect_mod(flask: &ActiveConsumable, effect_inc: f64, effect_inc_magic: f64) -> f64 {
    let mut flask_effect_inc = effect_inc + flask.local_effect_inc;
    if flask.rarity == ConsumableRarity::Magic && flask.kind == ConsumableKind::Utility {
        flask_effect_inc += effect_inc_magic;
    }
    (1.0 + flask_effect_inc / 100.0).max(0.0)
}

/// Adds the effects of Alchemist's Genius on flasks (`CalcPerform.lua:1306`).
pub(super) fn apply_alchemists_genius(env: &mut Env) {
    let cfg = EvalConfig::default();
    if !super::has_condition(env, "AlchemistsGenius", &cfg) {
        return;
    }
    let effect = 1.0 + env.db.sum(ModType::Inc, &["BuffEffectOnSelf"], &cfg) / 100.0;
    let buff = |stat: &str, value: f64| {
        Mod::number(stat, ModType::Inc, (value * effect).floor()).with_source("Alchemist's Genius")
    };
    env.db
        .add_list(&[buff("FlaskEffect", 10.0), buff("FlaskChargesGained", 20.0)]);
}

/// Reads the flask mods of the player. `None` when no flask applies.
fn read_flask_inputs(env: &Env) -> Option<FlaskInputs> {
    if env.gear.active_flasks.is_empty() {
        return None;
    }
    let cfg = EvalConfig::default();
    if env.db.flag(&["FlasksDoNotApplyToPlayer"], &cfg) {
        return None;
    }
    let player_cfg = EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    };
    Some(FlaskInputs {
        effect_inc: env.db.sum(ModType::Inc, &["FlaskEffect"], &player_cfg),
        effect_inc_magic: env
            .db
            .sum(ModType::Inc, &["MagicUtilityFlaskEffect"], &player_cfg),
        duration_inc: env.db.sum(ModType::Inc, &["FlaskDuration"], &cfg),
        total_rate_inc: env.db.sum(ModType::Inc, &["FlaskRecoveryRate"], &cfg),
    })
}

fn sorted_flasks(env: &Env) -> Vec<ActiveConsumable> {
    let mut flasks = env.gear.active_flasks.clone();
    flasks.sort_by_key(|f| slot_order(&f.slot));
    flasks
}

fn collect_flask_buffs(
    env: &Env,
    flask: &ActiveConsumable,
    effect_inc: f64,
    effect_inc_magic: f64,
    cannot_life: bool,
    conditions: &mut Vec<String>,
    buffs: &mut BTreeMap<String, Vec<Mod>>,
) {
    // Mana flasks without recovery can be used, but never have an active flask effect.
    let has_flask_effect = flask.kind != ConsumableKind::Mana
        || (flask.base_recovery
            * (1.0 + flask.quality / 100.0)
            * (1.0 + flask.recovery_inc / 100.0)
            * flask.recovery_more)
            .round()
            != 0.0;
    if has_flask_effect {
        conditions.push("UsingFlask".to_owned());
        conditions.push(format!("Using{}", flask.base_name.replace(' ', "")));
    }
    if flask.kind == ConsumableKind::Life && !cannot_life {
        conditions.push("UsingLifeFlask".to_owned());
    }
    if flask.kind == ConsumableKind::Mana {
        conditions.push(
            if has_flask_effect {
                "UsingManaFlask"
            } else {
                "UsedManaFlaskInPast8Sec"
            }
            .to_owned(),
        );
    }
    let effect_mod = flask_effect_mod(flask, effect_inc, effect_inc_magic);
    push_scaled_buff(
        env,
        &flask.buff_mods,
        effect_mod,
        buffs,
        flask.base_name.clone(),
    );
    push_scaled_buff(
        env,
        &flask.item_mods,
        effect_mod,
        buffs,
        consumable_item_key(flask),
    );
}

/// Applies active flask buffs and conditions (`CalcPerform.lua:1703-1756, 1861`).
///
/// Runs before auras and Onslaught, which read the flask conditions.
pub(super) fn apply_active_flasks_buffs(env: &mut Env) {
    let inputs = read_flask_inputs(env);
    env.gear.flask_inputs = inputs;
    let Some(FlaskInputs {
        effect_inc,
        effect_inc_magic,
        duration_inc,
        ..
    }) = inputs
    else {
        return;
    };
    let cannot_life = env
        .db
        .flag(&["CannotRecoverLifeOutsideLeech"], &EvalConfig::default());
    let mut conditions = Vec::new();
    let mut buffs: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for flask in &sorted_flasks(env) {
        if flask.kind != ConsumableKind::Life || !cannot_life {
            add_flask_guard(env, flask, duration_inc);
        }
        collect_flask_buffs(
            env,
            flask,
            effect_inc,
            effect_inc_magic,
            cannot_life,
            &mut conditions,
            &mut buffs,
        );
    }
    for cond in conditions {
        env.db.state.set_condition(&cond, true);
    }
    for mods in buffs.into_values() {
        env.db.add_list(&mods);
    }
}

/// Applies the recovery-only flask pass after buffs (`CalcPerform.lua:2948`).
pub(super) fn apply_active_flasks_recovery(env: &mut Env) {
    // The effect and duration mods come from before the skill buffs, as upstream reads them.
    let Some(inputs) = env.gear.flask_inputs else {
        return;
    };
    let cfg = EvalConfig::default();
    if env.db.flag(&["FlasksDoNotApplyToPlayer"], &cfg) {
        return;
    }
    let cannot_life = env.db.flag(&["CannotRecoverLifeOutsideLeech"], &cfg);
    let mut buffs: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for flask in &sorted_flasks(env) {
        if flask.kind == ConsumableKind::Life && cannot_life {
            continue;
        }
        let rec_mods = flask_recovery_mods(env, flask, inputs);
        let rec_key = if flask.kind == ConsumableKind::Life {
            "LifeFlask"
        } else {
            "ManaFlask"
        };
        let effect_mod = flask_effect_mod(flask, inputs.effect_inc, inputs.effect_inc_magic);
        push_scaled_buff(env, &rec_mods, effect_mod, &mut buffs, rec_key.to_owned());
    }
    for mods in buffs.into_values() {
        env.db.add_list(&mods);
    }
}

/// Applies active charms up to `CharmLimit` (`CalcPerform.lua:1779-1862`).
pub(super) fn apply_active_charms(env: &mut Env) {
    if env.gear.active_charms.is_empty()
        || env.db.flag(&["CannotUseCharms"], &EvalConfig::default())
    {
        return;
    }
    let player_cfg = EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    };
    // The charm effect can grow with each empty charm slot.
    let (charm_limit, empty_charms) = charm_limits(env);
    env.db.state.set_stat("EmptyCharms", empty_charms);
    let effect_inc = env.db.sum(ModType::Inc, &["CharmEffect"], &player_cfg);
    let effect_inc_magic = env.db.sum(ModType::Inc, &["MagicCharmEffect"], &player_cfg);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Charm limit is clamped to 0..=6."
    )]
    let limit = (charm_limit.max(0.0).floor() as usize).min(6);
    if limit == 0 {
        return;
    }
    let mut charms = env.gear.active_charms.clone();
    charms.sort_by_key(|c| (slot_order(&c.slot), c.item_id));

    let mut conditions = Vec::new();
    let mut buffs: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for charm in charms.into_iter().take(limit) {
        conditions.push("UsingCharm".to_owned());
        conditions.push(format!("Using{}", charm.base_name.replace(' ', "")));
        let mut charm_effect_inc = effect_inc + charm.local_effect_inc;
        if charm.rarity == ConsumableRarity::Magic {
            charm_effect_inc += effect_inc_magic;
        }
        let effect_mod = (1.0 + charm_effect_inc / 100.0).max(0.0);
        push_scaled_buff(
            env,
            &charm.buff_mods,
            effect_mod,
            &mut buffs,
            charm.base_name.clone(),
        );
        push_scaled_buff(
            env,
            &charm.item_mods,
            effect_mod,
            &mut buffs,
            consumable_item_key(&charm),
        );
    }
    for cond in conditions {
        env.db.state.set_condition(&cond, true);
    }
    for mods in buffs.into_values() {
        env.db.add_list(&mods);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pob_core::mod_db::ModDB;

    #[test]
    fn scale_mods_keeps_duplicate_mods_apart() {
        let mods = [
            Mod::number("FireResist", ModType::Base, 10.0),
            Mod::number("FireResist", ModType::Base, 20.0),
        ];
        let scaled = scale_mods(&ModDB::new(), &mods, 2.0);
        let values: Vec<f64> = scaled.iter().filter_map(|m| m.value.as_number()).collect();
        assert_eq!(values, vec![20.0, 40.0]);
    }

    #[test]
    fn local_duration_rounds_to_one_decimal() {
        let flask = ActiveConsumable {
            item_id: 1,
            slot: "Flask 1".to_owned(),
            base_name: "Test".to_owned(),
            title: "Test".to_owned(),
            kind: ConsumableKind::Life,
            rarity: ConsumableRarity::Other,
            quality: 0.0,
            duration: 3.0,
            base_recovery: 100.0,
            local_effect_inc: 0.0,
            recovery_inc: 0.0,
            recovery_more: 1.0,
            rate_inc: 0.0,
            instant_perc: 0.0,
            duration_inc: 17.0,
            duration_more: 1.0,
            life_effect_not_removed: false,
            mana_effect_not_removed: false,
            buff_mods: Vec::new(),
            item_mods: Vec::new(),
        };
        // 3 s x 1.17 = 3.51 s.
        assert!((local_duration(&flask) - 3.5).abs() < 1e-12);
    }
}
