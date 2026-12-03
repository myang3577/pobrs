//! Guaranteed Chill and Shock sources of active skills (`CalcPerform.lua:1430-1472`, `:3478`):
//! Summon Skitterbots, Shocked Ground, and chilling skills.

use std::collections::BTreeSet;

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType};

use super::gems::GemEffect;
use crate::calc::modlib::modifier;

/// `data.nonDamagingAilment` default effects.
const CHILL_DEFAULT: f64 = 10.0;
const SHOCK_DEFAULT: f64 = 15.0;
const SCORCH_DEFAULT: f64 = 10.0;

/// Modifiers that skills add to the player and to the enemy.
#[derive(Default)]
pub(super) struct AilmentSources {
    pub(super) player: Vec<Mod>,
    pub(super) enemy: Vec<Mod>,
}

/// Collects the guaranteed non-damaging ailment sources of one active skill.
pub(super) fn collect(
    sources: &mut AilmentSources,
    active: &GemEffect<'_>,
    types: &BTreeSet<String>,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
) {
    let name = active.skill.name.as_str();
    if matches!(name, "Vaal Lightning Trap" | "Shock Ground") {
        shocked_ground(sources, skill_db, cfg);
    }
    if name == "Summon Skitterbots" {
        skitterbots(sources, name, skill_db, cfg);
        return;
    }
    let guaranteed_flag = active
        .skill
        .stat_sets
        .first()
        .is_some_and(|set| set.base_flags.iter().any(|f| f == "guaranteedChill"));
    let can_chill = !skill_db.flag(&["CannotChill"], cfg);
    if guaranteed_flag
        || types.contains("ChillingArea")
        || (types.contains("NonHitChill") && can_chill)
    {
        let effect = CHILL_DEFAULT * modifier(skill_db, cfg, &["EnemyChillEffect"]);
        sources.guaranteed(name, "Chill", "Chilled", effect);
    }
}

fn shocked_ground(sources: &mut AilmentSources, db: &ModDB<'_>, cfg: &EvalConfig) {
    let base = db.sum(ModType::Base, &["ShockedGroundEffect"], cfg);
    let effect = base * (1.0 + db.sum(ModType::Inc, &["EnemyShockEffect"], cfg) / 100.0);
    let on_ground = ModTag::ActorCondition {
        actor: Some("enemy".to_owned()),
        var: Some("OnShockedGround".to_owned()),
        neg: false,
    };
    sources.player.push(
        Mod::number("ShockOverride", ModType::Base, effect)
            .with_source("Shocked Ground")
            .with_tag(on_ground),
    );
}

fn skitterbots(sources: &mut AilmentSources, name: &str, db: &ModDB<'_>, cfg: &EvalConfig) {
    let bot_inc = db.sum(ModType::Inc, &["SkitterbotAilmentEffect"], cfg);
    let skill_cfg = EvalConfig {
        source: Some("Skill".to_owned()),
        ..EvalConfig::default()
    };
    let affect_player = db.flag(&["SkitterbotAffectPlayer"], cfg);
    let kinds = [
        ("Shock", "Shocked", SHOCK_DEFAULT, "SkitterbotsCannotShock"),
        ("Chill", "Chilled", CHILL_DEFAULT, "SkitterbotsCannotChill"),
    ];
    for (ailment, condition, default, blocked) in kinds {
        if db.flag(&[blocked], cfg) {
            continue;
        }
        let own = db.sum(
            ModType::Inc,
            &[&format!("Enemy{ailment}Effect")],
            &skill_cfg,
        );
        let effect = default * (1.0 + (own + bot_inc) / 100.0);
        sources.skitterbot(name, ailment, condition, effect, affect_player);
        if ailment == "Chill" && skill_data_bonechill(db, cfg) {
            sources
                .player
                .push(Mod::flag("SkitterbotBonechill").with_source(name));
        }
    }
    if db.flag(&["ScorchingSkitterbot"], cfg) {
        let own = db.sum(ModType::Inc, &["EnemyScorchEffect"], &skill_cfg);
        let effect = SCORCH_DEFAULT * (1.0 + (own + bot_inc) / 100.0);
        sources.skitterbot(name, "Scorch", "Scorched", effect, affect_player);
    }
}

fn skill_data_bonechill(db: &ModDB<'_>, cfg: &EvalConfig) -> bool {
    crate::calc::modlib::skill_data_flag(db, cfg, "supportBonechill")
}

impl AilmentSources {
    /// A guaranteed source that applies after buffs (`guaranteedChillSkills`).
    fn guaranteed(&mut self, name: &str, ailment: &str, condition: &str, effect: f64) {
        self.player.push(
            Mod::number(&format!("{ailment}Override"), ModType::Base, effect).with_source(name),
        );
        self.enemy
            .push(Mod::flag(&format!("Condition:{condition}")).with_source(name));
    }

    fn skitterbot(
        &mut self,
        name: &str,
        ailment: &str,
        condition: &str,
        effect: f64,
        affect_player: bool,
    ) {
        self.guaranteed(name, ailment, condition, effect);
        if affect_player {
            self.player.push(Mod::flag(ailment).with_source(name));
            self.player.push(
                Mod::number(&format!("Self{ailment}Override"), ModType::Base, effect)
                    .with_source(name),
            );
        }
    }
}
