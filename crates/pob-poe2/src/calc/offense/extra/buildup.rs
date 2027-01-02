//! Poise-based buildups: freeze, electrocute, heavy stun, and pin (`CalcOffence.lua:5569`).

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};
use pob_data_gen::constants::Poe2GameConstants;

use super::super::HandResult;
use super::{ExtraOffenseInput, pass_tables};
use crate::calc::breakdown::calcs;
use crate::calc::damage::{TYPES, crit_cfg};
use crate::calc::offense::ailments::{
    ailment_crit_chance, buildup_more_and_hit_override, can_do_ailment, mod_mult, number_override,
};
use crate::calc::offense::hit::hands::output_prefixes;
use crate::calc::offense::skill_cfg::{allows_ailment, is_fake_hit};
use crate::calc::output::CalcOutput;

/// Reads the buildup per damage of one ailment.
type DamageScale = fn(&Poe2GameConstants) -> f64;

const POISE_SCALES: [(&str, [bool; 5], DamageScale); 4] = [
    ("Freeze", [false, false, true, false, false], |game| {
        game.freeze_damage_scale
    }),
    ("Electrocute", [false; 5], |game| {
        game.electrocute_damage_scale
    }),
    ("HeavyStun", [true; 5], |game| game.heavy_stun_damage_scale),
    ("Pin", [false; 5], |game| game.pin_damage_scale),
];

/// The damage of a pass that builds up a poise ailment (`calcMinMaxPoiseSourceDamage`).
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct PoiseDamage {
    /// Minimum, maximum, and average damage of a hit that is not critical.
    pub hit: (f64, f64, f64),
    /// Minimum, maximum, and average damage of a critical hit.
    pub crit: (f64, f64, f64),
    /// Share of the hits that build up as critical hits.
    pub crit_share: f64,
}

/// The buildup in percent for each point of damage of a hit that is not critical, and of a
/// critical hit.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) struct BuildupScale {
    pub hit: f64,
    pub crit: f64,
}

impl PoiseDamage {
    /// Average buildup of a hit.
    pub(in crate::calc) fn average_buildup(&self, scale: BuildupScale) -> f64 {
        self.hit.2 * scale.hit * (1.0 - self.crit_share)
            + self.crit.2 * scale.crit * self.crit_share
    }
}

fn poise_source_damage(
    inp: &ExtraOffenseInput<'_>,
    pass: &HandResult,
    ailment: &str,
    scales_from: [bool; 5],
    table: Option<&str>,
    out: &mut CalcOutput,
) -> PoiseDamage {
    let cfg = &pass.cfg;
    let crit_cfg = crit_cfg(cfg, true);
    let crit_share = ailment_crit_chance(inp.db, cfg, pass.crit_chance) / 100.0;
    let no_crit = inp.db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    let mut damage = PoiseDamage {
        crit_share,
        ..PoiseDamage::default()
    };
    if !allows_ailment(inp.setup, cfg, ailment) {
        return damage;
    }
    for (idx, kind) in TYPES.iter().enumerate() {
        let can_do =
            |cfg| can_do_ailment(inp.db, cfg, pass.hits.can_deal, ailment, idx, scales_from);
        let eff_mult = pass.hits.effective_mult(idx);
        if !no_crit && can_do(&crit_cfg) {
            let more = inp
                .db
                .more(&[&format!("{kind}{ailment}Buildup")], &crit_cfg);
            let ov_crit = number_override(inp.db, &format!("{ailment}{kind}CritDamage"), &crit_cfg);
            let average =
                ov_crit.unwrap_or(pass.hits.stored_crit_avg[idx] * pass.hits.crit_mult[idx]);
            let crit = |stored: f64| ov_crit.unwrap_or(stored) * more * eff_mult;
            damage.crit.0 += crit(pass.hits.stored_crit_min[idx]);
            damage.crit.1 += crit(pass.hits.stored_crit_max[idx]);
            damage.crit.2 += average * more;
        }
        if !can_do(cfg) {
            continue;
        }
        let (more, ov_hit) = buildup_more_and_hit_override(inp.db, cfg, ailment, kind);
        let ailment_hit_min = ov_hit.unwrap_or(pass.hits.stored_hit_min[idx]);
        let ailment_avg =
            ov_hit.unwrap_or(pass.hits.stored_hit_avg[idx] * pass.hits.normal_mult[idx]);
        damage.hit.0 += ailment_hit_min * more * eff_mult;
        damage.hit.1 += ov_hit.unwrap_or(pass.hits.stored_hit_max[idx]) * more * eff_mult;
        damage.hit.2 += ailment_avg * more;
        if let Some(prefix) = table {
            out.set(
                &format!("{prefix}{ailment}{kind}Min"),
                ailment_hit_min * more,
            );
            // Matches upstream `CalcOffence.lua:5432` where `Max` is assigned the average.
            out.set(&format!("{prefix}{ailment}{kind}Max"), ailment_avg * more);
        }
    }
    damage
}

/// Enemy poise threshold of an ailment from the monster table and enemy modifiers.
fn enemy_poise_threshold(inp: &ExtraOffenseInput<'_>, ailment: &str, table_base: f64) -> f64 {
    let mut names = vec!["PoiseThreshold".to_owned(), format!("{ailment}Threshold")];
    if ailment == "HeavyStun" {
        names.push("EnemyStunThreshold".to_owned());
    }
    if matches!(ailment, "Freeze" | "Electrocute") {
        names.push("EnemyAilmentThreshold".to_owned());
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let mult = mod_mult(&inp.env.enemy_db, &EvalConfig::default(), &refs);
    (table_base * mult).floor().max(1.0)
}

/// Increased and more Heavy Stun buildup that apply to the buildup of another ailment instead
/// (`CalcOffence.lua:1121-1145`). They do not depend on the skill.
fn converted_stun_buildup(inp: &ExtraOffenseInput<'_>, ailment: &str) -> (f64, f64) {
    let cfg = EvalConfig::default();
    let flag = match ailment {
        "Pin" => "PinBuildupInsteadOfHeavyStunBuildup",
        "Freeze" => "FreezeBuildupInsteadOfStunBuildup",
        _ => return (0.0, 1.0),
    };
    if !inp.db.flag(&[flag], &cfg) {
        return (0.0, 1.0);
    }
    let names = ["EnemyHeavyStunBuildup"];
    (
        inp.db.sum(ModType::Inc, &names, &cfg),
        inp.db.more(&names, &cfg),
    )
}

/// Average Heavy Stun multiplier of a skill that uses a Ruthless Blow once in a number of hits
/// (`CalcOffence.lua:3818-3833`).
fn ruthless_stun_multiplier(inp: &ExtraOffenseInput<'_>, cfg: &EvalConfig) -> f64 {
    let count = inp.db.sum(ModType::Base, &["RuthlessBlowMaxCount"], cfg);
    if count <= 0.0 || !inp.env.mode.combat() {
        return 1.0;
    }
    let multiplier = inp
        .db
        .sum(ModType::Base, &["RuthlessBlowStunMultiplier"], cfg);
    let chance = (100.0 / count).round();
    1.0 + chance / 100.0 * multiplier / 100.0
}

/// Increased and more buildup modifiers of the player and the enemy.
fn buildup_modifiers(inp: &ExtraOffenseInput<'_>, cfg: &EvalConfig, ailment: &str) -> (f64, f64) {
    let ailment_name = format!("Enemy{ailment}Buildup");
    let player_names = [ailment_name.as_str(), "EnemyImmobilisationBuildup"];
    let pin_instead = inp
        .db
        .flag(&[&format!("PinBuildupInsteadOf{ailment}Buildup")], cfg);
    let inc_names = if pin_instead {
        &player_names[1..]
    } else {
        &player_names[..]
    };
    let (converted_inc, converted_more) = converted_stun_buildup(inp, ailment);
    let inc = inp.db.sum(ModType::Inc, inc_names, cfg) + converted_inc;

    let mut enemy_names = vec![
        format!("{ailment}Buildup"),
        "ImmobilisationBuildup".to_owned(),
    ];
    if ailment == "HeavyStun" {
        enemy_names.push("StunBuildup".to_owned());
    }
    let enemy_refs: Vec<&str> = enemy_names.iter().map(String::as_str).collect();
    let ruthless = if ailment == "HeavyStun" {
        ruthless_stun_multiplier(inp, cfg)
    } else {
        1.0
    };
    let more = inp.db.more(&player_names, cfg)
        * converted_more
        * ruthless
        * mod_mult(&inp.env.enemy_db, &EvalConfig::default(), &enemy_refs);
    (inc, more)
}

/// Writes the duration multiplier of Freeze of each pass, and averaged over the passes
/// (`CalcOffence.lua:6061`).
pub(super) fn record_freeze_duration(inp: &ExtraOffenseInput<'_>, out: &mut CalcOutput) {
    let enemy = inp.env.enemy_db.sum(
        ModType::Inc,
        &[
            "SelfFreezeDuration",
            "SelfElementalAilmentDuration",
            "SelfAilmentDuration",
            "HoarfrostFreezeDuration",
        ],
        &EvalConfig::default(),
    );
    let names = [
        "EnemyFreezeDuration",
        "EnemyAilmentDuration",
        "EnemyElementalAilmentDuration",
    ];
    let mut total = 0.0;
    for (prefix, pass) in pass_tables(inp) {
        let inc = inp.db.sum(ModType::Inc, &names, &pass.cfg);
        out.set(
            &format!("{prefix}FreezeDurationMod"),
            1.0 + (inc + enemy) / 100.0,
        );
        total += inc;
    }
    let hands = f64::from(u8::try_from(inp.passes.len()).unwrap_or(1));
    out.set("FreezeDurationMod", 1.0 + (total / hands + enemy) / 100.0);
}

pub(super) fn record_buildups(inp: &ExtraOffenseInput<'_>, out: &mut CalcOutput) {
    let table_base = inp
        .constants
        .monster_tables
        .poise_threshold
        .at_level(inp.env.enemy_level);

    let shield = inp.setup.skill_flags.contains("shieldAttack");
    let prefixes = output_prefixes(inp.is_attack, shield);
    for (pass_idx, pass) in inp.passes.iter().enumerate() {
        let cfg = &pass.cfg;
        let is_hit = cfg.flags.contains(ModFlags::HIT);
        let table = (inp.is_attack || pass_idx == 0).then(|| prefixes[pass_idx]);
        let crit_cfg = crit_cfg(cfg, true);

        for (ailment, scales_from, scale) in POISE_SCALES {
            let damage = poise_source_damage(inp, pass, ailment, scales_from, table, out);
            let enemy_poise = enemy_poise_threshold(inp, ailment, table_base);
            let scale = scale(&inp.env.game_constants);
            let buildup = |cfg| {
                let (inc, more) = buildup_modifiers(inp, cfg, ailment);
                scale / enemy_poise * (1.0 + inc / 100.0) * more * 100.0
            };
            let buildup = BuildupScale {
                hit: buildup(cfg),
                crit: buildup(&crit_cfg),
            };
            let avg_buildup =
                if is_hit && !is_fake_hit(cfg) && !inp.db.flag(&[&format!("Cannot{ailment}")], cfg)
                {
                    damage.average_buildup(buildup)
                } else {
                    0.0
                };
            out.set(&format!("{ailment}BuildupAvg"), avg_buildup);
            if let Some(b) = out.breakdown() {
                calcs::offense::ailments::buildup(
                    b,
                    inp.env,
                    ailment,
                    enemy_poise,
                    &damage,
                    buildup,
                );
            }
        }
    }
}
