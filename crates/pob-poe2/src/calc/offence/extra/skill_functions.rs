//! Skills whose data depends on their modifiers: the stages of multi-stage skills, the
//! `preDamageFunc` of `Data/Skills` upstream, and corpse explosions.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};

use super::projectiles::projectile_count;
use crate::calc::skill::{MainSkill, SkillSetup};

/// Skills whose hit time and channel time are `channelPercentOfAttackTime` of their attack time.
/// Other skills with that stat, such as Plasma Blast, keep their normal hit rate.
const CHANNEL_PERCENT_SKILLS: [&str; 3] =
    ["SnipePlayer", "GatheringStormPlayer", "PerfectStrikePlayer"];
/// Skills that channel for one attack time for each stage, and hit when the channel ends.
const HIT_AFTER_STAGES_SKILLS: [&str; 2] = ["DetonatingArrowPlayer", "SuperchargedSlamPlayer"];
/// Skills that channel for one use time for each stage, and hit at their normal rate.
const CHANNEL_STAGES_SKILLS: [&str; 3] =
    ["TemperWeaponPlayer", "FlameblastPlayer", "IncineratePlayer"];

/// Highest number of stages of a multi-stage skill.
pub(in crate::calc::offence) fn max_stages(
    main: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
) -> Option<f64> {
    let name = format!("Multiplier:{}MaxStages", main.skill.name.replace(' ', ""));
    let stages = db.sum(ModType::Base, &[&name], cfg);
    (stages > 0.0).then_some(stages)
}

/// Applies the stage multipliers of a multi-stage skill (`CalcActiveSkill.lua:890-900`), with
/// stage 1 when the build has no `skillStageCount`. Returns the stage.
fn apply_stages(
    main: &MainSkill<'_>,
    base_db: &mut ModDB<'_>,
    base_cfg: &EvalConfig,
) -> Option<f64> {
    let skill_tag = main.skill.name.replace(' ', "");
    let max_stages = max_stages(main, base_db, base_cfg)?;
    let saved = main
        .gem
        .and_then(|g| g.skill_stage_count)
        .map_or(1.0, f64::from);
    let raw_stage = saved.max(
        1.0 + base_db.sum(
            ModType::Base,
            &[&format!("Multiplier:{skill_tag}MinimumStage")],
            base_cfg,
        ),
    );
    if raw_stage <= 0.0 {
        return None;
    }
    let stage = raw_stage.min(max_stages);
    base_db
        .state
        .set_multiplier(&format!("{skill_tag}Stage"), stage);
    base_db.state.set_multiplier(
        &format!("{skill_tag}StageAfterFirst"),
        (raw_stage - 1.0).clamp(0.0, (max_stages - 1.0).max(0.0)),
    );
    Some(stage)
}

/// Sets the mana that a skill which consumes a part of the current mana has, in percent. Without
/// the option, the mana is full (`ConfigOptions.lua:117`).
fn apply_current_mana(db: &mut ModDB<'_>, setup: &SkillSetup) {
    let name = "Multiplier:CurrentManaPercentage";
    let cfg = EvalConfig::default();
    if setup.data.contains_key("currentManaPercentage")
        && db.get_multiplier("CurrentManaPercentage", &cfg) == 0.0
    {
        db.add_mod(Mod::number(name, ModType::Base, 100.0).with_source("Config"));
    }
}

/// Applies the stages and the `preDamageFunc` of a skill.
pub(in crate::calc::offence) fn apply_skill_functions(
    main: &MainSkill<'_>,
    base_db: &mut ModDB<'_>,
    base_cfg: &EvalConfig,
    setup: &mut SkillSetup,
) {
    let stage = apply_stages(main, base_db, base_cfg);
    apply_current_mana(base_db, setup);
    let id = main.skill.id.as_str();
    let channel_percent = setup.data.get("channelPercentOfAttackTime").copied();
    let mut set = |key: &str, value: f64| setup.data.insert(key.to_owned(), value);
    let mut set_times = |times: f64| {
        set("hitTimeMultiplier", times);
        set("channelTimeMultiplier", times);
    };
    let stage = stage.unwrap_or(0.0);
    match id {
        _ if HIT_AFTER_STAGES_SKILLS.contains(&id) => set_times(stage),
        _ if CHANNEL_STAGES_SKILLS.contains(&id) => {
            set("channelTimeMultiplier", stage);
        }
        "BonestormPlayer" => {
            set_times((stage / projectile_count(base_db, base_cfg)).ceil());
            set("dpsMultiplier", stage);
        }
        "PlasmaBlastPlayer" => {
            set("channelTimeMultiplier", 1.0);
        }
        "ShieldChargePlayer" => set_times(1.0),
        "FlickerStrikePlayer" => {
            let strikes = ["AdditionalFlickersPerPowerCharge"];
            set(
                "averageBurstHits",
                1.0 + base_db.sum(ModType::Base, &strikes, base_cfg),
            );
        }
        "ChaosFrogExplosionPlayer" => {
            let interval = base_db.sum(ModType::Base, &["ToadSpawnInterval"], base_cfg);
            if interval == 0.0 {
                // An inactive support cannot spawn toads or deal damage, including ailments.
                base_db.add_mod(Mod::flag("DealNoDamage").with_source("Doedre's Undoing"));
            } else {
                set("hitTimeMultiplier", interval / 1000.0);
            }
        }
        _ if CHANNEL_PERCENT_SKILLS.contains(&id) => {
            if let Some(percent) = channel_percent {
                set_times(percent);
            }
        }
        _ => {}
    }
}

/// Adds the part of the life of a corpse that its explosion deals as damage. A corpse has the life
/// of an enemy (`CalcOffence.lua:2559-2565`).
pub(in crate::calc::offence) fn apply_corpse_explosion(enemy_life: f64, setup: &mut SkillSetup) {
    let data = |key: &str| setup.data.get(key).copied();
    if data("explodeCorpse").is_none_or(|value| value == 0.0) {
        return;
    }
    let multiplier = data("corpseExplosionLifeMultiplier")
        .or_else(|| data("selfFireExplosionLifeMultiplier"))
        .unwrap_or(0.0);
    let damage = data("corpseLife").unwrap_or(enemy_life) * multiplier;
    let kind = setup
        .text_data
        .get("corpseExplosionDamageType")
        .map_or("Physical", String::as_str);
    let keys = ["Min", "Max"].map(|bound| format!("{kind}Bonus{bound}"));
    for key in keys {
        setup.data.insert(key, damage);
    }
}
