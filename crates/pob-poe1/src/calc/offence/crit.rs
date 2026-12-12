//! Critical strike chance and multiplier of the main skill (`CalcOffence.lua` "`CritChance`" and
//! "`CritMultiplier`" sections).

use pob_core::mod_db::{EvalConfig, KeywordFlags, Mod, ModDB, ModStore, ModType};

use super::super::breakdown::calcs::offence::crit::{CritSteps, Luck};
use super::super::modlib::{round, skill_data_num};
use super::super::setup::Env;
use super::skill::{MainSkill, main_hand};

/// Critical strike chances of a skill at each stage of `CalcOffence` and the critical strike
/// multiplier.
pub(super) struct Crit {
    /// Chance before luck and bifurcation (`PreEffectiveCritChance`).
    pub(super) pre_effective: f64,
    /// Chance after luck and before bifurcation (`PreBifurcateCritChance`).
    pub(super) pre_bifurcate: f64,
    /// Final effective critical strike chance (`CritChance`), after hit chance unless overridden
    /// to 100%.
    pub(super) chance: f64,
    pub(super) multiplier: f64,
    /// `1 + conditionalBifurcateChance` when `BifurcateCrit` is active (`CalcOffence.lua:3283`).
    pub(super) bifurcates: Option<f64>,
    /// Steps of the chance, for its breakdown.
    pub(super) steps: CritSteps,
    /// Extra damage of the player and the enemy, the increase of the enemy, and the extra damage,
    /// against an enemy that changes it.
    pub(super) enemy_extra: Option<(f64, f64, f64)>,
    /// Chance before bifurcation and share of uses that roll, when critical strikes bifurcate.
    pub(super) bifurcate_rolls: Option<(f64, f64)>,
}

/// Lightning Tendrils of Eccentricity averages normal pulses with guaranteed critical pulses.
pub(super) fn apply_pulse_damage(
    db: &mut ModDB<'_>,
    skill: &MainSkill<'_>,
    cfg: &EvalConfig,
    crit: &Crit,
) {
    if skill.skill.id != "LightningTendrilsAltX" {
        return;
    }
    let Some(interval) =
        skill_data_num(db, cfg, "pulseInterval").filter(|&interval| interval > 0.0)
    else {
        return;
    };
    if matches!(cfg.skill_part, Some(2 | 3)) {
        let pulses = if cfg.skill_part == Some(2) {
            interval - 1.0
        } else {
            1.0
        };
        db.add_mod(Mod::number(
            "DPS",
            ModType::More,
            (pulses / interval - 1.0) * 100.0,
        ));
        return;
    }
    let Some(damage) = skill_data_num(db, cfg, "pulseDamage") else {
        return;
    };
    let extra = crit.multiplier - 1.0;
    let normal = (interval - 1.0) * (1.0 + crit.pre_effective / 100.0 * extra);
    let strong = (1.0 + damage / 100.0) * crit.multiplier;
    let effective = interval * (1.0 + crit.chance / 100.0 * extra);
    if effective > 0.0 {
        db.add_mod(
            Mod::number(
                "Damage",
                ModType::More,
                100.0 * ((normal + strong) / effective - 1.0),
            )
            .with_keyword_flags(KeywordFlags::HIT | KeywordFlags::AILMENT)
            .with_source("Average Pulse Damage"),
        );
    }
}

/// Applies `CritChanceLucky`, `BifurcateCrit`, and `EveryNUseCrit` to the critical strike chance
/// (`CalcOffence.lua` "`CritChance`" section). Returns the chances after luck and after all
/// steps, and the share of uses that roll for a critical strike (`Every3UseCrit` and so on).
fn crit_rolls(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (effective, unexciting): (bool, bool),
    pre_effective: f64,
) -> (f64, f64, f64) {
    let rolls = lucky_rolls(db, cfg, effective);
    let mut chance: f64 = pre_effective;
    if rolls != 0 {
        let p = chance / 100.0;
        chance = if unexciting {
            // Rolls three times and keeps the median result.
            3.0 * p * p - 2.0 * p * p * p
        } else {
            1.0 - (1.0 - p).powi(i32::try_from(rolls + 1).unwrap_or(i32::MAX))
        } * 100.0;
    }
    let pre_bifurcate = chance;
    if effective && db.flag(&["BifurcateCrit"], cfg) {
        chance = (1.0 - (1.0 - chance / 100.0).powi(2)) * 100.0;
    }
    let mut use_chance: f64 = 1.0;
    for (flag, uses) in [
        ("Every3UseCrit", 3.0),
        ("Every5UseCrit", 5.0),
        ("Every6UseCrit", 6.0),
    ] {
        if effective && db.flag(&[flag], cfg) {
            chance = ((uses - 1.0) * chance + 100.0) / uses;
            // Guaranteed critical strikes do not roll, so they cannot bifurcate.
            use_chance *= (uses - 1.0) / uses;
        }
    }
    (pre_bifurcate, chance, use_chance)
}

/// Extra rolls of a lucky critical strike chance.
fn lucky_rolls(db: &dyn ModStore, cfg: &EvalConfig, effective: bool) -> u32 {
    let rolls = u32::from(effective && db.flag(&["CritChanceLucky"], cfg));
    if db.flag(&["ExtremeLuck"], cfg) {
        rolls * 2
    } else {
        rolls
    }
}

/// The weapon that gives the base chance, as the breakdown names it.
fn base_source(db: &dyn ModStore, cfg: &EvalConfig) -> &'static str {
    if db.flag(&["BaseCritFromMainHand"], cfg) {
        " from main weapon"
    } else if db.flag(&["AttackCritIsEqualToParentMainHand"], cfg) {
        " from parent main weapon"
    } else {
        ""
    }
}

/// Base critical strike chance in percent, before modifiers.
fn base_chance(db: &dyn ModStore, skill: &MainSkill<'_>, env: &Env<'_>, cfg: &EvalConfig) -> f64 {
    if db.flag(&["BaseCritFromMainHand"], cfg) {
        return main_hand(env).map_or(0.0, |weapon| weapon.crit_chance);
    }
    let armed = skill
        .weapon
        .as_ref()
        .is_some_and(|weapon| weapon.item_type != "None");
    let weapon_chance = db
        .override_val(&["WeaponBaseCritChance"], cfg)
        .and_then(|value| value.as_number());
    match weapon_chance {
        Some(chance) if armed && skill.is_attack() => chance,
        _ => skill.base_crit(),
    }
}

/// Critical strike chance in percent of a spell that only deals critical strikes on its final
/// repeat. `None` for other skills.
fn final_repeat_chance(
    db: &dyn ModStore,
    env: &Env<'_>,
    cfg: &EvalConfig,
    repeats: f64,
) -> Option<f64> {
    if !db.flag(
        &["SpellSkillsCannotDealCriticalStrikesExceptOnFinalRepeat"],
        cfg,
    ) {
        return None;
    }
    if repeats <= 1.0 {
        return Some(0.0);
    }
    if !db.flag(&["SpellSkillsAlwaysDealCriticalStrikesOnFinalRepeat"], cfg) {
        return None;
    }
    Some(match env.config.text("repeatMode").unwrap_or("AVERAGE") {
        "AVERAGE" => 100.0 / repeats,
        _ => 100.0,
    })
}

/// `SelfCritChance` base, increased, and more modifiers of the enemy (for example Brittle), which
/// add to the critical strike chance of hits against it.
fn self_crit_mods(enemy_db: &dyn ModStore) -> (f64, f64, f64) {
    let cfg = EvalConfig::default();
    (
        enemy_db.sum(ModType::Base, &["SelfCritChance"], &cfg),
        enemy_db.sum(ModType::Inc, &["SelfCritChance"], &cfg),
        enemy_db.more(&["SelfCritChance"], &cfg),
    )
}

/// Critical strike chance in percent: `(base + added) * (1 + inc / 100) * more`, rounded to two
/// places and capped. A positive total chance never drops below zero.
fn scaled_chance(base: f64, added: f64, inc: f64, more: f64, cap: f64) -> f64 {
    let chance = uncapped_chance(base, added, inc, more).min(cap);
    if base + added > 0.0 {
        chance.max(0.0)
    } else {
        chance
    }
}

/// Critical strike chance in percent before the cap.
fn uncapped_chance(base: f64, added: f64, inc: f64, more: f64) -> f64 {
    round((base + added) * (1.0 + inc / 100.0) * more * 100.0) / 100.0
}

/// Share of critical strikes that bifurcate (`conditionalBifurcateChance`): the chance that both
/// rolls succeed, over the effective critical strike chance. Chances are in percent.
fn bifurcate_share(pre_bifurcate: f64, use_chance: f64, effective_chance: f64) -> f64 {
    if effective_chance > 0.0 {
        pre_bifurcate * pre_bifurcate / 100.0 * use_chance / effective_chance
    } else {
        0.0
    }
}

/// Extra damage of a critical strike as a fraction (`CalcOffence.lua:3246-3256`): the `BASE` sum of
/// `CritMultiplier` or its override, then the enemy `SelfCritMultiplier` (`BASE` added, `INC`
/// applied) rounded to two places. Without `enemy_db`, the enemy has no effect.
fn extra_damage(db: &dyn ModStore, enemy_db: Option<&dyn ModStore>, cfg: &EvalConfig) -> f64 {
    let extra = base_extra(db, cfg);
    enemy_extra(db, enemy_db, cfg, extra).map_or(extra, |(_, _, extra)| extra)
}

/// Extra damage of a critical strike as a fraction, before the enemy: the `BASE` sum of
/// `CritMultiplier` or its override.
fn base_extra(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    db.override_val(&["CritMultiplier"], cfg)
        .and_then(|v| v.as_number())
        .map_or_else(
            || db.sum(ModType::Base, &["CritMultiplier"], cfg) / 100.0,
            |multi_override| (multi_override - 100.0) / 100.0,
        )
}

/// Added extra damage of the player and the enemy in percent, the increase of the enemy, and the
/// extra damage, when the enemy changes it.
fn enemy_extra(
    db: &dyn ModStore,
    enemy_db: Option<&dyn ModStore>,
    cfg: &EvalConfig,
    extra: f64,
) -> Option<(f64, f64, f64)> {
    let enemy_db = enemy_db?;
    let enemy_cfg = EvalConfig::default();
    let enemy_added = enemy_db.sum(ModType::Base, &["SelfCritMultiplier"], &enemy_cfg);
    let enemy_inc = 1.0 + enemy_db.sum(ModType::Inc, &["SelfCritMultiplier"], &enemy_cfg) / 100.0;
    let added = enemy_added + db.sum(ModType::Base, &["CritMultiplier"], cfg);
    let total = round((extra + enemy_added / 100.0) * enemy_inc * 100.0) / 100.0;
    Some((added, enemy_inc, total))
}

/// Damage multiplier of a critical strike, and the part of it from a second roll.
fn damage_multiplier(
    db: &dyn ModStore,
    enemy_db: Option<&dyn ModStore>,
    cfg: &EvalConfig,
    bifurcate_share: Option<f64>,
) -> (f64, Option<f64>) {
    if db.flag(&["NoCritMultiplier"], cfg) {
        return (1.0, None);
    }
    // A second roll adds the extra damage again (`CritBifurcates`, `CalcOffence.lua:3263`).
    let bifurcates = bifurcate_share.map(|share| 1.0 + share);
    let extra = extra_damage(db, enemy_db, cfg) * bifurcates.unwrap_or(1.0);
    (1.0 + extra.max(0.0), bifurcates)
}

/// Base chance, added chance, increase, and more multiplier of the critical strike chance. An
/// override replaces the base chance and ignores every other modifier.
fn chance_parts(
    db: &dyn ModStore,
    (skill, env): (&MainSkill<'_>, &Env<'_>),
    cfg: &EvalConfig,
    chance_override: Option<f64>,
    enemy_db: Option<&dyn ModStore>,
) -> (f64, f64, f64, f64) {
    if let Some(fixed) = chance_override {
        return (fixed, 0.0, 0.0, 1.0);
    }
    let (self_base, self_inc, self_more) = enemy_db.map_or((0.0, 0.0, 1.0), self_crit_mods);
    (
        base_chance(db, skill, env, cfg),
        db.sum(ModType::Base, &["CritChance"], cfg) + self_base,
        db.sum(ModType::Inc, &["CritChance"], cfg) + self_inc,
        db.more(&["CritChance"], cfg) * self_more,
    )
}

/// The cap of the critical strike chance.
fn chance_cap(db: &dyn ModStore) -> f64 {
    let cap = ["CritChanceCap"];
    let global = EvalConfig::default();
    db.override_val(&cap, &global)
        .and_then(|value| value.as_number())
        .unwrap_or_else(|| db.sum(ModType::Base, &cap, &global))
        .max(0.0)
}

/// The steps of a chance from its modifiers, for its breakdown.
fn scaled_steps(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    ((base, added, inc, more), source): ((f64, f64, f64, f64), &'static str),
    (final_repeat, repeats): (Option<f64>, f64),
    (chance, (pre_bifurcate, effective, _)): (f64, (f64, f64, f64)),
    (steps, unexciting): (&CritSteps, bool),
) -> CritSteps {
    let effective_dps = steps.effective;
    CritSteps {
        final_repeat: final_repeat
            .filter(|chance| *chance < 100.0)
            .map(|_| repeats),
        scaled: final_repeat.is_none(),
        base,
        added,
        inc,
        more,
        source,
        pre_cap: uncapped_chance(base, added, inc, more),
        pre_effective: chance,
        luck: match lucky_rolls(db, cfg, effective_dps) {
            0 => None,
            _ if unexciting => Some(Luck::Unexciting),
            rolls => Some(Luck::Lucky(rolls)),
        },
        pre_bifurcate,
        bifurcate: effective_dps && db.flag(&["BifurcateCrit"], cfg),
        every: ["Every3UseCrit", "Every5UseCrit", "Every6UseCrit"]
            .map(|flag| effective_dps && db.flag(&[flag], cfg)),
        pre_hit_check: effective,
        ..steps.clone()
    }
}

/// Critical strike chance and multiplier of one pass. With `detailed`, the result has the steps
/// that the breakdowns show.
pub(super) fn crit(
    db: &dyn ModStore,
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    cfg: &EvalConfig,
    (accuracy_chance, repeats, detailed): (f64, f64, bool),
) -> Option<Crit> {
    if db.flag(&["NeverCrit"], cfg) {
        return None;
    }
    let final_repeat = final_repeat_chance(db, env, cfg, repeats);
    if final_repeat == Some(0.0) {
        return None;
    }
    let effective_dps = env.mode.effective();
    let enemy_db: Option<&dyn ModStore> = effective_dps.then_some(&env.enemy_db);
    let chance_override = if db.flag(&["MainHandCritIsEqualToPartyMember"], cfg) {
        Some(
            env.party_member
                .stat("MainHand.CritChance")
                .unwrap_or_default(),
        )
    } else {
        db.override_val(&["CritChance"], cfg)
            .and_then(|v| v.as_number())
    };
    let always_crit = chance_override == Some(100.0);
    let unexciting = env.db.flag(&["Unexciting"], &EvalConfig::default());
    let mut steps = CritSteps {
        effective: effective_dps,
        accuracy_chance,
        ..CritSteps::default()
    };
    let (pre_bifurcate, effective, use_chance, chance) = if always_crit {
        (100.0, 100.0, 1.0, 100.0)
    } else {
        let parts = chance_parts(db, (skill, env), cfg, chance_override, enemy_db);
        let (base, added, inc, more) = parts;
        let chance =
            final_repeat.unwrap_or_else(|| scaled_chance(base, added, inc, more, chance_cap(db)));
        let rolls = crit_rolls(db, cfg, (effective_dps, unexciting), chance);
        let (pre_bifurcate, effective, use_chance) = rolls;
        if detailed {
            let source = chance_override.map_or_else(|| base_source(db, cfg), |_| "");
            let repeat = (final_repeat, repeats);
            steps = scaled_steps(
                db,
                cfg,
                (parts, source),
                repeat,
                (chance, rolls),
                (&steps, unexciting),
            );
        }
        (pre_bifurcate, effective, use_chance, chance)
    };
    // Upstream `CalcOffence.lua:3126-3129` skips `AccuracyHitChance` when `critOverride == 100`.
    let effective_chance = if always_crit {
        100.0
    } else if effective_dps {
        effective * accuracy_chance / 100.0
    } else {
        effective
    };
    steps.chance = effective_chance;
    let bifurcates = effective_dps && db.flag(&["BifurcateCrit"], cfg) && !always_crit;
    let share = bifurcates.then(|| bifurcate_share(pre_bifurcate, use_chance, effective_chance));
    let (crit_mult, bifurcates) = damage_multiplier(db, enemy_db, cfg, share);
    let no_multiplier = db.flag(&["NoCritMultiplier"], cfg);
    let enemy_extra = (detailed && !no_multiplier)
        .then(|| enemy_extra(db, enemy_db, cfg, base_extra(db, cfg)))
        .flatten();
    Some(Crit {
        pre_effective: chance,
        pre_bifurcate,
        chance: effective_chance,
        multiplier: crit_mult,
        bifurcates,
        steps,
        enemy_extra,
        bifurcate_rolls: (!no_multiplier && share.is_some()).then_some((pre_bifurcate, use_chance)),
    })
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{Mod, ModDB};

    use super::*;

    fn rolls(flags: &[&str], unexciting: bool, chance: f64) -> (f64, f64, f64) {
        let mut db = ModDB::new();
        for flag in flags {
            db.add_mod(Mod::flag(flag));
        }
        crit_rolls(&db, &EvalConfig::default(), (true, unexciting), chance)
    }

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn every_nth_use_crit_guarantees_one_use_in_n() {
        for (flag, uses) in [
            ("Every3UseCrit", 3.0),
            ("Every5UseCrit", 5.0),
            ("Every6UseCrit", 6.0),
        ] {
            let (pre, chance, use_chance) = rolls(&[flag], false, 20.0);
            close(pre, 20.0);
            close(chance, ((uses - 1.0) * 20.0 + 100.0) / uses);
            close(use_chance, (uses - 1.0) / uses);
        }
    }

    #[test]
    fn every_nth_use_crit_flags_stack() {
        let (_, chance, use_chance) = rolls(&["Every3UseCrit", "Every6UseCrit"], false, 0.0);
        // 0 -> 100/3 -> (5 * 100/3 + 100) / 6
        close(chance, (5.0 * 100.0 / 3.0 + 100.0) / 6.0);
        close(use_chance, 2.0 / 3.0 * 5.0 / 6.0);
    }

    #[test]
    fn bifurcation_rolls_twice_after_luck() {
        let (pre, chance, use_chance) = rolls(&["CritChanceLucky", "BifurcateCrit"], false, 20.0);
        close(pre, 36.0);
        close(chance, (1.0 - 0.64 * 0.64) * 100.0);
        close(use_chance, 1.0);
    }

    #[test]
    fn unexciting_keeps_the_median_of_three_rolls() {
        let (pre, _, _) = rolls(&["CritChanceLucky"], true, 20.0);
        close(pre, (3.0 * 0.04 - 2.0 * 0.008) * 100.0);
    }

    #[test]
    fn extreme_luck_doubles_the_rolls() {
        close(
            rolls(&["CritChanceLucky", "ExtremeLuck"], false, 20.0).0,
            48.8,
        );
        // Luck is required: the flag alone does nothing.
        close(rolls(&["ExtremeLuck"], false, 20.0).0, 20.0);
    }

    #[test]
    fn enemy_self_crit_chance_adds_base_inc_and_more() {
        let mut enemy = ModDB::new();
        enemy.add_mod(Mod::number("SelfCritChance", ModType::Base, 10.0));
        enemy.add_mod(Mod::number("SelfCritChance", ModType::Inc, 50.0));
        enemy.add_mod(Mod::number("SelfCritChance", ModType::More, 20.0));
        let (base, inc, more) = self_crit_mods(&enemy);
        assert_eq!((base, inc), (10.0, 50.0));
        close(more, 1.2);
        // Player base 5 and added 0, combined with the enemy terms: (5 + 10) * 1.5 * 1.2.
        close(scaled_chance(5.0, base, inc, more, 95.0), 27.0);
        close(scaled_chance(5.0, base, inc, more, 20.0), 20.0);
    }

    #[test]
    fn bifurcate_share_uses_the_pre_bifurcate_chance() {
        // 50% pre-bifurcate: 25% of hits crit twice, of 75% effective crits.
        close(bifurcate_share(50.0, 1.0, 75.0), 1.0 / 3.0);
        close(bifurcate_share(50.0, 2.0 / 3.0, 75.0), 2.0 / 9.0);
        close(bifurcate_share(50.0, 1.0, 0.0), 0.0);
    }

    #[test]
    fn extra_damage_uses_the_base_sum_and_the_enemy_terms() {
        let mut db = ModDB::new();
        db.add_mod(Mod::number("CritMultiplier", ModType::Base, 50.0));
        db.add_mod(Mod::number("CritMultiplier", ModType::Base, 100.0));
        // Increased and more modifiers do not scale the player's multiplier.
        db.add_mod(Mod::number("CritMultiplier", ModType::Inc, 100.0));
        let cfg = EvalConfig::default();
        close(extra_damage(&db, Some(&ModDB::new()), &cfg), 1.5);

        let mut enemy = ModDB::new();
        enemy.add_mod(Mod::number("SelfCritMultiplier", ModType::Base, 10.0));
        enemy.add_mod(Mod::number("SelfCritMultiplier", ModType::Inc, 33.0));
        // (1.5 + 0.1) * 1.33 = 2.128, rounded to two places before the bifurcate share.
        close(extra_damage(&db, Some(&enemy), &cfg), 2.13);
    }

    #[test]
    fn extra_damage_override_replaces_the_base_sum() {
        let mut db = ModDB::new();
        db.add_mod(Mod::number("CritMultiplier", ModType::Base, 50.0));
        db.add_mod(Mod::number("CritMultiplier", ModType::Override, 300.0));
        close(
            extra_damage(&db, Some(&ModDB::new()), &EvalConfig::default()),
            2.0,
        );
    }
}
