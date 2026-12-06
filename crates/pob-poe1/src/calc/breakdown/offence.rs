//! Formula inputs for the selected skill and Full DPS.

use pob_core::BreakdownUnit::{Multiplier, Number, PerSecond};
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use crate::calc::offence::dot_cfg_for;
use crate::calc::output::Poe1CalcOutput;

pub(super) fn is_offence(key: &str) -> bool {
    matches!(
        key,
        "Speed"
            | "CritChance"
            | "CritMultiplier"
            | "Accuracy"
            | "AverageDamage"
            | "TotalDPS"
            | "HitChance"
            | "AccuracyHitChance"
            | "AverageHit"
            | "CombinedDPS"
            | "FullDPS"
            | "TotalDotDPS"
            | "IgniteDPS"
            | "BleedDPS"
            | "PoisonDPS"
            | "TotalPoisonDPS"
            | "ImpaleDPS"
    )
}

pub(super) fn capture_output(b: &mut StatBreakdown, out: &Poe1CalcOutput) {
    let get = |key: &str| out.stats.get(key).copied();
    match b.stat_key.as_str() {
        "FullDPS" => b.add_full_dps_components(&out.full_dps_skills),
        "TotalDotDPS" => {
            b.add_stat_components(
                get,
                &[
                    ("TotalDot", "Skill DoT", PerSecond),
                    ("TotalPoisonDPS", "Stacked poison", PerSecond),
                    ("IgniteDPS", "Ignite", PerSecond),
                    ("BleedDPS", "Bleed", PerSecond),
                ],
            );
            let ground = out
                .stat("BurningGroundDPS")
                .max(out.stat("MirageBurningGroundDPS"));
            b.add_components(&[
                ("Burning ground", ground, PerSecond),
                ("DoT cap", crate::calc::offence::DOT_DPS_CAP, PerSecond),
            ]);
        }
        "IgniteDPS" => capture_ailment(b, out, "Ignite"),
        "BleedDPS" => capture_ailment(b, out, "Bleed"),
        "PoisonDPS" => capture_ailment(b, out, "Poison"),
        "TotalPoisonDPS" => {
            b.add_stat_components(
                get,
                &[
                    ("PoisonDPS", "DPS per poison", PerSecond),
                    ("PoisonStacks", "Expected poison stacks", Number),
                ],
            );
            b.add_components(&[("DoT cap", crate::calc::offence::DOT_DPS_CAP, PerSecond)]);
        }
        "ImpaleDPS" => b.add_stat_components(
            get,
            &[
                (
                    "impaleStoredHitAvg",
                    "Average physical hit before mitigation",
                    Number,
                ),
                ("ImpaleModifier", "Impale effect on hit damage", Multiplier),
                ("HitChance", "Hit chance", pob_core::BreakdownUnit::Percent),
            ],
        ),
        _ => {}
    }
}

fn capture_ailment(b: &mut StatBreakdown, out: &Poe1CalcOutput, ailment: &str) {
    b.add_stat_components(
        |key| out.stats.get(key).copied(),
        &[
            (&format!("{ailment}Duration"), "Duration in seconds", Number),
            (
                &format!("{ailment}Chance"),
                "Application chance",
                pob_core::BreakdownUnit::Percent,
            ),
        ],
    );
    if out.stat(&format!("{ailment}DPS")) == 0.0 && b.components.is_empty() {
        b.add_components(&[("Counted ailment DPS", 0.0, PerSecond)]);
    }
}

pub(in crate::calc) fn capture_combined(
    b: &mut StatBreakdown,
    (hit, impale, dot, cull): (f64, f64, f64, f64),
    mirage: Option<f64>,
) {
    b.add_components(&[
        ("Hit DPS", hit, PerSecond),
        ("Impale DPS", impale, PerSecond),
        ("Damage over time", dot, PerSecond),
        ("Culling multiplier", cull, Multiplier),
    ]);
    if let Some(dps) = mirage {
        b.add_components(&[("Mirage DPS counted in Combined DPS", dps, PerSecond)]);
    }
}

pub(in crate::calc) struct AilmentOutput<'a> {
    pub out: &'a mut Poe1CalcOutput,
    pub breakdown: Option<&'a mut StatBreakdown>,
}

impl AilmentOutput<'_> {
    pub(in crate::calc) fn for_stat(&mut self, key: &str) -> AilmentOutput<'_> {
        AilmentOutput {
            out: self.out,
            breakdown: self.breakdown.as_deref_mut().filter(|b| b.stat_key == key),
        }
    }
}

pub(in crate::calc) fn capture_ailment_modifiers(
    b: &mut StatBreakdown,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) {
    let (ailment, keyword, specific, rates): (_, _, _, &[_]) = match b.stat_key.as_str() {
        "IgniteDPS" => (
            "Ignite",
            KeywordFlags::IGNITE | KeywordFlags::FIRE_DOT,
            "FireDotMultiplier",
            &["IgniteBurnFaster", "IgniteBurnSlower"],
        ),
        "BleedDPS" => (
            "Bleed",
            KeywordFlags::BLEED | KeywordFlags::PHYSICAL_DOT,
            "PhysicalDotMultiplier",
            &["BleedFaster"],
        ),
        "PoisonDPS" | "TotalPoisonDPS" => (
            "Poison",
            KeywordFlags::POISON | KeywordFlags::CHAOS_DOT,
            "ChaosDotMultiplier",
            &["PoisonFaster"],
        ),
        "ImpaleDPS" => {
            b.add_entries(
                db,
                ModType::Base,
                &[
                    "ImpaleChance",
                    "ImpaleStacksMax",
                    "EnemyImpalePhysicalDamageReduction",
                ],
                cfg,
            );
            b.add_scaling_entries(db, &["ImpaleEffect", "ImpaleEffectOnBleed"], cfg);
            return;
        }
        _ => return,
    };
    b.add_scaling_entries(db, rates, cfg);
    let crit = dot_cfg_for(cfg, keyword, true);
    b.add_scaling_entries(db, &["AilmentEffect"], &crit);
    b.add_entries(db, ModType::Base, &[&format!("{ailment}Chance")], cfg);
    for critical in [false, true] {
        let dot_cfg = dot_cfg_for(cfg, keyword, critical);
        b.add_entries(db, ModType::Base, &["DotMultiplier", specific], &dot_cfg);
        b.add_entries(db, ModType::Override, &["DotMultiplier"], &dot_cfg);
    }
}
