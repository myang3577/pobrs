//! Accuracy, chance to hit, and speed of a pass (`CalcOffence.lua:2857-3285`).

use pob_core::breakdown::lua_format::{d, f, g, ne, num};
use pob_core::breakdown::{Breakdowns, MultiChain};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{PassBreakdowns, enemy_level_line, scaled};
use crate::calc::items::Weapon;
use crate::calc::offense::{
    HandResult, PassContext, ReloadStats, distance_penalty, enemy_evasion, is_fake_hit,
    is_self_cast, is_weapon_attack, raw_hit_chance, repeats,
};

/// Distances in meters of the hit chances that upstream shows.
const DISTANCES: [f64; 3] = [2.0, 5.0, 9.0];

/// `breakdown.Accuracy` and `breakdown.AccuracyHitChance` (`CalcOffence.lua:2878-2990`).
pub(super) fn accuracy(b: &mut Breakdowns, ctx: &PassContext<'_>, hand: &HandResult) {
    let (db, cfg) = (ctx.db, &hand.cfg);
    let names = ["Accuracy"];
    let vs_names = ["Accuracy", "AccuracyVsEnemy"];
    let base = db.sum(ModType::Base, &names, cfg);
    let inc = db.sum(ModType::Inc, &names, cfg);
    let more = db.more(&names, cfg);
    let base_vs = db.sum(ModType::Base, &vs_names, cfg);
    let inc_vs = db.sum(ModType::Inc, &vs_names, cfg);
    let more_vs = db.more(&vs_names, cfg);
    let distance = ctx.env.enemy_distance();
    let penalty = distance_penalty(ctx.env, db, cfg, distance);
    let accuracy = (base * (1.0 + inc / 100.0) * more).floor().max(0.0);
    let vs_base = (base_vs * (1.0 + inc_vs / 100.0) * more_vs)
        .floor()
        .max(0.0);
    let no_penalty = db.flag(&["NoAccuracyDistancePenalty"], cfg);
    let vs_enemy = if no_penalty {
        vs_base
    } else {
        (vs_base * penalty).floor()
    };
    let mut lines = Vec::new();
    let chain = MultiChain::new(Some((format!("{} ^8(base)", g(base)), base)));
    scaled(chain, inc, more)
        .total(format!("= {}", g(accuracy)))
        .write(&mut lines);
    if ne(accuracy, vs_enemy) {
        lines.push(String::new());
        let chain = MultiChain::new(Some((format!("{} ^8(base)", g(base_vs)), base_vs)))
            .label("Effective Accuracy vs Enemy")
            .factor(format!("{} ^8(distance penalty)", f(penalty, 2)), penalty);
        scaled(chain, inc_vs, more_vs)
            .total(format!("= {}", g(vs_enemy)))
            .write(&mut lines);
    }
    b.set("Accuracy", lines);
    if !is_weapon_attack(cfg) || is_fake_hit(cfg) {
        return;
    }
    // An attack that cannot be evaded has no accuracy inputs.
    let evasion = hand.accuracy.map(|inputs| inputs.enemy_evasion);
    accuracy_hit_chance(b, ctx, hand, (distance / 10.0, vs_enemy, vs_base), evasion);
}

/// The text of a hit chance at one distance.
struct DistanceChance {
    distance: f64,
    capped: f64,
    excess: Option<f64>,
}

fn accuracy_hit_chance(
    b: &mut Breakdowns,
    ctx: &PassContext<'_>,
    hand: &HandResult,
    (enemy_distance, vs_enemy, vs_base): (f64, f64, f64),
    evasion: Option<f64>,
) {
    let (db, cfg, env) = (ctx.db, &hand.cfg, ctx.env);
    let enemy_evasion = evasion.unwrap_or_else(|| enemy_evasion(env));
    let hit_mod =
        (1.0 + db.sum(ModType::Inc, &["HitChance"], cfg) / 100.0) * db.more(&["HitChance"], cfg);
    let exceeds = db.flag(&["Condition:HitChanceCanExceed100"], cfg);
    let no_penalty = db.flag(&["NoAccuracyDistancePenalty"], cfg);
    let mut lines = vec![
        enemy_level_line(env),
        format!("Enemy evasion: {}", num(enemy_evasion)),
        String::new(),
        "Approximate hit chance at:".to_owned(),
    ];
    let mut distances = vec![enemy_distance];
    for distance in DISTANCES {
        let last = distances.last().copied().unwrap_or(distance);
        if distance < last {
            distances.insert(distances.len() - 1, distance);
        } else if distance > last {
            distances.push(distance);
        }
    }
    let cannot_be_evaded = evasion.is_none();
    for distance in distances {
        let current = !ne(distance, enemy_distance);
        let adjusted = if current {
            vs_enemy
        } else if no_penalty {
            vs_base.floor()
        } else {
            (vs_base * distance_penalty(env, db, cfg, distance * 10.0)).floor()
        };
        let capped = if current {
            hand.acc_hit_chance
        } else if cannot_be_evaded {
            100.0
        } else {
            raw_hit_chance(adjusted, enemy_evasion, true) * hit_mod
        };
        let uncapped = (raw_hit_chance(adjusted, enemy_evasion, false) * hit_mod).max(capped);
        let entry = DistanceChance {
            distance,
            capped,
            excess: (exceeds && uncapped > 100.0).then_some(uncapped - capped),
        };
        lines.push(distance_line(&entry, current));
    }
    if exceeds {
        lines.push(String::new());
        lines.push(
            "^8Note: Your hit chance can exceed 100%.\nExcess values are shown as (+x%)".to_owned(),
        );
        lines.push(String::new());
    }
    b.set("AccuracyHitChance", lines);
}

/// Spaces that align a number of `len` characters (`buffers` of upstream).
fn pad(len: usize, widths: &[&'static str]) -> &'static str {
    widths.get(len.wrapping_sub(1)).copied().unwrap_or("")
}

fn distance_line(entry: &DistanceChance, current: bool) -> String {
    const DIST: [&str; 4] = ["     ", "   ", "  ", ""];
    const CHANCE: [&str; 3] = ["    ", "  ", ""];
    let distance = num(entry.distance);
    let capped = num(entry.capped);
    let excess = entry.excess.map_or_else(String::new, |excess| {
        let text = num(excess);
        format!(" ^8(+{}{text}%)", pad(text.len() + 1, &CHANCE))
    });
    format!(
        "{}{distance}m: {}{capped}%{excess}{}",
        pad(distance.len(), &DIST),
        pad(capped.len(), &CHANCE),
        if current { " ^8(current config)" } else { "" }
    )
}

/// `breakdown.HitChance` of a pass that the enemy can block (`CalcOffence.lua:2985-2997`).
pub(super) fn hit_chance(b: &mut Breakdowns, hand: &HandResult) {
    if hand.enemy_block <= 0.0 {
        return;
    }
    let mut lines = Vec::new();
    if hand.acc_hit_chance < 100.0 {
        lines.push(format!(
            "Accuracy Hit Chance: {}%",
            num(hand.acc_hit_chance)
        ));
    }
    lines.push(format!("Enemy Block Chance: {}%", num(hand.enemy_block)));
    lines.push(format!("Approximate hit chance: {}%", num(hand.hit_chance)));
    b.set("HitChance", lines);
}

/// `breakdown.Speed` and `breakdown.Time` of a pass whose speed comes from its base time, and
/// the breakdowns of the reload of a crossbow (`CalcOffence.lua:3205-3283`).
pub(super) fn speed(
    b: &mut PassBreakdowns,
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand: &HandResult,
) {
    if let Some((use_rate, charge_rate)) = hand.plague_speed {
        b.own.set(
            "Speed",
            vec![
                format!("{} ^8(maximum uses per second)", f(use_rate, 3)),
                format!("{} ^8(full charges per second)", f(charge_rate, 3)),
                format!(
                    "= {} ^8(full releases per second, limited by the lower rate)",
                    f(hand.speed, 3)
                ),
            ],
        );
        return;
    }
    let Some(base_time) = hand.base_time else {
        return;
    };
    let (db, cfg) = (ctx.db, &hand.cfg);
    let inc = db.sum(ModType::Inc, &["Speed"], cfg);
    let more = db.more(&["Speed"], cfg);
    let action = if ctx.setup.skill_flags.contains("totem") {
        1.0 + ctx
            .env
            .db
            .sum(ModType::Inc, &["TotemActionSpeed"], &EvalConfig::default())
            / 100.0
    } else if is_self_cast(ctx.setup) {
        ctx.action_speed
    } else {
        1.0
    };
    let rate_chain = |total: String| {
        let base = MultiChain::new(Some((
            format!("{} ^8(base)", f(1.0 / base_time, 2)),
            1.0 / base_time,
        )));
        scaled(base, inc, more)
            .factor(
                format!("{} ^8(action speed modifier)", f(action, 2)),
                action,
            )
            .total(total)
    };
    let mut lines = Vec::new();
    rate_chain(format!("= {} ^8casts per second", f(hand.cast_rate, 2))).write(&mut lines);
    if let Some(reload) = hand.reload
        && let Some(base_reload) = weapon.and_then(|w| w.reload_time)
    {
        let mut firing = Vec::new();
        rate_chain(format!("= {} ^8bolts per second", f(reload.firing_rate, 2))).write(&mut firing);
        b.skill.set("FiringRate", firing);
        lines = reload_lines(&mut b.skill, (ctx, hand), &reload, (base_reload, inc, more));
    }
    if let Some(cooldown) = hand.cooldown
        && 1.0 / cooldown < hand.cast_rate
        && !db.flag(&["CooldownDoesNotLimitSkillSpeed"], cfg)
    {
        let repeats = repeats(ctx.db, cfg, &ctx.setup.types);
        lines.push("\n".to_owned());
        lines.push(format!("1 / {} ^8(skill cooldown)", f(cooldown, 2)));
        if repeats > 1.0 {
            lines.push(format!("x {} ^8(repeat count)", d(repeats)));
        }
        lines.push(format!(
            "= {} ^8(casts per second)",
            f(repeats / cooldown, 2)
        ));
        lines.push("\n".to_owned());
        lines.push(format!("= {} ^8(lower of cast rates)", f(hand.speed, 2)));
    }
    b.own.set("Speed", lines);
    let time_mod = (1.0 + db.sum(ModType::Inc, &["SkillAttackTime"], cfg) / 100.0)
        * db.more(&["SkillAttackTime"], cfg);
    if time_mod > 0.0 {
        let time = if hand.speed == 0.0 {
            0.0
        } else {
            1.0 / hand.speed
        };
        let mut time_lines = Vec::new();
        let base = 1.0 / (hand.speed * time_mod);
        MultiChain::new(Some((format!("{} ^8(base)", f(base, 2)), base)))
            .factor(format!("{} ^8(total modifier)", f(time_mod, 2)), time_mod)
            .total(format!("= {} ^8seconds per attack", f(time, 2)))
            .write(&mut time_lines);
        b.own.set("Time", time_lines);
    }
}

/// `TotalFiringTime` and `ReloadTime` of a crossbow, and the lines of its speed.
fn reload_lines(
    b: &mut Breakdowns,
    (ctx, hand): (&PassContext<'_>, &HandResult),
    reload: &ReloadStats,
    (base_reload, inc, more): (f64, f64, f64),
) -> Vec<String> {
    let (db, cfg) = (ctx.db, &hand.cfg);
    b.set(
        "TotalFiringTime",
        vec![
            format!("  1.00s / {} ^8(firing rate)", f(reload.firing_rate, 2)),
            format!("= {}s ^8(time per bolt)", f(1.0 / reload.firing_rate, 2)),
            "\n".to_owned(),
            format!("  {}s ^8(time per bolt)", f(1.0 / reload.firing_rate, 2)),
            format!(
                "x {} ^8(eff. bolt count)",
                f(reload.effective_bolt_count, 2)
            ),
            format!(
                "= {}s ^8(total firing time)",
                f(reload.total_firing_time, 2)
            ),
        ],
    );
    let inc_reload = db.sum(ModType::Inc, &["ReloadSpeed"], cfg);
    let more_reload = db.more(&["ReloadSpeed"], cfg);
    b.set(
        "ReloadTime",
        vec![
            format!("  1.00s / {} ^8(base reload time)", f(base_reload, 2)),
            format!("= {} ^8(base reload rate)", f(1.0 / base_reload, 2)),
            "\n".to_owned(),
            "^8Note: modifiers to attack speed also affect reload speed".to_owned(),
            format!(
                "x {} ^8(increased/reduced)",
                f(1.0 + inc_reload / 100.0 + inc / 100.0, 2)
            ),
            format!("x {} ^8(more/less)", f(more_reload * more, 2)),
            format!("= {} ^8(reload rate)", f(reload.reload_rate, 2)),
            "\n".to_owned(),
            format!("   1.00s / {} ^8(reload rate)", f(reload.reload_rate, 2)),
            format!("= {}s ^8(reload time)", f(reload.reload_time, 2)),
        ],
    );
    let attack_time = reload.total_firing_time + reload.effective_reload_time;
    vec![
        format!(
            "  {}s ^8(total firing time)",
            f(reload.total_firing_time, 2)
        ),
        format!(
            "+ {}s ^8(eff. reload time)",
            f(reload.effective_reload_time, 2)
        ),
        format!("= {}s ^8(total attack time)", f(attack_time, 2)),
        "\n".to_owned(),
        format!("  {}s ^8(total attack time)", f(attack_time, 2)),
        format!(
            "/ {} ^8(eff. bolt count)",
            f(reload.effective_bolt_count, 2)
        ),
        format!("= {}s ^8(eff. attack time)", f(1.0 / hand.speed, 2)),
        "\n".to_owned(),
        format!(" 1 / {}s ^8(eff. attack time)", f(1.0 / hand.speed, 2)),
        format!("= {} ^8(eff. attack rate)", f(hand.speed, 2)),
    ]
}
