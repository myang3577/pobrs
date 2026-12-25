//! Skills whose data depends on their modifiers: the stages of multi-stage skills, the
//! `preDamageFunc` of `Data/Skills` upstream, and corpse and monster explosions.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;

use super::projectiles::projectile_count;
use crate::calc::damage::TYPES;
use crate::calc::offense::skill_stats;
use crate::calc::setup::Env;
use crate::calc::skill::{self, MainSkill, MonsterExplosion, SkillSetup, explode_sources};

/// Skills whose hit time and channel time are `channelPercentOfAttackTime` of their attack time.
/// Other skills with that stat, such as Plasma Blast, keep their normal hit rate.
const CHANNEL_PERCENT_SKILLS: [&str; 3] =
    ["SnipePlayer", "GatheringStormPlayer", "PerfectStrikePlayer"];
/// Skills that channel for one attack time for each stage, and hit when the channel ends.
const HIT_AFTER_STAGES_SKILLS: [&str; 2] = ["FlameblastPlayer", "SuperchargedSlamPlayer"];
/// Skills that channel for one use time for each stage, and hit at their normal rate.
const CHANNEL_STAGES_SKILLS: [&str; 2] = ["TemperWeaponPlayer", "IncineratePlayer"];

/// Highest number of stages of a multi-stage skill.
pub(in crate::calc::offense) fn max_stages(
    main: &MainSkill<'_>,
    db: &ModDB<'_>,
    cfg: &EvalConfig,
) -> Option<f64> {
    let name = format!("Multiplier:{}MaxStages", main.skill.name.replace(' ', ""));
    let per_projectile = db.sum(ModType::Base, &["MaxStagesPerAdditionalProjectile"], cfg);
    let additional = if per_projectile == 0.0 {
        0.0
    } else {
        let count =
            db.sum(ModType::Base, &["ProjectileCount"], cfg) * db.more(&["ProjectileCount"], cfg);
        ((count - 1.0) * per_projectile).floor()
    };
    let stages = db.sum(ModType::Base, &[&name], cfg) + additional;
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

/// Sets the mana or life percentage for skills that consume a part of current mana or life.
/// Without the option, the resource is full (`ConfigOptions.lua:117-121`).
fn apply_current_resource(db: &mut ModDB<'_>, setup: &SkillSetup) {
    let cfg = EvalConfig::default();
    for (data_key, var) in [
        ("currentManaPercentage", "CurrentManaPercentage"),
        ("currentLifePercentage", "CurrentLifePercentage"),
    ] {
        if setup.data.contains_key(data_key) && db.get_multiplier(var, &cfg) == 0.0 {
            let name = format!("Multiplier:{var}");
            db.add_mod(Mod::number(&name, ModType::Base, 100.0).with_source("Config"));
        }
    }
}

/// Applies the stages and the `preDamageFunc` of a skill.
pub(in crate::calc::offense) fn apply_skill_functions(
    env: &Env,
    main: &MainSkill<'_>,
    constants: &Poe2Constants,
    level: u32,
    base_db: &mut ModDB<'_>,
    base_cfg: &EvalConfig,
    setup: &mut SkillSetup,
) {
    let stage = apply_stages(main, base_db, base_cfg);
    apply_current_resource(base_db, setup);
    let id = main.skill.id.as_str();
    let channel_percent = setup.data.get("channelPercentOfAttackTime").copied();
    let bone_volley = (id == "BonestormPlayer").then(|| projectile_count(base_db, base_cfg, setup));
    let stage = stage.unwrap_or(0.0);
    if id == "DetonatingArrowPlayer" {
        apply_detonating_arrow(env, main, constants, level, base_db, setup, stage);
        return;
    }
    let mut set = |key: &str, value: f64| setup.data.insert(key.to_owned(), value);
    let mut set_times = |times: f64| {
        set("hitTimeMultiplier", times);
        set("channelTimeMultiplier", times);
    };
    match id {
        _ if HIT_AFTER_STAGES_SKILLS.contains(&id) => set_times(stage),
        _ if CHANNEL_STAGES_SKILLS.contains(&id) => {
            set("channelTimeMultiplier", stage);
        }
        "BonestormPlayer" => {
            set_times((stage / bone_volley.unwrap_or(1.0)).ceil());
            set("dpsMultiplier", stage);
        }
        "PlasmaBlastPlayer" => {
            set("channelTimeMultiplier", 1.0);
        }
        "ShieldChargePlayer" => set_times(1.0),
        "ArcticCyclonePlayer" | "CyclonePlayer" => {
            if let (Some(spawn), Some(hit)) = (
                setup.data.get("sandDiskSpawnInterval").copied(),
                setup.data.get("sandDiskHitInterval").copied(),
            ) {
                let dur = skill_stats::primary_duration(env, base_db, setup, base_cfg);
                if dur > 0.0 {
                    let tick = env.misc.server_tick_rate;
                    let duration = (dur * tick).ceil() / tick;
                    setup
                        .data
                        .insert("hitTimeOverride".to_owned(), spawn * hit / duration);
                }
            }
        }
        "EvisceratePlayer" => apply_eviscerate(base_db, base_cfg, setup),
        "PerforatePlayer" => {
            let is_drill = setup
                .data
                .get("perforateDrill")
                .is_some_and(|&flag| flag != 0.0);
            if is_drill
                && let Some(interval) = setup.data.get("hitTimeOverride").copied()
                && interval > 0.0
            {
                setup.data.insert(
                    "averageBurstHits".to_owned(),
                    (0.8 / interval).floor() + 1.0,
                );
            }
        }
        "FlickerStrikePlayer" => apply_flicker_strike(base_db, base_cfg, setup),
        "InfernalStepPlayer" => apply_infernal_step(base_db, base_cfg, setup),
        "ChaosFrogExplosionPlayer" => {
            let interval = base_db.sum(ModType::Base, &["ToadSpawnInterval"], base_cfg);
            if interval == 0.0 {
                // An inactive support cannot spawn toads or deal damage, including ailments.
                base_db.add_mod(Mod::flag("DealNoDamage").with_source("Doedre's Undoing"));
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

fn apply_detonating_arrow(
    env: &Env,
    main: &MainSkill<'_>,
    constants: &Poe2Constants,
    level: u32,
    base_db: &mut ModDB<'_>,
    setup: &mut SkillSetup,
    stage: f64,
) {
    let stages = if setup.stat_set_index == 0 {
        stage
    } else if let Some(arrow) = main.skill.stat_sets.first() {
        // The explosion only occurs at full charge and has no stage cap of its own.
        let quality = main.gem.and_then(|g| g.quality).unwrap_or(0) + setup.support_quality_bonus;
        let stats = skill::instance_stats(
            main.skill,
            arrow,
            level,
            quality,
            env.gemling_quality(),
            constants.game_constants.skill_damage_base_effectiveness,
            main.minion.map(|m| f64::from(m.level)),
        );
        let stages = stats
            .get("detonating_arrow_max_number_of_stages")
            .copied()
            .unwrap_or(0.0);
        let source = format!("Skill:{}", main.skill.id);
        base_db.add_mod(
            Mod::number("Multiplier:DetonatingArrowStage", ModType::Base, stages)
                .with_source(&source),
        );
        stages
    } else {
        0.0
    };
    setup.data.insert("hitTimeMultiplier".to_owned(), stages);
    setup
        .data
        .insert("channelTimeMultiplier".to_owned(), stages);
}

fn apply_flicker_strike(base_db: &mut ModDB<'_>, base_cfg: &EvalConfig, setup: &mut SkillSetup) {
    let additional = base_db.sum(
        ModType::Base,
        &["AdditionalFlickersPerPowerCharge"],
        base_cfg,
    );
    setup
        .data
        .insert("averageBurstHits".to_owned(), 1.0 + additional);
    // Only the additional strikes have more Attack Speed, so average over the whole sequence.
    if additional > 0.0
        && let Some(more_speed) = setup.data.get("flickerMoreSpeed").copied()
    {
        let speed_mult = 1.0 + more_speed / 100.0;
        if speed_mult > 0.0 {
            let average_more = (1.0 + additional) / (1.0 + additional / speed_mult);
            base_db.add_mod(
                Mod::number("Speed", ModType::More, (average_more - 1.0) * 100.0)
                    .with_flags(ModFlags::ATTACK)
                    .with_source("Flicker Strike additional strikes"),
            );
        }
    }
}

fn apply_infernal_step(base_db: &mut ModDB<'_>, base_cfg: &EvalConfig, setup: &mut SkillSetup) {
    let base = setup.data.get("baseFlickers").copied().unwrap_or(0.0);
    let extra = base_db.sum(
        ModType::Base,
        &["AdditionalFlickersPerSacrificialFlame"],
        base_cfg,
    );
    let strikes = base + extra;
    setup.data.insert("averageBurstHits".to_owned(), strikes);
    let more_speed = setup.data.get("flickerMoreSpeed").copied().unwrap_or(0.0);
    let speed_mult = 1.0 + more_speed / 100.0;
    if strikes > 1.0 && speed_mult > 0.0 {
        let average_more = strikes / (1.0 + (strikes - 1.0) / speed_mult);
        base_db.add_mod(
            Mod::number("Speed", ModType::More, (average_more - 1.0) * 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_source("Infernal Step strikes"),
        );
    }
}

fn apply_eviscerate(base_db: &mut ModDB<'_>, base_cfg: &EvalConfig, setup: &mut SkillSetup) {
    let strikes = base_db.sum(ModType::Base, &["EviscerateStrikes"], base_cfg);
    if strikes <= 0.0 {
        return;
    }
    setup.data.insert("averageBurstHits".to_owned(), strikes);
    let more_speed = setup.data.get("flickersMoreSpeed").copied().unwrap_or(0.0);
    let speed_mult = 1.0 + more_speed / 100.0;
    if speed_mult > 0.0 {
        let average_more = strikes / (1.0 + strikes / speed_mult);
        base_db.add_mod(
            Mod::number("Speed", ModType::More, (average_more - 1.0) * 100.0)
                .with_flags(ModFlags::ATTACK)
                .with_source("Eviscerate Strikes"),
        );
    }
    let damage_per = setup.data.get("damagePerFlicker").copied().unwrap_or(0.0);
    base_db.add_mod(
        Mod::number("Damage", ModType::More, (strikes - 1.0) * damage_per / 2.0)
            .with_flags(ModFlags::ATTACK)
            .with_source("Eviscerate damage per strike"),
    );
}

/// Adds the part of the life of a corpse that its explosion deals as damage. A corpse has the life
/// of an enemy (`CalcOffence.lua:2559-2565`).
pub(in crate::calc::offense) fn apply_corpse_explosion(enemy_life: f64, setup: &mut SkillSetup) {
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

/// An `ExplodeMod`: enemies that the player kills explode with `chance` percent, and deal
/// `amount` percent of their life as damage of `kind`.
struct ExplodeMod {
    kind: String,
    chance: f64,
    amount: f64,
}

impl ExplodeMod {
    fn new(value: &ModValue) -> Option<Self> {
        let ModValue::ListEntry(fields) = value else {
            return None;
        };
        match (
            fields.get("type"),
            fields.get("value"),
            fields.get("amount"),
        ) {
            (
                Some(ModValue::Text(kind)),
                Some(ModValue::Number(chance)),
                Some(ModValue::Number(amount)),
            ) => Some(Self {
                kind: kind.clone(),
                chance: *chance,
                amount: *amount,
            }),
            _ => None,
        }
    }

    /// The damage types and the share of each, in percent. A random element is each element for
    /// a third of the time.
    fn shares(&self, amount: f64) -> Vec<(&str, f64)> {
        if self.kind == "RandomElement" {
            ["Fire", "Cold", "Lightning"]
                .map(|kind| (kind, amount / 3.0))
                .to_vec()
        } else {
            vec![(self.kind.as_str(), amount)]
        }
    }
}

fn explode_percentage(kind: &str) -> String {
    format!("{kind}EffectiveExplodePercentage")
}

/// The explode source of the explosion gem of `main`: the gem at index `n` of its group uses the
/// source at index `n`.
fn gem_explode_source(env: &Env, main: &MainSkill<'_>) -> Option<String> {
    let gem = main.gem?;
    let index = main
        .group_gems
        .iter()
        .position(|other| std::ptr::eq(other, gem))?;
    explode_sources(env).into_iter().nth(index)
}

/// The explosions of `source` only. The last one sets the chance, which the second stat set
/// ignores.
fn source_explosion(
    explode_mods: &[(Option<String>, ExplodeMod)],
    source: Option<&str>,
    setup: &mut SkillSetup,
) -> f64 {
    let mut chance = 0.0;
    let own = explode_mods
        .iter()
        .filter(|(mod_source, _)| source.is_some() && mod_source.as_deref() == source);
    for (_, explode) in own {
        for (kind, share) in explode.shares(explode.amount) {
            setup.data.insert(explode_percentage(kind), share);
        }
        chance = if setup.stat_set_index == 1 {
            1.0
        } else {
            explode.chance / 100.0
        };
    }
    chance
}

/// The average explosion of all sources. The chances of the explosions with the same type and
/// amount add up.
fn average_explosion(explode_mods: &[(Option<String>, ExplodeMod)], setup: &mut SkillSetup) -> f64 {
    let mut summed: Vec<(&ExplodeMod, f64)> = Vec::new();
    for (_, explode) in explode_mods {
        let same = |(other, _): &&mut (&ExplodeMod, f64)| {
            other.kind == explode.kind && other.amount.total_cmp(&explode.amount).is_eq()
        };
        match summed.iter_mut().find(same) {
            Some((_, total)) => *total += explode.chance / 100.0,
            None => summed.push((explode, explode.chance / 100.0)),
        }
    }
    let mut chance = 0.0;
    for (explode, part) in summed {
        for (kind, share) in explode.shares(explode.amount * part) {
            *setup.data.entry(explode_percentage(kind)).or_default() += share;
        }
        chance = 1.0 - (1.0 - chance) * (1.0 - part);
    }
    chance
}

/// Sets the damage and the chance of the explosion of an enemy that the player kills
/// (`EnemyExplode`). The first two stat sets use the modifiers of the explode source of the gem;
/// the second one ignores their chance. The third one averages the modifiers of all sources
/// (`Data/Skills/other.lua:21147-21196`). The damage is a share of the life of the enemy
/// (`CalcOffence.lua:2559-2572`).
pub(in crate::calc::offense) fn apply_monster_explosion(
    (env, main): (&Env, &MainSkill<'_>),
    db: (&ModDB<'_>, &EvalConfig),
    enemy_life: f64,
    setup: &mut SkillSetup,
) {
    if setup.skill_flags.contains("monsterExplode") {
        explode(db, &|| gem_explode_source(env, main), enemy_life, setup);
    }
}

/// [`apply_monster_explosion`] with `source`, which gives the explode source of the gem.
fn explode(
    (db, cfg): (&ModDB<'_>, &EvalConfig),
    source: &dyn Fn() -> Option<String>,
    enemy_life: f64,
    setup: &mut SkillSetup,
) {
    let explode_mods: Vec<_> = db
        .tabulate(Some(ModType::List), &["ExplodeMod"], cfg)
        .into_iter()
        .filter_map(|entry| Some((entry.source_mod.source, ExplodeMod::new(&entry.value)?)))
        .collect();
    let chance = if setup.stat_set_index == 2 {
        average_explosion(&explode_mods, setup)
    } else {
        source_explosion(&explode_mods, source().as_deref(), setup)
    };
    let monster_life = setup.data.get("corpseLife").copied().unwrap_or(enemy_life);
    for kind in TYPES {
        let share = setup.data.get(&explode_percentage(kind)).copied();
        let damage = share.unwrap_or(0.0) * monster_life / 100.0;
        for bound in ["Min", "Max"] {
            setup.data.insert(format!("{kind}{bound}"), damage);
        }
    }
    setup.monster_explosion = Some(MonsterExplosion {
        chance: (chance * 100.0).min(100.0),
        monster_life,
    });
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, ModDB, ModStore};

    use super::explode;
    use crate::calc::skill::SkillSetup;

    #[test]
    fn average_of_all_sources_adds_the_chances_of_equal_explosions() {
        let parser = crate::mod_parser::ModParser::empty();
        let mut db = ModDB::new();
        for (line, source) in [
            (
                "Enemies you Kill have a 30% chance to Explode, dealing a tenth of their maximum Life as Fire Damage",
                "Tree:A",
            ),
            (
                "Enemies you Kill have a 20% chance to Explode, dealing a tenth of their maximum Life as Fire Damage",
                "Tree:B",
            ),
            (
                "Enemies you Kill have a 50% chance to Explode, dealing a quarter of their maximum Life as Cold Damage",
                "Tree:C",
            ),
        ] {
            let mods = parser.parse_mod(line).mods;
            db.add_list(
                &mods
                    .into_iter()
                    .map(|m| m.with_source(source))
                    .collect::<Vec<_>>(),
            );
        }
        let mut setup = SkillSetup {
            stat_set_index: 2,
            ..SkillSetup::default()
        };
        explode((&db, &EvalConfig::default()), &|| None, 2000.0, &mut setup);
        // Fire: 10% of the life at a chance of 0.3 + 0.2. Cold: 25% at a chance of 0.5.
        assert_eq!(setup.data.get("FireMin"), Some(&100.0));
        assert_eq!(setup.data.get("ColdMin"), Some(&250.0));
        let explosion = setup.monster_explosion.map(|explosion| explosion.chance);
        assert_eq!(explosion, Some(75.0));
    }
}
