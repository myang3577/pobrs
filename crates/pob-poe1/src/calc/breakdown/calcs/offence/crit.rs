//! Critical strike chance, multiplier, and effect (`CalcOffence.lua:3075-3315`, `:4042-4070`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, g, ne};

/// The steps of the critical strike chance of one pass (upstream's locals).
#[derive(Debug, Clone, Default)]
pub(in crate::calc) struct CritSteps {
    /// Number of repeats, when the chance is the average of crits on the final repeat only.
    pub final_repeat: Option<f64>,
    /// Whether the chance has its own steps, which an override to 100% skips.
    pub scaled: bool,
    /// Base chance of the weapon or the skill, or the override.
    pub base: f64,
    /// Added base chance.
    pub added: f64,
    pub inc: f64,
    pub more: f64,
    /// `" from main weapon"`, `" from parent main weapon"`, or empty.
    pub source: &'static str,
    /// Chance before the cap.
    pub pre_cap: f64,
    /// Chance before luck (`PreEffectiveCritChance`).
    pub pre_effective: f64,
    /// Whether the calculation uses the effective chance against the enemy.
    pub effective: bool,
    /// How the chance rolls more than once.
    pub luck: Option<Luck>,
    /// Chance after luck.
    pub pre_bifurcate: f64,
    pub bifurcate: bool,
    /// Whether every 3rd, 5th, and 6th use crits.
    pub every: [bool; 3],
    /// Chance after the guaranteed crits of every nth use.
    pub pre_hit_check: f64,
    pub accuracy_chance: f64,
    /// Final chance (`CritChance`).
    pub chance: f64,
}

/// How a critical strike chance rolls more than once.
#[derive(Debug, Clone, Copy)]
pub(in crate::calc) enum Luck {
    /// Lucky, with this number of extra rolls.
    Lucky(u32),
    /// Unexciting: the median of three rolls.
    Unexciting,
}

/// `breakdown.CritChance` and `breakdown.PreEffectiveCritChance` (`CalcOffence.lua:3093-3200`).
pub(in crate::calc) fn chance(b: &mut Breakdowns, steps: &CritSteps) {
    if let Some(repeats) = steps.final_repeat {
        b.set(
            "CritChance",
            vec![
                "100%".to_owned(),
                format!("/ {} ^8(number of repeats)", d(repeats)),
                format!("= {}% average critical strike chance", f(steps.chance, 2)),
            ],
        );
        return;
    }
    if !steps.scaled || !ne(steps.chance, steps.base) {
        return;
    }
    let mut lines = vec![if steps.added == 0.0 {
        format!("{} ^8(base{})", g(steps.base + steps.added), steps.source)
    } else {
        format!(
            "({} + {}) ^8(base{})",
            g(steps.base),
            g(steps.added),
            steps.source
        )
    }];
    if steps.inc != 0.0 {
        lines.push(format!(
            "x {} ^8(increased/reduced)",
            f(1.0 + steps.inc / 100.0, 2)
        ));
    }
    if ne(steps.more, 1.0) {
        lines.push(format!("x {} ^8(more/less)", f(steps.more, 2)));
    }
    lines.push(format!("= {}% ^8(crit chance)", f(steps.pre_effective, 2)));
    if steps.pre_cap > 100.0 {
        let over = steps.pre_cap - 100.0;
        lines.push(format!(
            "Crit is overcapped by {}% ({}% increased Critical Strike Chance)",
            f(over, 2),
            d(over / steps.more / (steps.base + steps.added) * 100.0)
        ));
    }
    b.set("PreEffectiveCritChance", lines.clone());
    if steps.effective {
        effective_steps(&mut lines, steps);
    }
    if steps.effective && steps.accuracy_chance < 100.0 {
        lines.push("Crit confirmation roll:".to_owned());
        lines.push(format!("{}%", f(steps.pre_hit_check, 2)));
        lines.push(format!(
            "x {} ^8(chance to hit)",
            f(steps.accuracy_chance / 100.0, 2)
        ));
        lines.push(format!("= {}%", f(steps.chance, 2)));
    }
    b.set("CritChance", lines);
}

fn effective_steps(lines: &mut Vec<String>, steps: &CritSteps) {
    let lucky = steps.pre_effective / 100.0;
    match steps.luck {
        Some(Luck::Unexciting) => {
            lines.push("Crit Chance is Unexciting:".to_owned());
            lines.push(format!(
                "(3 x {}^ 2) - (2 x {}^ 3)",
                f(lucky, 4),
                f(lucky, 4)
            ));
        }
        Some(Luck::Lucky(rolls)) => {
            lines.push("Crit Chance is Lucky:".to_owned());
            lines.push(format!("1 - (1 - {})^ {}", f(lucky, 4), rolls + 1));
        }
        None => {}
    }
    if steps.luck.is_some() {
        lines.push(format!("= {}%", f(steps.pre_bifurcate, 2)));
    }
    let mut skill_use = steps.pre_bifurcate;
    if steps.bifurcate {
        let chance = steps.pre_bifurcate / 100.0;
        skill_use = (1.0 - (1.0 - chance).powi(2)) * 100.0;
        lines.push("Critical Strike Bifurcates:".to_owned());
        lines.push(format!(
            "1 - (1 - {}) x (1 - {})",
            f(chance, 4),
            f(chance, 4)
        ));
        lines.push(format!("= {}%", f(skill_use, 2)));
    }
    let uses = [(3.0, "3rd"), (5.0, "5th"), (6.0, "6th")];
    for ((uses, nth), every) in uses.into_iter().zip(steps.every) {
        if every {
            let gain = ((uses - 1.0) * skill_use + 100.0) / uses - skill_use;
            lines.push(format!("+ {}% ^8(crit every {nth} use)", f(gain, 2)));
        }
    }
    if steps.every.contains(&true) {
        lines.push(format!("= {}%", f(steps.pre_hit_check, 2)));
    }
}

/// `breakdown.CritMultiplier` against an enemy that takes more extra damage from critical strikes
/// (`CalcOffence.lua:3255-3261`).
pub(in crate::calc) fn multiplier(b: &mut Breakdowns, added: f64, enemy_inc: f64, extra: f64) {
    if !ne(enemy_inc, 1.0) {
        return;
    }
    b.set(
        "CritMultiplier",
        vec![
            format!("{}% ^8(additional extra damage)", d(added / 100.0)),
            format!(
                "x {} ^8(increased/reduced extra crit damage taken by enemy)",
                f(enemy_inc, 2)
            ),
            format!("= {}% ^8(extra crit damage)", d(extra * 100.0)),
        ],
    );
}

/// `breakdown.CritBifurcates` (`CalcOffence.lua:3286-3297`).
pub(in crate::calc) fn bifurcates(
    b: &mut Breakdowns,
    (pre_bifurcate, use_chance): (f64, f64),
    effective_chance: f64,
    bifurcates: f64,
) {
    let both = pre_bifurcate * pre_bifurcate / 100.0 * use_chance;
    let mut lines = vec![
        format!("{}% ^8(pre-bifurcate crit chance)", f(pre_bifurcate, 2)),
        format!("x {}%", f(pre_bifurcate, 2)),
    ];
    if use_chance < 1.0 {
        lines.push(format!(
            "x {}% ^8(uses that can bifurcate)",
            f(use_chance * 100.0, 2)
        ));
    }
    lines.push(format!(
        "= {}% ^8(chance both crit rolls succeed)",
        f(both, 2)
    ));
    lines.push(format!(
        "/ {}% ^8(effective crit chance)",
        f(effective_chance, 2)
    ));
    lines.push(format!("= {} ^8(crit Bifurcates effect)", f(bifurcates, 2)));
    b.set("CritBifurcates", lines);
}

/// `breakdown.CritEffect` (`CalcOffence.lua:3306-3313`).
pub(in crate::calc) fn effect(b: &mut Breakdowns, chance: f64, multiplier: f64, effect: f64) {
    if !ne(effect, 1.0) {
        return;
    }
    let chance = chance / 100.0;
    b.set(
        "CritEffect",
        vec![
            format!(
                "(1 - {}) ^8(portion of damage from non-crits)",
                f(chance, 4)
            ),
            format!(
                "+ [ ({} x {}) ^8(portion of damage from crits)",
                f(chance, 4),
                g(multiplier)
            ),
            format!("= {}", f(effect, 3)),
        ],
    );
}

/// `breakdown.PreEffectiveCritChance` and `breakdown.CritChance` of an attack after the passes of
/// its weapons (`CalcOffence.lua:4042-4069`). `hands` has the chances of both weapons.
pub(in crate::calc) fn combine(
    b: &mut Breakdowns,
    prefix: &str,
    hands: Option<[(f64, f64); 2]>,
    averages: (f64, f64),
) {
    for (index, name) in ["PreEffectiveCritChance", "CritChance"]
        .into_iter()
        .enumerate()
    {
        b.remove(name);
        let Some(hands) = hands else {
            super::hands::copy(b, &format!("{prefix}{name}"), name);
            continue;
        };
        let mut lines = vec!["Both weapons:".to_owned()];
        for ((label, hand), values) in [("Main Hand", "MainHand."), ("Off Hand", "OffHand.")]
            .into_iter()
            .zip(hands)
        {
            lines.push(format!("{label}:"));
            let value = if index == 0 { values.0 } else { values.1 };
            match b.get(&format!("{hand}{name}")) {
                Some(own) => lines.extend(own.lines.iter().cloned()),
                None => lines.push(format!("{}%", f(value, 2))),
            }
        }
        let average = if index == 0 { averages.0 } else { averages.1 };
        lines.push(format!("= {}% ^8(average)", f(average, 2)));
        b.set(name, lines);
    }
}
