//! Damage reduction and the damage taken multiplier of hits (`CalcDefence.lua:2575-2697`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne};

/// The defences that count as armour against one damage type.
pub(in crate::calc) struct AppliedArmour {
    /// Percent of armour that applies.
    pub percent: f64,
    /// Armour that applies.
    pub from_armour: f64,
    /// Other defences that apply as armour: the name, the percent, and the amount.
    pub others: Vec<(&'static str, f64, f64)>,
    /// All defences that apply as armour.
    pub total: f64,
}

/// The mitigation of a hit of one damage type.
pub(in crate::calc) struct HitMitigation<'a> {
    pub damage_type: &'a str,
    /// Incoming damage of the type.
    pub damage: f64,
    pub armour: &'a AppliedArmour,
    /// Damage reduction from armour.
    pub armour_reduct: f64,
    /// Base damage reduction.
    pub reduction: f64,
    pub overwhelm: f64,
    pub reduct_mult: f64,
    pub resist: f64,
    pub pen: f64,
    pub res_mult: f64,
    pub flat: f64,
    pub taken_mult: f64,
    pub suppress_mult: f64,
    pub deflect_mult: f64,
    pub impale: f64,
    /// Damage taken over incoming damage.
    pub total_mult: f64,
}

impl HitMitigation<'_> {
    /// Whether to show the percent of armour that applies.
    fn partial_armour(&self) -> bool {
        let usual = if self.damage_type == "Physical" {
            100.0
        } else {
            0.0
        };
        ne(self.armour.percent, usual) && self.armour.percent > 0.0
    }

    fn only_armour(&self) -> bool {
        !ne(self.armour.from_armour, self.armour.total)
    }

    fn others(&self, lines: &mut Vec<String>) {
        for (source, percent, amount) in &self.armour.others {
            let label = if *source == "EnergyShield" {
                "Energy Shield"
            } else {
                source
            };
            lines.push(format!("{}% percent of {label} applies", d(*percent)));
            lines.push(format!("{label} contributing to reduction: {}", d(*amount)));
        }
        lines.push(format!(
            "Combined Defence used for reduction: {}",
            d(self.armour.total)
        ));
    }
}

/// `breakdown[damageType.."DamageReduction"]` (`CalcDefence.lua:2575-2610`).
pub(in crate::calc) fn damage_reduction(b: &mut Breakdowns, hit: &HitMitigation<'_>) {
    let name = hit.damage_type;
    let mut lines = Vec::new();
    if hit.armour_reduct != 0.0 {
        if hit.partial_armour() {
            lines.push(format!(
                "{}% percent of Armour applies",
                d(hit.armour.percent)
            ));
            lines.push(format!(
                "Armour contributing to reduction: {}",
                d(hit.armour.from_armour)
            ));
        }
        if hit.only_armour() {
            lines.push(format!("Reduction from Armour: {}%", d(hit.armour_reduct)));
        } else {
            hit.others(&mut lines);
            lines.push(format!(
                "Reduction from combined Defence: {}%",
                d(hit.armour_reduct)
            ));
        }
        if ne(hit.res_mult, 1.0) {
            lines.push(format!(
                "Enemy Hit Damage After Resistance: {} ^8(total incoming damage)",
                d(hit.damage * hit.res_mult)
            ));
        } else {
            lines.push(format!(
                "Enemy Hit Damage: {} ^8(total incoming damage)",
                d(hit.damage)
            ));
        }
    }
    if hit.reduction != 0.0 {
        lines.push(format!(
            "Base {name} Damage Reduction: {}%",
            d(hit.reduction)
        ));
    }
    if hit.overwhelm != 0.0 {
        lines.push(format!(
            "Enemy Overwhelm {name} Damage: {}%",
            d(hit.overwhelm)
        ));
    }
    let parts = [hit.armour_reduct, hit.reduction, hit.overwhelm]
        .iter()
        .filter(|value| **value != 0.0)
        .count();
    if parts >= 2 {
        lines.push(format!(
            "Total {name} Damage Reduction: {}%",
            d(100.0 - hit.reduct_mult * 100.0)
        ));
    }
    b.set(format!("{name}DamageReduction"), lines);
}

/// `breakdown[damageType.."TakenHitMult"]` (`CalcDefence.lua:2635-2686`).
pub(in crate::calc) fn taken_hit_mult(b: &mut Breakdowns, hit: &HitMitigation<'_>) {
    let mut lines = reduction_lines(hit);
    resistance_lines(hit, &mut lines);
    if ne(hit.res_mult, 1.0) && ne(hit.reduct_mult, 1.0) {
        lines.push(format!(
            "{} x {} = {}",
            f(hit.res_mult, 2),
            f(hit.reduct_mult, 2),
            f(hit.res_mult * hit.reduct_mult, 3)
        ));
    }
    if hit.flat != 0.0 {
        lines.push(format!("+ Flat: {}", d(hit.flat)));
    }
    let factors = [
        ("Taken", hit.taken_mult),
        ("Spell Suppression", hit.suppress_mult),
        ("Deflection", hit.deflect_mult),
    ];
    for (label, value) in factors {
        if ne(value, 1.0) {
            lines.push(format!("x {label}: {}", f(value, 3)));
        }
    }
    if hit.impale != 0.0 {
        lines.push(format!("+ Impale: {}", f(hit.impale, 1)));
    }
    let after_reduction = hit.taken_mult * hit.suppress_mult * hit.deflect_mult;
    if hit.flat != 0.0 || ne(after_reduction, 1.0) || hit.impale != 0.0 {
        lines.push(format!("= {}", f(hit.total_mult, 3)));
    }
    b.set(format!("{}TakenHitMult", hit.damage_type), lines);
}

fn reduction_lines(hit: &HitMitigation<'_>) -> Vec<String> {
    let name = hit.damage_type;
    let mut lines = Vec::new();
    if hit.reduction != 0.0 {
        lines.push(format!(
            "Base {name} Damage Taken: {}",
            f(1.0 - hit.reduction / 100.0, 2)
        ));
    }
    if hit.armour_reduct != 0.0 {
        if hit.partial_armour() {
            lines.push(format!(
                "{}% percent of Armour applies",
                d(hit.armour.percent)
            ));
        }
        if hit.only_armour() {
            lines.push(format!(
                "Reduction from Armour: {}",
                f(1.0 - hit.armour_reduct / 100.0, 2)
            ));
        } else {
            if hit.armour.from_armour > 0.0 {
                lines.push(format!(
                    "Armour contributing to reduction: {}",
                    d(hit.armour.from_armour)
                ));
            }
            hit.others(&mut lines);
            lines.push(format!(
                "Reduction from combined Defence: {}",
                f(1.0 - hit.armour_reduct / 100.0, 2)
            ));
        }
    }
    if hit.overwhelm != 0.0 {
        lines.push(format!(
            "+ Enemy Overwhelm {name} Damage: {}",
            f(hit.overwhelm / 100.0, 2)
        ));
    }
    if hit.reduction != 0.0 || hit.armour_reduct != 0.0 || hit.overwhelm != 0.0 {
        lines.push(format!("= {}", f(hit.reduct_mult, 2)));
    }
    lines
}

fn resistance_lines(hit: &HitMitigation<'_>, lines: &mut Vec<String>) {
    if hit.resist != 0.0 {
        lines.push(format!("Resistance: {}", f(1.0 - hit.resist / 100.0, 2)));
    }
    if hit.pen != 0.0 {
        lines.push(format!("+ Enemy Pen: {}", f(hit.pen / 100.0, 2)));
    }
    if hit.resist <= 0.0 && hit.pen != 0.0 {
        lines.push(format!(
            "= {} ^8(Negative resistance unaffected by penetration)",
            f(hit.res_mult, 2)
        ));
    } else if hit.resist - hit.pen < 0.0 {
        lines.push(format!(
            "= {} ^8(Penetration cannot bring resistances below 0)",
            f(hit.res_mult, 2)
        ));
    } else if hit.resist != 0.0 {
        lines.push(format!("= {}", f(hit.res_mult, 2)));
    }
}
