//! Slows of an actor from the chill and freeze on itself (`CalcPerform.lua:824-842`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::super::setup::Env;

/// Multiplier of the slows on an actor, such as the 50% less slowing potency of a unique enemy.
pub(super) fn slow_effect_on_self(db: &ModDB<'_>) -> f64 {
    let cfg = EvalConfig::default();
    (1.0 + db.sum(ModType::Inc, &["SlowEffectOnSelf"], &cfg) / 100.0)
        * db.more(&["SlowEffectOnSelf"], &cfg)
}

/// Multiplier of the chill and freeze effects on an actor.
fn chill_effect_on_self(db: &ModDB<'_>) -> f64 {
    let cfg = EvalConfig::default();
    (1.0 + db.sum(ModType::Inc, &["SelfChillEffect"], &cfg) / 100.0)
        * db.more(&["SelfChillEffect"], &cfg)
}

/// Adds the chill slow of the player and the freeze slows of the player and the enemy. The chill
/// slow of the enemy comes from the chill debuff instead.
pub(super) fn apply_self_slows(env: &mut Env) {
    let chill_max = env.game_const("ChillMaxEffect", 50.0);
    add_chill_slow(&mut env.db, chill_max);
    add_freeze_slow(&mut env.db);
    add_freeze_slow(&mut env.enemy_db);
}

fn number_override(db: &ModDB<'_>, name: &str) -> Option<f64> {
    db.override_val(&[name], &EvalConfig::default())
        .and_then(|value| ModValue::as_number(&value))
}

fn add_chill_slow(db: &mut ModDB<'_>, chill_max: f64) {
    let cfg = EvalConfig::default();
    // `GetCondition` also honours `Condition:<name>` flag modifiers (`CalcSetup.lua:88`).
    if !db.get_condition("Chilled", &cfg) {
        return;
    }
    let chilled_self = if db.get_condition("ChilledSelf", &cfg) {
        db.sum(ModType::Inc, &["EnemyChillMagnitude"], &cfg) / 100.0
    } else {
        0.0
    };
    let magnitude = number_override(db, "ChillVal").unwrap_or(30.0);
    let max = number_override(db, "ChillMax").unwrap_or(chill_max);
    let effect = (magnitude * (chill_effect_on_self(db) + chilled_self))
        .floor()
        .max(0.0)
        .min(max);
    let change = if db.flag(&["SelfChillEffectIsReversed"], &cfg) {
        effect
    } else {
        -effect * slow_effect_on_self(db)
    };
    db.add_mod(Mod::number("ActionSpeed", ModType::Inc, change).with_source("Chill"));
}

fn add_freeze_slow(db: &mut ModDB<'_>) {
    if db.get_condition("Frozen", &EvalConfig::default()) {
        let effect = (70.0 * chill_effect_on_self(db)).floor().max(0.0);
        db.add_mod(Mod::number("ActionSpeed", ModType::Inc, -effect).with_source("Freeze"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn action_speed(db: &ModDB<'_>) -> f64 {
        db.sum(ModType::Inc, &["ActionSpeed"], &EvalConfig::default())
    }

    #[test]
    fn chill_and_freeze_slows_follow_condition_flag_mods() {
        let mut db = ModDB::new();
        add_chill_slow(&mut db, 50.0);
        add_freeze_slow(&mut db);
        assert!(action_speed(&db).abs() < 1e-9);
        db.add_mod(Mod::flag("Condition:Chilled"));
        add_chill_slow(&mut db, 50.0);
        assert!((action_speed(&db) + 30.0).abs() < 1e-9);
        db.add_mod(Mod::flag("Condition:Frozen"));
        add_freeze_slow(&mut db);
        assert!((action_speed(&db) + 100.0).abs() < 1e-9);
    }

    #[test]
    fn slowing_potency_scales_the_chill_slow() {
        let mut db = ModDB::new();
        db.add_mod(Mod::flag("Condition:Chilled"));
        db.add_mod(Mod::number("SlowEffectOnSelf", ModType::Inc, -50.0));
        add_chill_slow(&mut db, 50.0);
        assert!((action_speed(&db) + 15.0).abs() < 1e-9);
    }
}
