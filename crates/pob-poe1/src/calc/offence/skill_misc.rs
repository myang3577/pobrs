//! Skill outputs without a hit calculation: burst, warcry, impale and totem durations,
//! projectile/chain/pierce/fork/split counts, melee range, aura/reservation mods, and limits.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::SERVER_TICK_RATE;
use super::skill::MainSkill;
use super::timing;
use crate::calc::buffs::gems;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

fn eligible_pact(skill: &MainSkill<'_>, pact: &str) -> bool {
    if !skill.has_type("Spell") || skill.has_type("Brand") || skill.has_type("Vaal") {
        return false;
    }
    match pact {
        "PactOfLycia" => {
            skill.has_type("Channel") && !skill.is_ground_skill() && !skill.has_type("Triggered")
        }
        "PactOfBeidat" => {
            !skill.has_type("Channel")
                && (skill.is_projectile() || skill.has_type("Cascadable") || is_chaining(skill))
        }
        _ => false,
    }
}

fn enabled_skills<'a, 'e>(
    env: &'e Env<'a>,
) -> impl Iterator<Item = (MainSkill<'a>, u32)> + use<'a, 'e> {
    let use_second = gems::use_second_weapon_set(env.doc);
    gems::active_skill_set(env.doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .filter(move |group| gems::slot_in_active_set(group.slot.as_deref(), use_second))
        .flat_map(move |group| MainSkill::resolve_group_all(env, group))
}

/// Empowers eligible spells with an enabled pact (`CalcOffence.lua`).
pub(super) fn apply_pacts(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &mut ModDB<'_>,
    out: &mut Poe1CalcOutput,
) {
    for (id, key) in [("PactOfLycia", "Lycia"), ("PactOfBeidat", "Beidat")] {
        if eligible_pact(skill, id)
            && let Some((pact, _)) = enabled_skills(env).find(|(pact, _)| pact.skill.id == id)
        {
            apply_pact(env, skill, &pact, key, db, out);
        }
    }
}

fn apply_pact(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    pact: &MainSkill<'_>,
    key: &str,
    db: &mut ModDB<'_>,
    out: &mut Poe1CalcOutput,
) {
    let pact_db = pact.mod_db(env);
    let cfg = pact.config();
    let Some(cooldown) = timing::calc_cooldown(pact, &pact_db, &cfg) else {
        return;
    };
    let cast_rate =
        modifier(&pact_db, &cfg, &["Speed"]) * out.stat("ActionSpeedMod") / pact.base_time(env);
    let cast_time = 1.0 / cast_rate.min(SERVER_TICK_RATE);
    let count = pact_db.sum(ModType::Base, &[&format!("{key}EmpoweredSpells")], &cfg);
    let stored = stored_cooldown_uses(pact, &pact_db, &cfg);
    let use_rate = out.stat("Speed") / out.stat("Repeats");
    let uptime = if use_rate == 0.0 {
        1.0
    } else {
        ((count / use_rate / (cooldown + cast_time)).min(1.0) * stored).min(1.0)
    };
    let effect = if env.config.text("pactMode") == Some("MAX") {
        1.0
    } else {
        uptime
    };
    out.set_flag("CreatePactOffensiveCalcSection", true);
    out.set_flag(&format!("PactOf{key}Calculated"), true);
    out.set(&format!("PactOf{key}Cooldown"), cooldown);
    out.set(&format!("PactOf{key}CastTime"), cast_time);
    out.set(&format!("{key}EmpoweredCount"), count);
    out.set(&format!("{key}UpTimeRatio"), uptime * 100.0);
    let values = pact_db.list(&[&format!("{key}PactDamage")], &cfg);
    if let Some(ModValue::ListEntry(entry)) = values.first()
        && let Some(ModValue::Text(json)) = entry.get("mod")
        && let Ok(mut damage) = serde_json::from_str::<Mod>(json)
        && let ModValue::Number(value) = &mut damage.value
    {
        *value *= effect;
        db.add_mod(damage.with_source(&pact.skill.name));
    }
    if key == "Beidat" && skill.has_type("Cascadable") {
        let cascades = pact_db.sum(ModType::Base, &["BeidatAdditionalCascades"], &cfg);
        out.set("BeidatAdditionalCascades", cascades * effect);
    }
}

pub(super) fn stored_cooldown_uses(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> f64 {
    skill
        .level
        .and_then(|level| level.stored_uses)
        .map_or(1.0, f64::from)
        + db.sum(ModType::Base, &["AdditionalCooldownUses"], cfg)
}

/// The `ActiveBrand` multiplier: the configured number of active Brands, capped by the largest
/// Brand limit of the Brand skills (`CalcPerform.lua:1397`). `None` without a Brand skill.
pub(in crate::calc) fn active_brands(env: &Env<'_>) -> Option<f64> {
    let configured = env.config.input_number("ActiveBrands").unwrap_or(0.0);
    enabled_skills(env)
        .filter(|(skill, _)| skill.has_type("Brand"))
        .map(|(skill, _)| {
            let limit =
                skill
                    .mod_db(env)
                    .sum(ModType::Base, &["ActiveBrandLimit"], &skill.config());
            configured.min(limit)
        })
        .reduce(f64::max)
}

/// The `ActiveTotemLimit` and `TotemsSummoned` outputs, set when any active skill summons a
/// totem (`CalcPerform.lua:1410`). The limit is the one of the main skill. `None` without a
/// totem skill.
pub(in crate::calc) fn totems_summoned(env: &Env<'_>) -> Option<(f64, f64)> {
    let has_totem = enabled_skills(env).any(|(skill, _)| skill.has_type("SummonsTotem"));
    if !has_totem {
        return None;
    }
    let main = MainSkill::resolve(env)?;
    let limit = main.mod_db(env).sum(
        ModType::Base,
        &["ActiveTotemLimit", "ActiveBallistaLimit"],
        &main.config(),
    );
    let summoned = env
        .db
        .override_val(&["TotemsSummoned"], &EvalConfig::default())
        .and_then(|v| v.as_number())
        .unwrap_or(limit);
    Some((limit, summoned))
}

/// Conditions that the main skill implies while in combat (`CalcPerform.lua:359-398`).
pub(super) fn recent_conditions(skill: &MainSkill<'_>) -> Vec<&'static str> {
    let has = |name: &str| skill.has_type(name);
    let (trap, mine, totem) = (has("Trapped"), has("RemoteMined"), has("SummonsTotem"));
    let (spell, attack) = (has("Spell"), skill.is_attack());
    let hit = attack || has("Damage") || has("Projectile");
    let ground = skill.is_ground_skill();
    let used = skill.trigger_support().is_none() && !ground;
    let conditions = [
        (used && attack, "AttackedRecently"),
        (used && !attack && spell, "CastSpellRecently"),
        (used && has("Movement"), "UsedMovementSkillRecently"),
        (
            used && skill.has_base_flag("minion") && !skill.has_base_flag("permanentMinion"),
            "UsedMinionSkillRecently",
        ),
        (used && has("Vaal"), "UsedVaalSkillRecently"),
        (used && has("Channel"), "Channelling"),
        (hit && !ground, "HitRecently"),
        (hit && !ground && spell, "HitSpellRecently"),
        (totem, "HaveTotem"),
        (totem, "SummonedTotemRecently"),
        (totem && hit, "TotemsHitRecently"),
        (totem && hit && spell, "TotemsSpellHitRecently"),
        (mine, "DetonatedMinesRecently"),
        (trap, "TriggeredTrapsRecently"),
    ];
    conditions
        .into_iter()
        .filter_map(|(applies, name)| applies.then_some(name))
        .collect()
}

fn proj_delta(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if db.flag(&["SingleProjectile"], cfg) {
        0.0
    } else {
        ((db.sum(ModType::Base, &["ProjectileCount"], cfg) - 1.0)
            * db.more(&["ProjectileCount"], cfg))
        .floor()
    }
}

/// `skillFlags.chaining`: chaining skills and projectile skills.
fn is_chaining(skill: &MainSkill<'_>) -> bool {
    skill.has_type("Chains") || skill.is_projectile()
}

/// Maximum chains of a chaining skill, or `None` when the skill cannot chain
/// (`CalcOffence.lua:1074`).
pub(super) fn chain_max(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> Option<f64> {
    if !is_chaining(skill) || db.flag(&["CannotChain", "NoAdditionalChains"], cfg) {
        return None;
    }
    let names: &[&str] = if skill.is_projectile() {
        &["ChainCountMax"]
    } else {
        &["ChainCountMax", "BeamChainCountMax"]
    };
    let mut chain_max = db.sum(ModType::Base, names, cfg);
    if db.flag(&["AdditionalProjectilesAddChainsInstead"], cfg) {
        chain_max += proj_delta(db, cfg);
    }
    Some(chain_max * db.more(&["ChainCountMax"], cfg))
}

fn calc_chaining(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let Some(chain_max) = chain_max(skill, db, cfg) else {
        out.text
            .insert("ChainMaxString".to_owned(), "Cannot chain".to_owned());
        return;
    };
    out.set("ChainMax", chain_max);
    out.set("ChainMaxString", chain_max);
    let chain = chain_max.min(db.sum(ModType::Base, &["ChainCount"], cfg));
    out.set("Chain", chain);
    out.set("ChainRemaining", (chain_max - chain).max(0.0));
}

fn calc_split(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if db.flag(&["CannotSplit"], cfg) || skill.has_type("ProjectileNumber") {
        return;
    }
    let split = [
        db.sum(ModType::Base, &["SplitCount"], cfg),
        env.enemy_db.sum(ModType::Base, &["SelfSplitCount"], cfg),
        if db.flag(&["AdditionalProjectilesAddSplitsInstead"], cfg) {
            proj_delta(db, cfg)
        } else {
            0.0
        },
        if db.flag(&["AdditionalChainsAddSplitsInstead"], cfg) {
            db.sum(ModType::Base, &["ChainCountMax"], cfg)
        } else {
            0.0
        },
    ]
    .into_iter()
    .sum::<f64>();
    out.set("SplitCount", split);
    out.set("SplitCountString", split);
}

fn calc_fork(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if db.flag(&["CannotFork"], cfg) {
        out.text
            .insert("ForkCountString".to_owned(), "Cannot fork".to_owned());
    } else if db.flag(&["ForkOnce"], cfg) {
        let cap = if db.flag(&["ForkTwice"], cfg) {
            2.0
        } else {
            1.0
        };
        let fork_max = db.sum(ModType::Base, &["ForkCountMax"], cfg).min(cap);
        let forked = fork_max.min(db.sum(ModType::Base, &["ForkedCount"], cfg));
        out.set("ForkCountMax", fork_max);
        out.set("ForkedCount", forked);
        out.set("ForkCountString", fork_max);
        out.set("ForkRemaining", (fork_max - forked).max(0.0));
    } else {
        out.text
            .insert("ForkCountString".to_owned(), "0".to_owned());
    }
}

fn calc_pierce(env: &Env<'_>, db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    if db.flag(&["CannotPierce"], cfg) {
        out.set("PierceCount", 0.0);
        out.text
            .insert("PierceCountString".to_owned(), "Cannot pierce".to_owned());
        return;
    }
    if db.flag(&["PierceAllTargets"], cfg)
        || env
            .enemy_db
            .flag(&["AlwaysPierceSelf"], &EvalConfig::default())
    {
        out.set("PierceCount", 100.0);
        out.text
            .insert("PierceCountString".to_owned(), "All targets".to_owned());
    } else {
        let pierce = db.sum(ModType::Base, &["PierceCount"], cfg);
        out.set("PierceCount", pierce);
        out.set("PierceCountString", pierce);
    }
    let pierced = out
        .stat("PierceCount")
        .min(db.sum(ModType::Base, &["PiercedCount"], cfg));
    out.set("PiercedCount", pierced);
}

pub(super) fn calc_projectile(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let proj_count = if db.flag(&["NoAdditionalProjectiles", "SingleProjectile"], cfg) {
        1.0
    } else {
        let proj_min = db.sum(ModType::Base, &["ProjectileCountMinimum"], cfg);
        let proj_max = db
            .override_val(&["ProjectileCountMaximum"], cfg)
            .and_then(|v| v.as_number())
            .unwrap_or(f64::INFINITY);
        let proj = (db.sum(ModType::Base, &["ProjectileCount"], cfg)
            * db.more(&["ProjectileCount"], cfg))
        .floor();
        proj.min(proj_max).max(proj_min)
    };
    out.set("ProjectileCount", proj_count);
    calc_split(env, skill, db, cfg, out);
    calc_fork(db, cfg, out);
    calc_pierce(env, db, cfg, out);
    out.set(
        "ProjectileSpeedMod",
        modifier(db, cfg, &["ProjectileSpeed"]),
    );
}

fn reservation_mod_for(db: &dyn ModStore, cfg: &EvalConfig, pool: &str, support_mult: f64) -> f64 {
    let res_mod = modifier(db, cfg, &[&format!("{pool}Reserved"), "Reserved"]);
    if support_mult <= 0.0 || res_mod <= 0.0 {
        return 0.0;
    }
    let eff = modifier(
        db,
        cfg,
        &[
            &format!("{pool}ReservationEfficiency"),
            "ReservationEfficiency",
        ],
    )
    .max(0.0);
    if eff > 0.0 {
        res_mod * support_mult / eff
    } else {
        0.0
    }
}

fn calc_aura_and_reservation(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    if skill.has_type("Aura") {
        let on_self = !(skill_data_flag(db, cfg, "auraCannotAffectSelf")
            || skill.has_type("AuraAffectsEnemies"));
        let names: &[&str] = if on_self {
            &["AuraEffect", "SkillAuraEffectOnSelf"]
        } else {
            &["AuraEffect"]
        };
        out.set("AuraEffectMod", modifier(db, cfg, names));
    }
    if skill.has_type("HasReservation") && !skill.has_type("ReservationBecomesCost") {
        let support_mult = skill.support_mana_multiplier(db, cfg);
        for pool in ["Life", "Mana"] {
            let val = reservation_mod_for(db, cfg, pool, support_mult);
            out.set(&format!("{pool}ReservedMod"), val);
        }
    }
}

fn weapon_range_for(skill: &MainSkill<'_>, db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    match skill.weapon.as_ref().and_then(|w| w.range) {
        Some(r) => {
            r + db.sum(ModType::Base, &["MeleeWeaponRange"], cfg)
                + 10.0 * db.sum(ModType::Base, &["MeleeWeaponRangeMetre"], cfg)
        }
        None => {
            6.0 + db.sum(ModType::Base, &["UnarmedRange"], cfg)
                + 10.0 * db.sum(ModType::Base, &["UnarmedRangeMetre"], cfg)
        }
    }
}

fn calculate_burst(
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let average = out.stat("AverageDamage");
    let hits = out
        .stats
        .get("AverageBurstHits")
        .copied()
        .or_else(|| skill_data_num(db, cfg, "averageBurstHits"))
        .unwrap_or_else(|| {
            if skill.is_attack() {
                1.0
            } else {
                out.stat("Repeats")
            }
        });
    out.set("AverageBurstHits", hits);
    let penalty = if db.flag(&["HasSeals"], cfg)
        && skill.has_type("CanRapidFire")
        && !db.flag(&["NoRepeatBonuses"], cfg)
    {
        modifier(db, cfg, &["SealRepeatPenalty"])
    } else {
        1.0
    };
    out.set(
        "AverageBurstDamage",
        average * (1.0 + (hits - 1.0) * penalty),
    );
    out.set_flag("ShowBurst", hits > 1.0);
}

/// Sets burst, warcry, projectile/range, aura/reservation, duration, and limit stats.
pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    calculate_burst(skill, db, cfg, out);
    for name in [
        "AilmentWarcryEffect",
        "OffensiveWarcryEffect",
        "MaxOffensiveWarcryEffect",
        "TheoreticalOffensiveWarcryEffect",
        "TheoreticalMaxOffensiveWarcryEffect",
        "RallyingHitEffect",
        "ReservationDpsMultiplier",
    ] {
        out.set(name, 1.0);
    }
    for name in [
        "GlobalWarcryUptimeRatio",
        "ExertedAttackUptimeRatio",
        "FistOfWarCooldown",
        "ReservationDPS",
    ] {
        out.set(name, 0.0);
    }
    for key in ["LifeFlaskRecovery", "LifeFlaskCharges"] {
        if let Some(&val) = env.db.state.multipliers.get(key)
            && val > 0.0
        {
            out.set(key, val);
        }
    }
    if is_chaining(skill) {
        calc_chaining(skill, db, cfg, out);
    }
    if skill.is_melee() && skill.has_type("MeleeSingleTarget") {
        let mut range = 100.0_f64.min(weapon_range_for(skill, db, cfg));
        if let Some(off_skill) = skill.off_hand_pass(env) {
            let off_cfg = off_skill.config();
            range = range.min(weapon_range_for(&off_skill, db, &off_cfg));
        }
        let weapon_range = range + 2.0;
        out.set("WeaponRange", weapon_range);
        out.set("WeaponRangeMetre", weapon_range / 10.0);
        out.set(
            "StrikeTargets",
            1.0 + db.sum(ModType::Base, &["AdditionalStrikeTarget"], cfg),
        );
    }
    calc_aura_and_reservation(skill, db, cfg, out);
    let impale_mod = modifier(db, cfg, &["ImpaleDuration"]).max(0.0);
    out.set("ImpaleDurationMod", impale_mod);
    out.set(
        "ImpaleDuration",
        (8.0 * impale_mod * SERVER_TICK_RATE).ceil() / SERVER_TICK_RATE,
    );
    let totem_mod = modifier(db, cfg, &["TotemDuration"]).max(0.0);
    out.set("TotemDurationMod", totem_mod);
    out.set(
        "TotemDuration",
        (db.sum(ModType::Base, &["TotemDuration"], cfg) * totem_mod * SERVER_TICK_RATE).ceil()
            / SERVER_TICK_RATE,
    );
    for (name, base) in [("ActiveTrapLimit", 15.0), ("ActiveMineLimit", 15.0)] {
        out.set(name, base + db.sum(ModType::Base, &[name], cfg));
    }
}
