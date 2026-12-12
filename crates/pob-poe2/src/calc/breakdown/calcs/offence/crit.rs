//! Critical hits of a pass (`CalcOffence.lua:3960-4195`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, g, ne};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use crate::calc::offence::hit::CritChanceParts;
use crate::calc::offence::{HandResult, PassContext};

/// `breakdown.CritChance`, `PreEffectiveCritChance`, `CritMultiplier`, `CritBifurcates`, and
/// `CritEffect` of a pass.
pub(super) fn write(b: &mut Breakdowns, ctx: &PassContext<'_>, hand: &HandResult) {
    let (db, cfg) = (ctx.db, &hand.cfg);
    let effective = ctx.env.mode.effective();
    let flag = |name: &str| effective && db.flag(&[name], cfg);
    let rolls = Rolls {
        lucky: flag("CritChanceLucky"),
        bifurcate: flag("BifurcateCrit"),
        inevitable: flag("InevitableCriticalHits"),
    };
    if let Some(parts) = hand.crit_parts
        && ne(hand.crit_chance, parts.base_crit)
    {
        let mut lines = chance_lines(ctx, hand, &parts);
        b.set("PreEffectiveCritChance", lines.clone());
        roll_lines(&mut lines, hand, effective, rolls);
        b.set("CritChance", lines);
    }
    if db.flag(&["NeverCrit"], cfg) {
        return;
    }
    multiplier(b, ctx, hand, (rolls.bifurcate, rolls.inevitable));
    let chance = hand.crit_chance / 100.0;
    let effect = 1.0 - chance + chance * hand.crit_multiplier;
    if ne(effect, 1.0) {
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
                    g(hand.crit_multiplier)
                ),
                format!("= {}", f(effect, 3)),
            ],
        );
    }
}

/// The rolls of a critical hit in the effective mode.
#[derive(Clone, Copy)]
struct Rolls {
    lucky: bool,
    bifurcate: bool,
    inevitable: bool,
}

/// The chance from its modifiers (`breakdown.PreEffectiveCritChance`).
fn chance_lines(ctx: &PassContext<'_>, hand: &HandResult, parts: &CritChanceParts) -> Vec<String> {
    let (db, cfg) = (ctx.db, &hand.cfg);
    let from = if db.flag(&["BaseCritFromMainHand"], cfg) {
        " from main weapon"
    } else if db.flag(&["AttackCritIsEqualToParentMainHand"], cfg) {
        " from parent main weapon"
    } else {
        ""
    };
    let mut lines = vec![if parts.base == 0.0 {
        format!("{} ^8(base{from})", g(parts.base_crit + parts.base))
    } else {
        format!(
            "({} + {}) ^8(base{from})",
            g(parts.base_crit),
            g(parts.base)
        )
    }];
    if parts.inc != 0.0 {
        lines.push(format!(
            "x {} ^8(increased/reduced)",
            f(1.0 + parts.inc / 100.0, 2)
        ));
    }
    if ne(parts.more, 1.0) {
        lines.push(format!("x {} ^8(more/less)", f(parts.more, 2)));
    }
    if parts.enemy != 0.0 {
        lines.push(format!("+ {} ^8(Critical Weakness)", g(parts.enemy)));
    }
    lines.push(format!(
        "= {}% ^8(crit chance)",
        f(hand.pre_effective_crit, 2)
    ));
    if parts.pre_cap > 100.0 {
        let over = parts.pre_cap - 100.0;
        lines.push(format!(
            "Crit is overcapped by {}% ({}% increased Critical Hit Chance)",
            f(over, 2),
            d(over / parts.more / (parts.base_crit + parts.base) * 100.0)
        ));
    }
    lines
}

/// The rolls after the chance from modifiers: the confirmation roll, lucky, bifurcated, and
/// inevitable critical hits.
fn roll_lines(lines: &mut Vec<String>, hand: &HandResult, effective: bool, rolls: Rolls) {
    let pre_lucky = if effective {
        hand.pre_effective_crit * hand.acc_hit_chance / 100.0
    } else {
        hand.pre_effective_crit
    };
    if effective && hand.acc_hit_chance < 100.0 {
        lines.push(String::new());
        lines.push("Crit confirmation roll:".to_owned());
        lines.push(format!("{}%", f(hand.pre_effective_crit, 2)));
        lines.push(format!(
            "x {} ^8(chance to hit)",
            f(hand.acc_hit_chance / 100.0, 2)
        ));
        lines.push(format!("= {}%", f(pre_lucky, 2)));
    }
    let pre_bifurcate = hand.pre_bifurcate_crit;
    if rolls.lucky {
        twice(lines, "Crit Chance is Lucky:", pre_lucky, pre_bifurcate);
    }
    let pre_inevitable = if rolls.bifurcate {
        (1.0 - (1.0 - pre_bifurcate / 100.0).powi(2)) * 100.0
    } else {
        pre_bifurcate
    };
    if rolls.bifurcate {
        twice(
            lines,
            "Critical Strike Bifurcates:",
            pre_bifurcate,
            pre_inevitable,
        );
    }
    if rolls.inevitable && pre_inevitable > 0.0 {
        lines.push("Inevitable Critical Hits:".to_owned());
        lines.push("= 100% ^8(override)".to_owned());
    }
}

/// A chance that rolls twice.
fn twice(lines: &mut Vec<String>, label: &str, chance: f64, total: f64) {
    lines.push(label.to_owned());
    let chance = f(chance / 100.0, 4);
    lines.push(format!("1 - (1 - {chance}) x (1 - {chance})"));
    lines.push(format!("= {}%", f(total, 2)));
}

/// `breakdown.CritBifurcates` and `breakdown.CritMultiplier` (`CalcOffence.lua:4143-4180`).
fn multiplier(
    b: &mut Breakdowns,
    ctx: &PassContext<'_>,
    hand: &HandResult,
    (bifurcate, inevitable): (bool, bool),
) {
    let (db, cfg) = (ctx.db, &hand.cfg);
    if db.flag(&["NoCritMultiplier"], cfg) || !ctx.env.mode.effective() {
        return;
    }
    if bifurcate && !inevitable {
        let pre = hand.pre_bifurcate_crit;
        let both = pre * pre / 100.0;
        let conditional = if hand.crit_chance > 0.0 {
            both / hand.crit_chance
        } else {
            0.0
        };
        b.set(
            "CritBifurcates",
            vec![
                format!("{}% ^8(pre-bifurcate crit chance)", f(pre, 2)),
                format!("x {}%", f(pre, 2)),
                format!("= {}% ^8(chance both crit rolls succeed)", f(both, 2)),
                format!(
                    "/ {}% ^8(chance at least one crit roll succeeds)",
                    f(hand.crit_chance, 2)
                ),
                format!("= {} ^8(crit Bifurcates effect)", f(1.0 + conditional, 2)),
            ],
        );
    }
    let enemy = &ctx.env.enemy_db;
    let any = EvalConfig::default();
    let enemy_inc = 1.0 + enemy.sum(ModType::Inc, &["SelfCritMultiplier"], &any) / 100.0;
    if ne(enemy_inc, 1.0) {
        let added = enemy.sum(ModType::Base, &["SelfCritMultiplier"], &any)
            + db.sum(ModType::Base, &["CritMultiplier"], cfg);
        b.set(
            "CritMultiplier",
            vec![
                format!("{}% ^8(additional extra damage)", d(added / 100.0)),
                format!(
                    "x {} ^8(increased/reduced extra crit damage taken by enemy)",
                    f(enemy_inc, 2)
                ),
                format!(
                    "= {}% ^8(extra crit damage)",
                    d((hand.crit_multiplier - 1.0) * 100.0)
                ),
            ],
        );
    }
}
