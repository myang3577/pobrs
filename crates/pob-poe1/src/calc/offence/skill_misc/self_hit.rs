//! Damage that a skill deals to the player (`SelfHitDamage`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::modlib::round;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::weapon::{DAMAGE_TYPES, is_elemental};

/// Sets the damage that the Trauma stacks of the skill deal to the player.
pub(super) fn calculate(db: &dyn ModStore, out: &mut Poe1CalcOutput) {
    let global = EvalConfig::default();
    if !db.flag(&["HasTrauma"], &global) {
        return;
    }
    let sum = |name: &str| db.sum(ModType::Base, &[name], &global);
    let damage = sum("TraumaSelfDamageTakenLife") * sum("Multiplier:TraumaStacks").max(1.0);
    let taken = taken_from_hit(db, out, "Physical", damage);
    out.set("SelfHitDamage", taken);
}

/// Damage taken from a hit of one type, some of which is taken as other types
/// (`calcs.applyDmgTakenConversion`).
fn taken_from_hit(db: &dyn ModStore, out: &Poe1CalcOutput, source: &str, damage: f64) -> f64 {
    let global = EvalConfig::default();
    let shifted = DAMAGE_TYPES.map(|kind| {
        let mut names = vec![
            format!("{source}DamageTakenAs{kind}"),
            format!("{source}DamageFromHitsTakenAs{kind}"),
        ];
        if is_elemental(source) {
            names.push(format!("ElementalDamageTakenAs{kind}"));
            names.push(format!("ElementalDamageFromHitsTakenAs{kind}"));
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        db.sum(ModType::Base, &names, &global) / 100.0
    });
    let total: f64 = shifted.iter().sum();
    DAMAGE_TYPES
        .iter()
        .zip(shifted)
        .map(|(kind, share)| {
            let share = if *kind == source {
                (1.0 - total).max(0.0)
            } else {
                share
            };
            damage * share * taken_multiplier(db, out, kind, damage * share)
        })
        .sum()
}

/// Part of a hit of one type that the player takes.
fn taken_multiplier(db: &dyn ModStore, out: &Poe1CalcOutput, kind: &str, damage: f64) -> f64 {
    let global = EvalConfig::default();
    let mut names = vec![
        "DamageTaken".to_owned(),
        "DamageTakenWhenHit".to_owned(),
        format!("{kind}DamageTaken"),
        format!("{kind}DamageTakenWhenHit"),
    ];
    if is_elemental(kind) {
        names.push("ElementalDamageTaken".to_owned());
        names.push("ElementalDamageTakenWhenHit".to_owned());
    }
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let taken = (1.0 + db.sum(ModType::Inc, &names, &global) / 100.0) * db.more(&names, &global);
    let when_hit = |stat: &str, base: &str| {
        let stats = &out.stats;
        let value = stats.get(stat).or_else(|| stats.get(base));
        value.copied().unwrap_or(0.0)
    };
    let flag = |name: String| db.flag(&[&name], &global);
    let resist = if flag(format!("SelfIgnore{kind}Resistance")) {
        0.0
    } else {
        when_hit(&format!("{kind}ResistWhenHit"), &format!("{kind}Resist"))
    };
    let reduction = if flag(format!("SelfIgnoreBase{kind}DamageReduction")) {
        0.0
    } else {
        when_hit(
            &format!("Base{kind}DamageReductionWhenHit"),
            &format!("Base{kind}DamageReduction"),
        )
    };
    let resisted = 1.0 - resist / 100.0;
    let cap = out.stat("DamageReductionMax");
    let applies = if flag(format!("ArmourDoesNotApplyTo{kind}DamageTaken")) {
        0.0
    } else {
        let name = format!("ArmourAppliesTo{kind}DamageTaken");
        db.sum(ModType::Base, &[&name], &global).min(100.0)
    };
    let armour = out.stat("Armour") * applies / 100.0 * (1.0 + out.stat("ArmourDefense"));
    let from_armour = if armour > 0.0 && damage > 0.0 {
        round(armour / (armour + damage * resisted * 5.0) * 100.0).min(cap)
    } else {
        0.0
    };
    let reduced = (from_armour + reduction).min(cap).max(0.0);
    resisted * (1.0 - reduced / 100.0) * taken.max(0.0)
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};

    use super::{Poe1CalcOutput, calculate};

    /// Damage that a player with one Trauma stack and these modifiers takes.
    fn self_hit(mods: &[(&str, f64)], flags: &[&str], stats: &[(&str, f64)]) -> f64 {
        let mut db = ModDB::new();
        for name in ["HasTrauma"].iter().chain(flags) {
            db.add_mod(Mod::flag(name));
        }
        for (name, value) in mods {
            db.add_mod(Mod::number(name, ModType::Base, *value));
        }
        let mut out = Poe1CalcOutput::default();
        out.set("DamageReductionMax", 90.0);
        for (name, value) in stats {
            out.set(name, *value);
        }
        calculate(&db, &mut out);
        out.stat("SelfHitDamage")
    }

    #[test]
    fn trauma_damage_uses_the_physical_mitigation_of_the_player() {
        let mods = [
            ("TraumaSelfDamageTakenLife", 100.0),
            ("Multiplier:TraumaStacks", 2.0),
            ("PhysicalDamageTakenAsFire", 50.0),
        ];
        let stats = [("BasePhysicalDamageReduction", 20.0), ("FireResist", 75.0)];
        // Half of 200 damage is physical and takes 20% less. The other half is fire.
        assert!((self_hit(&mods, &[], &stats) - (80.0 + 25.0)).abs() < 1e-9);
        let ignored = [
            "SelfIgnoreBasePhysicalDamageReduction",
            "SelfIgnoreFireResistance",
        ];
        assert!((self_hit(&mods, &ignored, &stats) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn trauma_damage_ignores_armour_that_does_not_apply_to_physical_damage() {
        let mods = [
            ("TraumaSelfDamageTakenLife", 200.0),
            ("ArmourAppliesToPhysicalDamageTaken", 100.0),
            ("ArmourAppliesToFireDamageTaken", 100.0),
        ];
        // 2000 armour reduces 200 damage by 2000 / (2000 + 5 * 200) = 67%.
        let stats = [("Armour", 2000.0)];
        assert!((self_hit(&mods, &[], &stats) - 66.0).abs() < 1e-9);
        // Transcendence
        let flags = ["ArmourDoesNotApplyToPhysicalDamageTaken"];
        assert!((self_hit(&mods, &flags, &stats) - 200.0).abs() < 1e-9);
    }
}
