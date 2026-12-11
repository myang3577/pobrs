//! Ancestral Boosts of attacks: Fist of War, Ancestral Call, and Ancestral Empowerment
//! (`CalcOffence.lua:3490-3573` and `3834-3950`). The more damage of a boost is only an output,
//! because upstream does not apply it to the hits of the weapons.

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModTag, ModType, MultiplierTag};

use super::super::PassContext;
use super::mod_mult_full;
use crate::calc::output::CalcOutput;
use crate::calc::skill::skill_type_id;

/// Percent of slams that Ancestral Empowerment boosts.
const EMPOWERMENT_UPTIME: f64 = 50.0;

/// A source of Ancestral Boosts, with the percent of attacks that it boosts.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Boost {
    name: &'static str,
    uptime: f64,
}

/// The Ancestral Boosts of one attack pass.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct AncestralBoosts {
    fist_of_war_cooldown: f64,
    ancestral_call_cooldown: f64,
    /// Fist of War, when Ancestral Empowerment includes its uptime.
    included: Option<Boost>,
    slam: Option<Boost>,
    strike: Option<Boost>,
    /// More damage of a boosted attack, as a fraction.
    more_damage: f64,
    uptime: f64,
    increased_damage: f64,
    increased_area: f64,
    /// `calcLib.mod` of the boosted attack damage (`BoostedAttackAvgDmg`).
    average_damage: f64,
    max_hit: bool,
}

/// Modifiers that every character has for boosted attacks (`CalcSetup.lua:1035-1039`).
pub(in crate::calc) fn base_mods() -> Vec<Mod> {
    let boosted = || ModTag::condition("AncestrallyBoosted");
    let effect = || {
        ModTag::Multiplier(MultiplierTag {
            var: "AncestralBoostEffect".to_owned(),
            ..MultiplierTag::default()
        })
    };
    let slam = |neg| ModTag::SkillType {
        skill_type: skill_type_id("Slam"),
        neg,
    };
    let scaled = |name: &str, kind, value, neg| {
        Mod::number(name, kind, value)
            .with_tag(effect())
            .with_tag(slam(neg))
            .with_tag(boosted())
    };
    vec![
        Mod::number("Multiplier:AncestralBoostEffect", ModType::Base, 1.0).with_tag(boosted()),
        scaled("AncestralBoostMoreDamage", ModType::Base, 30.0, false),
        scaled("AncestralBoostAreaOfEffect", ModType::Inc, 25.0, false),
        scaled("AdditionalStrikeTarget", ModType::Base, 2.0, true),
        Mod::flag("Condition:Empowered").with_tag(boosted()),
    ]
}

/// Calculates the boosts of an attack pass. `speed` is the combined attack rate of all hands.
pub(super) fn ancestral_boosts(
    ctx: &PassContext<'_>,
    cfg: &EvalConfig,
    speed: f64,
) -> AncestralBoosts {
    let has_type = |name: &str| ctx.setup.types.contains(name);
    let base = |name: &str| ctx.db.sum(ModType::Base, &[name], cfg);
    let inc = |name: &str| ctx.db.sum(ModType::Inc, &[name], cfg);
    let flag = |name: &str| ctx.db.flag(&[name], cfg);
    let by_player = !has_type("Vaal") && !has_type("OtherThingUsesSkill");
    let is_slam = by_player && has_type("Slam");
    let boost = |name, cooldown: f64| Boost {
        name,
        uptime: (1.0 / speed / cooldown).min(1.0) * 100.0,
    };
    let fist_of_war_cooldown = base("FistOfWarCooldown");
    let fist_of_war =
        (is_slam && fist_of_war_cooldown != 0.0).then(|| boost("FistOfWar", fist_of_war_cooldown));
    let (included, slam) = match fist_of_war {
        Some(fist) if flag("AncestralEmpowerment") => {
            let combined = Boost {
                name: "AncestralEmpowermentCombined",
                uptime: (EMPOWERMENT_UPTIME + fist.uptime).min(100.0),
            };
            (Some(fist), Some(combined))
        }
        None if is_slam && flag("AncestralEmpowerment") => {
            let empowerment = Boost {
                name: "AncestralEmpowerment",
                uptime: EMPOWERMENT_UPTIME,
            };
            (None, Some(empowerment))
        }
        fist => (None, fist),
    };
    let ancestral_call_cooldown = base("AncestralCallCooldown");
    let strike = (by_player && ancestral_call_cooldown != 0.0 && !has_type("Channel"))
        .then(|| boost("AncestralCall", ancestral_call_cooldown));
    let uptime = if flag("MaxBoostedUptimeRatio") {
        100.0
    } else {
        let uptimes = [slam, strike].into_iter().flatten().map(|b| b.uptime);
        uptimes.fold(0.0, f64::max)
    };
    AncestralBoosts {
        fist_of_war_cooldown,
        ancestral_call_cooldown,
        included,
        slam,
        strike,
        more_damage: base("AncestralBoostMoreDamage") / 100.0,
        uptime,
        increased_damage: inc("AncestralBoostDamage"),
        increased_area: inc("AncestralBoostAreaOfEffect"),
        average_damage: mod_mult_full(ctx.db, cfg, &["AncestralBoostDamage"]),
        max_hit: flag("Condition:WarcryMaxHit"),
    }
}

impl AncestralBoosts {
    /// Percent of attacks that are boosted.
    pub(super) const fn uptime(&self) -> f64 {
        self.uptime
    }

    /// The modifiers of boosted attacks, scaled by the uptime.
    pub(super) fn mods(&self) -> Vec<Mod> {
        if self.uptime <= 0.0 {
            return Vec::new();
        }
        let scale = if self.max_hit {
            1.0
        } else {
            self.uptime / 100.0
        };
        let source = "Uptime Scaled Ancestrally Boosted Attacks";
        vec![
            Mod::number("Damage", ModType::Inc, self.increased_damage * scale)
                .with_flags(ModFlags::ATTACK)
                .with_source(source),
            Mod::number("AreaOfEffect", ModType::Inc, self.increased_area * scale)
                .with_source(source),
        ]
    }

    fn record_boost(&self, boost: Boost, out: &mut CalcOutput) -> f64 {
        let (name, more) = (boost.name, self.more_damage);
        let average = 1.0 + more * boost.uptime / 100.0;
        let effect = if self.max_hit { 1.0 + more } else { average };
        out.set_flag("CreateWarcryOffensiveCalcSection", true);
        out.set(&format!("{name}DamageMultiplier"), more);
        out.set(&format!("{name}UptimeRatio"), boost.uptime);
        out.set(&format!("Avg{name}Damage"), more);
        out.set(&format!("Avg{name}DamageEffect"), average);
        out.set(&format!("Max{name}DamageEffect"), 1.0 + more);
        out.set(&format!("{name}DamageEffect"), effect);
        average
    }

    pub(super) fn record(&self, out: &mut CalcOutput) {
        out.set("FistOfWarCooldown", self.fist_of_war_cooldown);
        out.set("AncestralCallCooldown", self.ancestral_call_cooldown);
        if let Some(boost) = self.included {
            self.record_boost(boost, out);
            out.set("AncestralEmpowermentDamageMultiplier", self.more_damage);
        }
        let (mut average, mut highest) = (1.0, 1.0);
        for boost in [self.slam, self.strike].into_iter().flatten() {
            average *= self.record_boost(boost, out);
            highest *= 1.0 + self.more_damage;
        }
        out.set("TheoreticalOffensiveWarcryEffect", average);
        out.set("TheoreticalMaxOffensiveWarcryEffect", highest);
        out.set("BoostedAttackUptimeRatio", self.uptime);
        if self.uptime > 0.0 {
            out.set("BoostedAttackAvgDmg", self.average_damage);
            out.set(
                "BoostedAttackHitEffect",
                self.average_damage * self.uptime / 100.0,
            );
            out.set("BoostedAttackMaxHitEffect", self.average_damage);
            out.set_flag("BoostedAttackUptimeRatioCalculated", true);
        }
    }
}
