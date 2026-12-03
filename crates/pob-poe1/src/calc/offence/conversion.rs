//! Damage conversion and gain-as-extra (`buildConversionTable` in `CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::super::modlib::round;
use super::super::weapon::DAMAGE_TYPES;

const ELEMENTAL: [&str; 3] = ["Lightning", "Cold", "Fire"];
const CHAOS: usize = 4;

/// Share of each damage type that ends up in each later type, and the share that stays.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct ConversionTable {
    /// `to[source][destination]`: converted and gained fraction.
    pub(super) to: [[f64; 5]; 5],
    /// Fraction of the source damage that is not converted.
    pub(super) kept: [f64; 5],
}

fn sum(db: &dyn ModStore, cfg: &EvalConfig, names: &[String]) -> f64 {
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    db.sum(ModType::Base, &names, cfg).max(0.0)
}

/// Names of the modifiers that convert (`ConvertTo`) or gain (`GainAs`) damage.
fn names(source: &str, dest: &str, verb: &str) -> Vec<String> {
    let mut list = vec![format!("{source}Damage{verb}{dest}")];
    if ELEMENTAL.contains(&source) {
        list.push(format!("ElementalDamage{verb}{dest}"));
    }
    if source != "Chaos" {
        list.push(format!("NonChaosDamage{verb}{dest}"));
    }
    list
}

/// Scales conversion down to 100%. Skill conversion takes priority over global conversion.
fn limit(global: &mut [f64; 5], skill: &mut [f64; 5]) {
    let skill_total: f64 = skill.iter().sum();
    let global_total: f64 = global.iter().sum();
    if skill_total > 100.0 {
        let factor = 100.0 / skill_total;
        for value in skill.iter_mut() {
            *value *= factor;
        }
        *global = [0.0; 5];
    } else if global_total + skill_total > 100.0 {
        let factor = (100.0 - skill_total) / global_total;
        for value in global.iter_mut() {
            *value *= factor;
        }
    }
}

impl ConversionTable {
    /// Builds the table from the skill modifiers.
    pub(super) fn build(db: &dyn ModStore, cfg: &EvalConfig) -> Self {
        let mut table = Self {
            kept: [1.0; 5],
            ..Self::default()
        };
        for (i, source) in DAMAGE_TYPES.iter().enumerate().take(CHAOS) {
            let (mut global, mut skill, mut gain) = ([0.0; 5], [0.0; 5], [0.0; 5]);
            for (j, dest) in DAMAGE_TYPES.iter().enumerate().skip(i + 1) {
                global[j] = sum(db, cfg, &names(source, dest, "ConvertTo"));
                skill[j] = sum(db, cfg, &[format!("Skill{source}DamageConvertTo{dest}")]);
                gain[j] = sum(db, cfg, &names(source, dest, "GainAs"));
            }
            limit(&mut global, &mut skill);
            let mut converted = 0.0;
            for j in (i + 1)..5 {
                let conversion = round(global[j] + skill[j]);
                table.to[i][j] = (conversion + gain[j]) / 100.0;
                converted += conversion;
            }
            table.kept[i] = 1.0 - (converted / 100.0).min(1.0);
        }
        table
    }
}
