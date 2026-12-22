//! Life and mana flask recovery (`Item.lua:2453`, `CalcPerform.lua:1692`).

use std::collections::BTreeMap;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::{FlaskKind, PendingFlaskRecoveries, flask_type_effect, merge_mods, scale_mods};

/// Active life or mana flask data kept for the post-buff recovery pass (`CalcPerform.lua:3219`).
pub(super) struct ActiveFlaskRecovery {
    pub(super) name: String,
    pub(super) base_id: Option<String>,
    pub(super) kind: FlaskKind,
    pub(super) item_inc: f64,
    pub(super) recovery: FlaskRecovery,
}

/// Recovery data of a life or mana flask (`Item.lua:2453`).
#[derive(Clone, Default)]
pub(super) struct FlaskRecovery {
    pub(super) life_base: Option<f64>,
    pub(super) mana_base: Option<f64>,
    pub(super) instant_perc: f64,
    pub(super) instant_low_life_perc: f64,
    pub(super) duration: f64,
    pub(super) life_not_removed: bool,
    pub(super) mana_not_removed: bool,
}

/// Sum of the local modifiers of one name and type (`calcLocal`). `More` multiplies.
pub(super) fn local_value(mods: &[Mod], name: &str, mod_type: ModType) -> f64 {
    let values = mods
        .iter()
        .filter(|m| m.name == name && m.mod_type == mod_type)
        .filter(|m| m.tags.is_empty() && m.flags.is_empty() && m.keyword_flags.is_empty())
        .filter_map(|m| m.value.as_number());
    if mod_type == ModType::More {
        values.map(|v| 1.0 + v / 100.0).product()
    } else {
        values.sum()
    }
}

pub(super) fn flask_recovery(
    flask: &pob_data_gen::game_data::FlaskStats,
    quality: f64,
    mods: &[Mod],
) -> FlaskRecovery {
    let duration_inc = local_value(mods, "Duration", ModType::Inc);
    let duration_more = local_value(mods, "Duration", ModType::More);
    let recovery_mod = 1.0 + local_value(mods, "FlaskRecovery", ModType::Inc) / 100.0;
    let rate_mod = 1.0 + local_value(mods, "FlaskRecoveryRate", ModType::Inc) / 100.0;
    let base =
        |amount: f64| (amount > 0.0).then(|| amount * (1.0 + quality / 100.0) * recovery_mod);
    let flag = |name: &str| {
        mods.iter()
            .any(|m| m.name == name && m.mod_type == ModType::Flag && m.tags.is_empty())
    };
    FlaskRecovery {
        life_base: base(flask.life),
        mana_base: base(flask.mana),
        instant_perc: local_value(mods, "FlaskInstantRecovery", ModType::Base),
        instant_low_life_perc: local_value(mods, "FlaskLowLifeInstantRecovery", ModType::Base),
        duration: (flask.duration * (1.0 + duration_inc / 100.0) / rate_mod * duration_more * 10.0)
            .round()
            / 10.0,
        life_not_removed: flag("LifeFlaskEffectNotRemoved"),
        mana_not_removed: flag("ManaFlaskEffectNotRemoved"),
    }
}

/// Player-wide flask sums captured before buffs (`CalcPerform.lua:1642, 1650-1651`).
#[derive(Clone, Copy, Default)]
pub(super) struct PreBuffFlaskTotals {
    pub(super) player_effect: f64,
    pub(super) duration_inc: f64,
    pub(super) total_rate_inc: f64,
}

/// Applies active life and mana flask recovery after the buffs are collected, and before the curses
/// on the player and the buffs apply (`CalcPerform.lua:3216`).
/// Reuses the pre-buff `FlaskEffect`, `FlaskDuration`, and `FlaskRecoveryRate` sums captured in
/// [`super::apply`] (`CalcPerform.lua:1642, 1650-1651`).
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
                + flask_type_effect(db, flask.base_id.as_deref(), &player_cfg);
            (flask.name.clone(), flask.recovery.clone(), flask.kind, inc)
        })
        .collect();
    add_mods(
        db,
        recoveries,
        PreBuffFlaskTotals {
            player_effect: pending.player_inc,
            duration_inc: pending.duration_inc,
            total_rate_inc: pending.total_rate_inc,
        },
    );
}

/// Adds the recovery of the active flasks after buffs and auras (`CalcPerform.lua:3219`).
fn add_mods(
    db: &mut ModDB<'_>,
    recoveries: Vec<(String, FlaskRecovery, FlaskKind, f64)>,
    totals: PreBuffFlaskTotals,
) {
    let mut buffs: BTreeMap<String, Vec<Mod>> = BTreeMap::new();
    for (name, recovery, kind, inc) in recoveries {
        let types = [
            ("Life", matches!(kind, FlaskKind::Life | FlaskKind::Hybrid)),
            ("Mana", matches!(kind, FlaskKind::Mana | FlaskKind::Hybrid)),
        ];
        for resource in types
            .into_iter()
            .filter_map(|(r, applies)| applies.then_some(r))
        {
            let mods = recovery_mods(db, &recovery, resource, &name, totals);
            merge_mods(
                &mut buffs,
                format!("{resource}Flask"),
                scale_mods(mods, (1.0 + inc / 100.0).max(0.0), db),
            );
        }
    }
    for m in buffs.into_values().flatten() {
        db.add_mod(m);
    }
}

/// Recovery per second of one flask for one resource (`calcFlaskRecovery`).
fn recovery_mods(
    db: &ModDB<'_>,
    recovery: &FlaskRecovery,
    resource: &str,
    name: &str,
    totals: PreBuffFlaskTotals,
) -> Vec<Mod> {
    let cfg = EvalConfig::default();
    let not_removed = if resource == "Life" {
        recovery.life_not_removed
    } else {
        recovery.mana_not_removed
    };
    let base = if resource == "Life" {
        recovery.life_base
    } else {
        recovery.mana_base
    };
    let Some(base) = base else {
        return Vec::new();
    };
    if !(not_removed || db.flag(&[&format!("{resource}FlaskEffectNotRemoved")], &cfg)) {
        return Vec::new();
    }
    if resource == "Life" && db.flag(&["CannotRecoverLifeOutsideLeech"], &cfg) {
        return Vec::new();
    }
    let mut instant = recovery.instant_perc;
    if db.get_condition("LowLife", &cfg) {
        instant += recovery.instant_low_life_perc;
    }
    instant += db.sum(
        ModType::Base,
        &[&format!("{resource}FlaskInstantRecovery")],
        &cfg,
    );
    let instant = instant.min(100.0);
    let (rec, rate) = (
        format!("Flask{resource}Recovery"),
        format!("Flask{resource}RecoveryRate"),
    );
    let mut total = base
        * (1.0 - instant / 100.0)
        * (1.0 + db.sum(ModType::Inc, &[&rec], &cfg) / 100.0)
        * db.more(&[&rec], &cfg)
        * (1.0 + totals.duration_inc / 100.0);
    let duration = recovery.duration * (1.0 + totals.duration_inc / 100.0)
        / (1.0 + totals.total_rate_inc / 100.0)
        / (1.0 + db.sum(ModType::Inc, &[&rate], &cfg) / 100.0)
        / db.more(&[&rate], &cfg);
    // Low life recovery is not scaled by flask effect in game, so cancel the later scaling.
    let low_life_more = db.more(&["FlaskLifeRecoveryLowLife"], &cfg);
    if resource == "Life" && low_life_more > 1.0 {
        total *= (low_life_more - 1.0) / (1.0 + totals.player_effect / 100.0) + 1.0;
    }
    let per_second = total / duration;
    let mut mods = vec![Mod::number(
        &format!("{resource}Recovery"),
        ModType::Base,
        per_second,
    )];
    for (flag, target) in [
        ("AppliesToEnergyShield", "EnergyShieldRecovery"),
        ("AppliesToLife", "LifeRecovery"),
    ] {
        if db.flag(&[&format!("{resource}Flask{flag}")], &cfg) {
            mods.push(Mod::number(target, ModType::Base, per_second));
        }
    }
    mods.into_iter().map(|m| m.with_source(name)).collect()
}

#[cfg(test)]
mod tests {
    use pob_data_gen::game_data::FlaskStats;

    use super::*;

    fn life_flask() -> FlaskStats {
        FlaskStats {
            life: 100.0,
            mana: 0.0,
            duration: 4.0,
            charges_used: 10.0,
            charges_max: 20.0,
            buff: Vec::new(),
        }
    }

    #[test]
    fn life_flask_recovers_only_while_its_effect_is_not_removed() {
        let recovery = flask_recovery(&life_flask(), 0.0, &[]);
        let mut db = ModDB::new();
        let totals = PreBuffFlaskTotals::default();
        assert_eq!(
            recovery_mods(&db, &recovery, "Life", "Flask", totals).len(),
            0
        );
        db.add_mod(Mod::flag("LifeFlaskEffectNotRemoved"));
        let mods = recovery_mods(&db, &recovery, "Life", "Flask", totals);
        assert_eq!(mods.len(), 1);
        assert_eq!(mods[0].name, "LifeRecovery");
        assert_eq!(mods[0].value.as_number(), Some(25.0));
    }

    #[test]
    fn instant_recovery_is_not_recovered_over_time() {
        let local = [Mod::number("FlaskInstantRecovery", ModType::Base, 100.0)];
        let recovery = flask_recovery(&life_flask(), 0.0, &local);
        let mut db = ModDB::new();
        db.add_mod(Mod::flag("LifeFlaskEffectNotRemoved"));
        let mods = recovery_mods(
            &db,
            &recovery,
            "Life",
            "Flask",
            PreBuffFlaskTotals::default(),
        );
        assert_eq!(mods[0].value.as_number(), Some(0.0));
    }

    #[test]
    fn low_life_config_condition_adds_low_life_instant_recovery() {
        let local = [Mod::number(
            "FlaskLowLifeInstantRecovery",
            ModType::Base,
            50.0,
        )];
        let recovery = flask_recovery(&life_flask(), 0.0, &local);
        let mut db = ModDB::new();
        db.add_mod(Mod::flag("LifeFlaskEffectNotRemoved"));
        db.state.set_condition("LowLife", true);
        let mods = recovery_mods(
            &db,
            &recovery,
            "Life",
            "Flask",
            PreBuffFlaskTotals::default(),
        );
        assert_eq!(mods[0].value.as_number(), Some(12.5));
    }
}
