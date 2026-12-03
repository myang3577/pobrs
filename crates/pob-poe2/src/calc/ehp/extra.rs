//! Miscellaneous character, flask, charm, spec, requirement, and ailment cap outputs
//! (`CalcPerform.lua`, `CalcDefence.lua`, and `Calcs.lua` upstream).

use pob_core::mod_db::{EvalConfig, ModStore, ModType, ModValue};

use super::{cfg, modifier, number};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

fn sum(env: &Env, name: &str) -> f64 {
    env.db.sum(ModType::Base, &[name], &cfg())
}

fn inc(env: &Env, name: &str) -> f64 {
    env.db.sum(ModType::Inc, &[name], &cfg())
}

fn flag(env: &Env, name: &str) -> bool {
    env.db.flag(&[name], &cfg())
}

fn on_block_and_suppress(env: &Env, out: &mut CalcOutput) {
    let cannot_life = flag(env, "CannotRecoverLifeOutsideLeech");
    out.set(
        "LifeOnBlock",
        if cannot_life {
            0.0
        } else {
            sum(env, "LifeOnBlock")
        },
    );
    out.set(
        "LifeOnSuppress",
        if cannot_life {
            0.0
        } else {
            sum(env, "LifeOnSuppress")
        },
    );
    for name in [
        "ManaOnBlock",
        "WardOnBlock",
        "EnergyShieldOnBlock",
        "EnergyShieldOnSpellBlock",
        "EnergyShieldOnSuppress",
    ] {
        out.set(name, sum(env, name));
    }
}

fn darkness_and_spec(env: &Env, out: &mut CalcOutput) {
    let darkness = sum(env, "Darkness") * (1.0 + inc(env, "Darkness") / 100.0);
    let reserved = sum(env, "ReservedDarkness").min(darkness);
    out.set("Darkness", darkness);
    out.set("ReservedDarkness", reserved);
    out.set("UnreservedDarkness", darkness - reserved);

    out.set("Devotion", sum(env, "Devotion"));
    out.set("Tribute", sum(env, "Tribute"));
    out.set("ExtraPoints", sum(env, "ExtraPoints"));
    out.set("WeaponSetPassivePoints", sum(env, "WeaponSetPassivePoints"));
    out.set(
        "PassivePointsToWeaponSetPoints",
        sum(env, "PassivePointsToWeaponSetPoints"),
    );

    // Upstream `Calcs.lua:583` uses nil cfg for `Spec:LifeInc` and `source = "Tree"` for the rest.
    out.set("Spec:LifeInc", inc(env, "Life"));
    let tree_cfg = EvalConfig {
        source: Some("Tree".to_owned()),
        ..EvalConfig::default()
    };
    for (out_key, names) in [
        ("Spec:ManaInc", &["Mana"][..]),
        ("Spec:ArmourInc", &["Armour", "ArmourAndEvasion"]),
        ("Spec:EvasionInc", &["Evasion", "ArmourAndEvasion"]),
        ("Spec:EnergyShieldInc", &["EnergyShield"]),
    ] {
        out.set(out_key, env.db.sum(ModType::Inc, names, &tree_cfg));
    }
}

fn flasks_charms_and_loot(env: &Env, out: &mut CalcOutput) {
    let base_charges = sum(env, "FlaskChargesGenerated");
    out.set("FlaskEffect", inc(env, "FlaskEffect"));
    out.set("FlaskChargeGen", base_charges);
    out.set(
        "LifeFlaskChargeGen",
        base_charges + sum(env, "LifeFlaskChargesGenerated"),
    );
    out.set(
        "ManaFlaskChargeGen",
        base_charges + sum(env, "ManaFlaskChargesGenerated"),
    );
    out.set(
        "UtilityFlaskChargeGen",
        base_charges + sum(env, "UtilityFlaskChargesGenerated"),
    );

    let charm_limit = match env.db.override_val(&["CharmLimit"], &cfg()) {
        Some(ModValue::Number(n)) => n,
        _ => sum(env, "CharmLimit"),
    }
    .min(3.0);
    let equipped = f64::from(env.gear.charms_equipped);
    out.set("CharmEffect", inc(env, "CharmEffect"));
    out.set("CharmLimit", charm_limit);
    out.set("EmptyCharms", (charm_limit - equipped).max(0.0));

    let norm_qty = inc(env, "LootQuantityNormalEnemies");
    out.set(
        "LootQuantityNormalEnemies",
        if norm_qty > 0.0 {
            norm_qty + inc(env, "LootQuantity")
        } else {
            0.0
        },
    );
    let magic_rar = inc(env, "LootRarityMagicEnemies");
    out.set(
        "LootRarityMagicEnemies",
        if magic_rar > 0.0 {
            magic_rar + inc(env, "LootRarity")
        } else {
            0.0
        },
    );
    out.set("EffectiveLootRarityMod", modifier(env, &["LootRarity"]));
}

fn reqs_warcry_and_ailment_state(env: &Env, out: &mut CalcOutput) {
    out.set(
        "GlobalItemAttributeRequirements",
        modifier(
            env,
            &[
                "GlobalAttributeRequirements",
                "GlobalItemAttributeRequirements",
            ],
        ),
    );
    out.set(
        "GlobalGemAttributeRequirements",
        modifier(
            env,
            &[
                "GlobalAttributeRequirements",
                "GlobalGemAttributeRequirements",
            ],
        ),
    );
    out.set(
        "GlobalWeaponAttributeRequirements",
        modifier(
            env,
            &[
                "GlobalAttributeRequirements",
                "GlobalItemAttributeRequirements",
                "GlobalWeaponAttributeRequirements",
            ],
        ),
    );

    let c = cfg();
    let warcry_power = if flag(env, "CryWolfMinimumPower") && sum(env, "WarcryPower") < 10.0 {
        10.0
    } else if flag(env, "WarcriesInfinitePower") {
        999_999.0
    } else {
        match env.db.override_val(&["WarcryPower"], &c) {
            Some(ModValue::Number(n)) => n,
            _ => sum(env, "WarcryPower"),
        }
    };
    out.set("WarcryPower", warcry_power);

    let max_chill = match env.db.override_val(&["ChillMax"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => env.game_const("ChillMaxEffect", 50.0) + sum(env, "ChillMax"),
    };
    let max_shock = match env.db.override_val(&["ShockMax"], &c) {
        Some(ModValue::Number(n)) => n,
        _ => 100.0 + sum(env, "ShockMax"),
    };
    out.set("MaximumChill", max_chill);
    out.set("MaximumShock", max_shock);
    let chill_val = env.enemy_db.sum(ModType::Base, &["ChillVal"], &c);
    out.set("CurrentChill", chill_val.min(max_chill).max(0.0).floor());
    let shock_val = env.enemy_db.sum(ModType::Base, &["ShockVal"], &c);
    let shock_taken = env.enemy_db.sum(ModType::Inc, &["DamageTaken"], &c);
    let cur_shock =
        if env.enemy_db.state.conditions.get("Shocked") == Some(&true) || shock_val > 0.0 {
            shock_val.max(shock_taken).min(max_shock).max(0.0).floor()
        } else {
            0.0
        };
    out.set("CurrentShock", cur_shock);
}

/// Emits extra defensive, spec, charm/flask, requirement, warcry, and ailment cap stats.
pub(super) fn emit_extra(env: &Env, out: &mut CalcOutput) {
    on_block_and_suppress(env, out);
    darkness_and_spec(env, out);
    flasks_charms_and_loot(env, out);
    reqs_warcry_and_ailment_state(env, out);
    let _ = number(out, "Life");
}
