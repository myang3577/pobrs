//! Small player outputs of `CalcDefence.lua` and `CalcPerform.lua`: attribute and pool
//! comparisons, ailment maximums, thresholds, and limits.

use pob_core::mod_db::{ModStore, ModType};

use super::super::modlib::modifier;
use super::super::output::Poe1CalcOutput;
use super::super::setup::Env;
use super::cfg;

/// Maximum effect of an ailment in percent and the modifier that raises it.
const AILMENT_MAXIMUMS: [(&str, &str, f64); 5] = [
    ("Shock", "ShockMax", 50.0),
    ("Chill", "ChillMax", 30.0),
    ("Sap", "SapMax", 20.0),
    ("Scorch", "ScorchMax", 30.0),
    ("Brittle", "BrittleMax", 6.0),
];

/// Sets the stats that only compare or sum earlier stats and modifiers.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let db = &env.db;
    let sum = |name: &str| db.sum(ModType::Base, &[name], &cfg);
    let (life, mana) = (out.stat("Life"), out.stat("Mana"));
    out.set(
        "LowestAttribute",
        out.stat("Str").min(out.stat("Dex")).min(out.stat("Int")),
    );
    out.set(
        "LowestOfArmourAndEvasion",
        out.stat("Armour").min(out.stat("Evasion")),
    );
    out.set("LowestOfMaximumLifeAndMaximumMana", life.min(mana));
    out.set("MaximumLifeManaDifference", (life - mana).abs());
    out.set(
        "FullLifePercentage",
        100.0 * modifier(db, &cfg, &["FullLifePercentage"]),
    );
    out.set(
        "LowLifePercentage",
        50.0 * modifier(db, &cfg, &["LowLifePercentage"]),
    );
    out.set("EnemyCurseLimit", 1.0 + sum("EnemyCurseLimit"));
    out.set("Devotion", sum("Devotion"));
    out.set("ExtraPoints", sum("ExtraPoints"));
    out.set("TinctureLimit", 1.0 + sum("TinctureLimit"));
    for (name, modifier_name, base) in AILMENT_MAXIMUMS {
        out.set(&format!("Maximum{name}"), base + sum(modifier_name));
    }
    for kind in ["Attack", "Spell"] {
        let over = sum(&format!("{kind}DodgeChance")) - out.stat(&format!("{kind}DodgeChanceMax"));
        out.set(&format!("{kind}DodgeChanceOverCap"), over.max(0.0));
    }
}
