//! Accuracy, hit chance, speed, and DPS of the hits of a skill (`CalcOffence.lua:2202-2630`,
//! `:4093-4140`).

use pob_core::breakdown::lua_format::{d, f, g, ne, num};
use pob_core::breakdown::{Breakdowns, MultiChain};

use super::hands;

/// Base, increased, and more modifiers of an accuracy rating, and the rating.
pub(in crate::calc) struct Rating {
    pub base: f64,
    pub inc: f64,
    pub more: f64,
    pub total: f64,
}

fn rating_chain(rating: &Rating) -> MultiChain {
    MultiChain::new(Some((format!("{} ^8(base)", g(rating.base)), rating.base)))
        .factor(
            format!("{} ^8(increased/reduced)", f(1.0 + rating.inc / 100.0, 2)),
            1.0 + rating.inc / 100.0,
        )
        .factor(format!("{} ^8(more/less)", f(rating.more, 2)), rating.more)
        .total(format!("= {}", g(rating.total)))
}

/// `breakdown.Accuracy` (`CalcOffence.lua:2226-2244`).
pub(in crate::calc) fn accuracy(b: &mut Breakdowns, own: &Rating, versus: &Rating) {
    let mut lines = Vec::new();
    rating_chain(own).write(&mut lines);
    if ne(own.total, versus.total) {
        lines.push(String::new());
        rating_chain(versus)
            .label("Effective Accuracy vs Enemy")
            .write(&mut lines);
    }
    b.set("Accuracy", lines);
}

/// `breakdown.Accuracy` of an off hand that uses the accuracy of the main hand
/// (`CalcOffence.lua:2252`).
pub(in crate::calc) fn main_hand_accuracy(b: &mut Breakdowns, accuracy: f64) {
    b.set(
        "Accuracy",
        vec![format!(
            "Using Main Hand Accuracy due to Mastery: {}",
            num(accuracy)
        )],
    );
}

/// `breakdown.AccuracyHitChance` (`CalcOffence.lua:2263`).
pub(in crate::calc) fn accuracy_hit_chance(
    b: &mut Breakdowns,
    (level, configured): (u32, bool),
    evasion: f64,
    chance: f64,
) {
    let source = if configured {
        " ^8(overridden from the Configuration tab"
    } else {
        " ^8(can be overridden in the Configuration tab)"
    };
    b.set(
        "AccuracyHitChance",
        vec![
            format!("Enemy level: {level}{source}"),
            format!("Enemy evasion: {}", num(evasion)),
            format!("Approximate hit chance: {}%", num(chance)),
        ],
    );
}

/// `breakdown.HitChance` of a pass against an enemy that blocks (`CalcOffence.lua:2281-2293`).
pub(in crate::calc) fn block_hit_chance(
    b: &mut Breakdowns,
    accuracy_chance: f64,
    block: f64,
    chance: f64,
) {
    if block <= 0.0 {
        return;
    }
    let mut lines = Vec::new();
    if accuracy_chance < 100.0 {
        lines.push(format!("Accuracy Hit Chance: {}%", num(accuracy_chance)));
    }
    lines.push(format!("Enemy Block Chance: {}%", num(block)));
    lines.push(format!("Approximate hit chance: {}%", num(chance)));
    b.set("HitChance", lines);
}

/// What upstream's `breakdown.Speed` reads (`CalcOffence.lua:2473-2489`).
pub(in crate::calc) struct SpeedSteps {
    pub base_time: f64,
    pub inc: f64,
    pub more: f64,
    /// Action speed of the totem or of the player that applies, or 1.
    pub action: f64,
    pub cast_rate: f64,
    pub cooldown: Option<f64>,
    pub repeats: f64,
    pub speed: f64,
    pub time: f64,
    /// `calcLib.mod(skillModList, skillCfg, "SkillAttackTime")`.
    pub attack_time_mod: f64,
}

/// `breakdown.Speed` and `breakdown.Time` of a skill that the player uses
/// (`CalcOffence.lua:2473-2502`).
pub(in crate::calc) fn speed(b: &mut Breakdowns, speed: &SpeedSteps) {
    let mut lines = Vec::new();
    let base = 1.0 / speed.base_time;
    MultiChain::new(Some((format!("{} ^8(base)", f(base, 2)), base)))
        .factor(
            format!("{} ^8(increased/reduced)", f(1.0 + speed.inc / 100.0, 2)),
            1.0 + speed.inc / 100.0,
        )
        .factor(format!("{} ^8(more/less)", f(speed.more, 2)), speed.more)
        .factor(
            format!("{} ^8(action speed modifier)", f(speed.action, 2)),
            speed.action,
        )
        .total(format!("= {} ^8casts per second", f(speed.cast_rate, 2)))
        .write(&mut lines);
    if let Some(cooldown) = speed.cooldown.filter(|cd| 1.0 / cd < speed.cast_rate) {
        lines.push("\n".to_owned());
        lines.push(format!("1 / {} ^8(skill cooldown)", f(cooldown, 2)));
        if speed.repeats > 1.0 {
            lines.push(format!("x {} ^8(repeat count)", d(speed.repeats)));
        }
        lines.push(format!(
            "= {} ^8(casts per second)",
            f(speed.repeats / cooldown, 2)
        ));
        lines.push("\n".to_owned());
        lines.push(format!("= {} ^8(lower of cast rates)", f(speed.speed, 2)));
    }
    b.set("Speed", lines);
    if speed.attack_time_mod > 0.0 {
        let base = 1.0 / (speed.speed * speed.attack_time_mod);
        let mut lines = Vec::new();
        MultiChain::new(Some((format!("{} ^8(base)", f(base, 2)), base)))
            .factor(
                format!("{} ^8(total modifier)", f(speed.attack_time_mod, 2)),
                speed.attack_time_mod,
            )
            .total(format!("= {} ^8seconds per attack", f(speed.time, 2)))
            .write(&mut lines);
        b.set("Time", lines);
    }
}

/// Speed and hit chance of both weapons (`CalcOffence.lua:2554-2598`).
pub(in crate::calc) struct BothWeapons {
    /// Speed and hit chance of the main hand and the off hand.
    pub hands: Option<[(f64, f64); 2]>,
    pub off_hand_speed: bool,
    pub speed: f64,
    pub hit_chance: f64,
}

/// `breakdown.Speed` and `breakdown.HitChance` of an attack after the passes of its weapons
/// (`CalcOffence.lua:2554-2598`). `prefix` is the prefix of the weapon pass of a skill that
/// attacks with one weapon.
pub(in crate::calc) fn combine_speed(b: &mut Breakdowns, prefix: &str, both: &BothWeapons) {
    if both.off_hand_speed {
        b.set(
            "Speed",
            vec![
                "Use Offhand Weapon Attack Speed:".to_owned(),
                format!("= {}", f(both.speed, 2)),
            ],
        );
    } else if let Some([main, off]) = both.hands {
        b.set(
            "Speed",
            vec![
                "Both weapons:".to_owned(),
                format!("2 / (1 / {} + 1 / {})", f(main.0, 2), f(off.0, 2)),
                format!("= {}", f(both.speed, 2)),
            ],
        );
    }
    if let Some([main, off]) = both.hands {
        b.set(
            "HitChance",
            vec![
                "Both weapons:".to_owned(),
                format!("{}% ^8(main hand)", f(main.1, 2)),
                format!("{}% ^8(off hand)", f(off.1, 2)),
                format!("= {}% ^8(average)", f(both.hit_chance, 2)),
            ],
        );
    } else {
        let hit = format!("{prefix}HitChance");
        let from = if b.get(&hit).is_some() {
            hit
        } else {
            format!("{prefix}AccuracyHitChance")
        };
        b.remove("HitChance");
        hands::copy(b, &from, "HitChance");
        if b.get("Speed").is_none() {
            hands::copy(b, &format!("{prefix}Speed"), "Speed");
        }
    }
}

/// `breakdown.HitTime` and `breakdown.HitSpeed` (`CalcOffence.lua:2601-2627`).
pub(in crate::calc) fn hit_speed(
    b: &mut Breakdowns,
    (time_override, multiplier): (bool, Option<f64>),
    (attack, triggered): (bool, bool),
    (time, hit_time, cooldown, hit_speed): (f64, f64, Option<f64>, f64),
) {
    if time_override {
        b.set(
            "HitSpeed",
            vec![
                format!("1 / {} ^8(hit time override)", f(hit_time, 2)),
                format!("= {}", f(hit_speed, 2)),
            ],
        );
        return;
    }
    let Some(multiplier) = multiplier else {
        return;
    };
    let mut lines = Vec::new();
    if ne(multiplier.floor(), multiplier) {
        lines.push(format!(
            "^x5CF0BBNOTE: First stage has a {}x channel time multiplier",
            f(multiplier - multiplier.floor(), 2)
        ));
    }
    let kind = if attack { "attack" } else { "cast" };
    lines.push(format!("{} ^8({kind} time)", f(time, 2)));
    lines.push(format!(
        "x {} ^8(channel time multiplier)",
        f(multiplier, 2)
    ));
    lines.push(format!("= {}", f(hit_time, 2)));
    b.set("HitTime", lines);
    let first = match cooldown {
        Some(cd) if triggered => format!(
            "1 / min({}, {}) ^8min(hit time, cooldown)",
            f(hit_time, 2),
            f(cd, 2)
        ),
        Some(cd) => format!(
            "1 / ({} + {}) ^8(hit time + cooldown)",
            f(hit_time, 2),
            f(cd, 2)
        ),
        None => format!("1 / {} ^8(hit time)", f(hit_time, 2)),
    };
    b.set("HitSpeed", vec![first, format!("= {}", f(hit_speed, 2))]);
}

/// What upstream's `breakdown.TotalDPS` reads (`CalcOffence.lua:4100-4114`).
pub(in crate::calc) struct TotalDps {
    pub attack: bool,
    pub triggered: bool,
    pub average_damage: f64,
    pub hit_speed: Option<f64>,
    pub speed: f64,
    pub dps_multiplier: f64,
    pub quantity: f64,
    pub total: f64,
}

/// `breakdown.TotalDPS` (`CalcOffence.lua:4100-4114`).
pub(in crate::calc) fn total_dps(b: &mut Breakdowns, dps: &TotalDps) {
    let (hit, rate) = if dps.attack {
        ("average damage", "attack rate")
    } else if dps.triggered {
        ("average damage", "trigger rate")
    } else {
        ("average hit", "cast rate")
    };
    let mut lines = vec![
        format!("{} ^8({hit})", f(dps.average_damage, 1)),
        dps.hit_speed.map_or_else(
            || format!("x {} ^8({rate})", f(dps.speed, 2)),
            |hit_speed| format!("x {} ^8(hit rate)", f(hit_speed, 2)),
        ),
    ];
    if ne(dps.dps_multiplier, 1.0) {
        lines.push(format!(
            "x {} ^8(DPS multiplier for this skill)",
            g(dps.dps_multiplier)
        ));
    }
    if dps.quantity > 1.0 {
        lines.push(format!(
            "x {} ^8(quantity multiplier for this skill)",
            g(dps.quantity)
        ));
    }
    lines.push(format!("= {}", f(dps.total, 1)));
    b.set("TotalDPS", lines);
}
