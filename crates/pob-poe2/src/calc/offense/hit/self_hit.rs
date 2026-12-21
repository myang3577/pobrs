//! Damage that a skill deals to the player on use (`selfHitHandlers` in `CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::constants::Poe2MiscConstants;

use super::super::hands::PassContext;
use crate::calc::output::CalcOutput;

const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];

fn is_elemental(kind: &str) -> bool {
    matches!(kind, "Lightning" | "Cold" | "Fire")
}

fn taken_shifts(db: &dyn ModStore, source_type: &str, cfg: &EvalConfig) -> ([f64; 5], f64) {
    let source_ele = is_elemental(source_type);
    let mut shifts = [0.0; 5];
    let mut total = 0.0;
    for (i, kind) in DAMAGE_TYPES.iter().enumerate() {
        let mut names = vec![
            format!("{source_type}DamageTakenAs{kind}"),
            format!("{source_type}DamageFromHitsTakenAs{kind}"),
        ];
        if source_ele {
            names.push(format!("ElementalDamageTakenAs{kind}"));
            names.push(format!("ElementalDamageFromHitsTakenAs{kind}"));
        }
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        shifts[i] = db.sum(ModType::Base, &refs, cfg);
        total += shifts[i];
    }
    (shifts, total)
}

fn taken_damage_mods(db: &dyn ModStore, kind: &str, cfg: &EvalConfig) -> f64 {
    let mut names = vec![
        "DamageTaken".to_owned(),
        format!("{kind}DamageTaken"),
        "DamageTakenWhenHit".to_owned(),
        format!("{kind}DamageTakenWhenHit"),
    ];
    if is_elemental(kind) {
        names.push("ElementalDamageTaken".to_owned());
        names.push("ElementalDamageTakenWhenHit".to_owned());
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let inc = db.sum(ModType::Inc, &refs, cfg);
    let more = db.more(&refs, cfg);
    ((1.0 + inc / 100.0) * more).max(0.0)
}

fn applied_armour_reduction(
    db: &dyn ModStore,
    out: &CalcOutput,
    kind: &str,
    damage: f64,
    (dr_max, armor_ratio): (f64, f64),
    cfg: &EvalConfig,
) -> f64 {
    let pct = |defense: &str| {
        if db.flag(&[&format!("{defense}DoesNotApplyTo{kind}DamageTaken")], cfg) {
            0.0
        } else {
            db.sum(
                ModType::Base,
                &[&format!("{defense}AppliesTo{kind}DamageTaken")],
                cfg,
            )
        }
    };
    let armour_pct = pct("Armour");
    let evasion_pct = pct("Evasion");
    let es_pct = pct("EnergyShield");
    if armour_pct <= 0.0 && evasion_pct <= 0.0 && es_pct <= 0.0 {
        return 0.0;
    }
    let eff_armour = out.number("Armour").unwrap_or(0.0) * armour_pct / 100.0
        * (1.0 + out.number("ArmourDefense").unwrap_or(0.0))
        + out.number("Evasion").unwrap_or(0.0) * evasion_pct / 100.0
        + out.number("EnergyShield").unwrap_or(0.0) * es_pct / 100.0;
    if eff_armour == 0.0 || damage == 0.0 {
        return 0.0;
    }
    (eff_armour / (eff_armour + armor_ratio * damage) * 100.0)
        .round()
        .min(dr_max)
}

fn combined_taken_mult(
    db: &dyn ModStore,
    out: &CalcOutput,
    kind: &str,
    damage: f64,
    (cfg, misc): (&EvalConfig, &Poe2MiscConstants),
) -> f64 {
    let reduction = if db.flag(&[&format!("SelfIgnoreBase{kind}DamageReduction")], cfg) {
        0.0
    } else {
        out.number(&format!("Base{kind}DamageReductionWhenHit"))
            .or_else(|| out.number(&format!("Base{kind}DamageReduction")))
            .unwrap_or(0.0)
    };
    let resist = if db.flag(&[&format!("SelfIgnore{kind}Resistance")], cfg) {
        0.0
    } else {
        out.number(&format!("{kind}ResistWhenHit"))
            .or_else(|| out.number(&format!("{kind}Resist")))
            .unwrap_or(0.0)
    };
    let dr_max = out
        .number(&format!("{kind}DamageReductionMax"))
        .unwrap_or(misc.damage_reduction_cap);
    let armour_reduct =
        applied_armour_reduction(db, out, kind, damage, (dr_max, misc.armor_ratio), cfg);
    let taken_mods = taken_damage_mods(db, kind, cfg);
    let res_mult = 1.0 - resist / 100.0;
    let reduct_mult = (1.0 - (armour_reduct + reduction).clamp(0.0, dr_max) / 100.0) * taken_mods;
    res_mult * reduct_mult
}

fn append_type_breakdown(
    lines: &mut Vec<String>,
    kind: &str,
    base_dmg: f64,
    taken_as: f64,
    combined_mult: f64,
) {
    let damage = base_dmg * taken_as;
    let final_damage = damage * combined_mult;
    lines.push(format!("{kind} Damage Taken"));
    if (taken_as - 1.0).abs() > f64::EPSILON {
        lines.push(format!(
            "^8=^7 {:.0}^8 (Base Damage)^7 * {taken_as:.2}^8 (Damage taken as {kind})",
            base_dmg.trunc()
        ));
    }
    if (combined_mult - 1.0).abs() > f64::EPSILON {
        lines.push(format!(
            "^8=^7 {:.0}^8 ({kind} Damage)^7 * {combined_mult:.4}^8 (Damage taken multi)",
            damage.trunc()
        ));
    }
    lines.push(format!(
        "^8=^7 {:.0}^8 ({kind} Damage taken)",
        final_damage.trunc()
    ));
    lines.push(String::new());
}

/// Applies damage-taken conversion, resistance, armor, and taken modifiers to a self-hit of
/// `source_type` (`calcs.applyDmgTakenConversion` in `CalcDefence.lua:369-428`).
fn apply_dmg_taken_conversion(
    db: &dyn ModStore,
    out: &CalcOutput,
    source_type: &str,
    base_dmg: f64,
    with_breakdown: bool,
    misc: &Poe2MiscConstants,
) -> (Vec<String>, f64) {
    let cfg = EvalConfig::default();
    let (shifts, total_taken_as) = taken_shifts(db, source_type, &cfg);
    let mut lines = Vec::new();
    let mut total_taken = 0.0;
    for (i, &kind) in DAMAGE_TYPES.iter().enumerate() {
        let taken_as = if kind == source_type {
            (1.0 - total_taken_as / 100.0).max(0.0)
        } else {
            shifts[i] / 100.0
        };
        if taken_as == 0.0 {
            continue;
        }
        let damage = base_dmg * taken_as;
        let combined_mult = combined_taken_mult(db, out, kind, damage, (&cfg, misc));
        total_taken += damage * combined_mult;
        if with_breakdown {
            append_type_breakdown(&mut lines, kind, base_dmg, taken_as, combined_mult);
        }
    }
    (lines, total_taken)
}

/// Computes `SelfHitDamage` (and its breakdown) for skills that hit the player on use.
pub(super) fn record(ctx: &PassContext<'_>, out: &mut CalcOutput) {
    let Some(&damage_per_flame) = ctx.setup.data.get("fireDamagePerFlame") else {
        return;
    };
    let flames = ctx
        .db
        .sum(
            ModType::Base,
            &["Multiplier:SacrificialFlame"],
            &EvalConfig::default(),
        )
        .max(1.0);
    let base_dmg = damage_per_flame * flames;
    let with_breakdown = out.breakdowns.is_some();
    let (mut lines, total_taken) =
        apply_dmg_taken_conversion(ctx.db, out, "Fire", base_dmg, with_breakdown, &ctx.env.misc);
    out.set("SelfHitDamage", total_taken);
    if let Some(b) = out.breakdown() {
        lines.insert(
            0,
            format!(
                "{:.0} ^8(base Fire damage)^7 * {:.0} ^8(Sacrificial Flames)^7 = {:.0} Fire damage",
                damage_per_flame.trunc(),
                flames.trunc(),
                base_dmg.trunc()
            ),
        );
        lines.insert(1, String::new());
        lines.push(format!(
            "Total Sacrificial Flame damage taken per use: {total_taken:.2}"
        ));
        lines.push(String::new());
        b.set("SelfHitDamage", lines);
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModDB, ModStore, ModType};

    use super::apply_dmg_taken_conversion;
    use crate::calc::output::CalcOutput;

    #[test]
    fn sacrificial_flame_self_hit_applies_fire_resistance_and_conversion()
    -> Result<(), serde_json::Error> {
        let constants = pob_fixtures::poe2_constants()?;
        let mut db = ModDB::new();
        db.add_mod(Mod::number("FireDamageTakenAsCold", ModType::Base, 50.0));
        let mut out = CalcOutput::default();
        out.set("FireResist", 75.0);
        out.set("ColdResist", 50.0);
        // 200 base fire damage: 100 Fire * 0.25 = 25, 100 Cold * 0.50 = 50 => 75 total.
        let (lines, total) =
            apply_dmg_taken_conversion(&db, &out, "Fire", 200.0, true, &constants.misc);
        assert!((total - 75.0).abs() < 1e-9, "got {total}");
        assert!(lines.iter().any(|l| l.contains("Fire Damage Taken")));
        assert!(lines.iter().any(|l| l.contains("Cold Damage Taken")));
        Ok(())
    }
}
