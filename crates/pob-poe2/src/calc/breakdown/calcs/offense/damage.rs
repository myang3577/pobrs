//! Hit damage of each damage type of a pass (`CalcOffence.lua:182-231` and `4295-4612`).

use pob_core::breakdown::lua_format::{d, f, g, ne, num};
use pob_core::breakdown::{BreakdownTable, Breakdowns, CalcBreakdown, MultiChain};
use pob_core::calc_mode::tabulated_mods;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use crate::calc::damage::{self, Mitigation, TYPES, mitigation_parts};
use crate::calc::items::Weapon;
use crate::calc::offense::hit::{DamageEffects, damage_effects, damage_store, unscaled_damage};
use crate::calc::offense::{HandResult, PassContext, inherent_damage, is_weapon_attack};

/// Lua's `round`.
fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// The lines before the hit damage: base damage, conversion, and gain.
fn base_lines(
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand: &HandResult,
    index: usize,
    (converted, gained): ((f64, f64), (f64, f64)),
    keep: f64,
) -> Vec<String> {
    let (base_min, base_max) = hand.base_dmg[index];
    let mut lines = vec!["Base damage:".to_owned()];
    if base_min != 0.0 || base_max != 0.0 {
        source_lines(&mut lines, ctx, weapon, hand, index);
        if ne(keep, 1.0) {
            lines.push(format!(
                "x {} ^8({}% converted to other damage types)",
                g(keep),
                g((1.0 - keep) * 100.0)
            ));
        }
    }
    for ((low, high), label) in [(converted, "converted from"), (gained, "gained from")] {
        if low != 0.0 || high != 0.0 {
            lines.push(format!(
                "+ {} to {} ^8(damage {label} other damage types)",
                d(round(low)),
                d(round(high))
            ));
        }
    }
    let (summed_min, summed_max) = hand.summed_dmg[index];
    lines.push(format!("= {} to {}", f(summed_min, 1), f(summed_max, 1)));
    lines
}

/// The base damage of the source, the added damage, and the base multiplier.
fn source_lines(
    lines: &mut Vec<String>,
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand: &HandResult,
    index: usize,
) {
    let (db, cfg) = (ctx.db, &hand.cfg);
    let kind = TYPES[index];
    let attack = is_weapon_attack(cfg);
    let (source_min, source_max) = if attack {
        inherent_damage(ctx.setup, attack, weapon, index)
    } else {
        let read = |suffix: &str| {
            ctx.setup
                .data
                .get(&format!("{kind}{suffix}"))
                .copied()
                .unwrap_or(0.0)
        };
        (read("Min"), read("Max"))
    };
    if source_min != 0.0 || source_max != 0.0 {
        lines.push(format!(
            "{} to {} ^8(damage from {})",
            d(source_min),
            d(source_max),
            if attack { "weapon" } else { "skill" }
        ));
    }
    let added_min = db.sum(ModType::Base, &[&format!("{kind}Min")], cfg);
    let added_max = db.sum(ModType::Base, &[&format!("{kind}Max")], cfg);
    if added_min != 0.0 || added_max != 0.0 {
        lines.push(format!(
            "{} to {} ^8(added damage)",
            d(added_min),
            d(added_max)
        ));
        let names = [format!("Added{kind}Damage"), "AddedDamage".to_owned()];
        let names = [names[0].as_str(), names[1].as_str()];
        let added_mult = (1.0 + db.sum(ModType::Inc, &names, cfg) / 100.0) * db.more(&names, cfg);
        if ne(added_mult, 1.0) {
            lines.push(format!(
                "x {} ^8(added damage multiplier)",
                f(added_mult, 2)
            ));
        }
    }
    let multiplier = ctx
        .skill_base_multiplier()
        .or_else(|| ctx.setup.data.get("baseMultiplier").copied())
        .unwrap_or(1.0);
    if ne(multiplier, 1.0) {
        lines.push(format!("x {} ^8(base damage multiplier)", f(multiplier, 2)));
    }
}

/// Damage converted into each type, and gained as each type (`calcConvertedDamage` and
/// `calcGainedDamage`).
fn conversions(hand: &HandResult, tables: &damage::Tables) -> [((f64, f64), (f64, f64)); 5] {
    let base = &hand.base_dmg;
    let converted = |to: usize| {
        (0..5).fold((0.0, 0.0), |(low, high), from| {
            let share = tables.convert[from][to];
            (low + base[from].0 * share, high + base[from].1 * share)
        })
    };
    std::array::from_fn(|to| {
        let mut gained = (0.0, 0.0);
        for from in 0..5 {
            let share = tables.gain[from][to];
            if share > 0.0 {
                let (low, high) = converted(from);
                gained.0 += (base[from].0 * tables.keep[from] + low) * share;
                gained.1 += (base[from].1 * tables.keep[from] + high) * share;
            }
        }
        (converted(to), gained)
    })
}

fn disabled_damage_breakdown(
    dmg_db: &dyn ModStore,
    cfg: &EvalConfig,
    kind: &str,
    can_deal: bool,
) -> CalcBreakdown {
    let mods = if can_deal {
        Vec::new()
    } else {
        let disable = format!("DealNo{kind}");
        tabulated_mods(
            dmg_db,
            cfg,
            Some(ModType::Flag),
            &[&disable, "DealNoDamage"],
        )
    };
    CalcBreakdown {
        lines: vec![format!("You can't deal {kind} damage")],
        mods,
        ..CalcBreakdown::default()
    }
}

/// `breakdown[damageType]` and `breakdown[damageType.."EffMult"]` of a pass.
pub(super) fn write(
    b: &mut Breakdowns,
    ctx: &PassContext<'_>,
    weapon: Option<&Weapon>,
    hand: &HandResult,
) {
    let cfg = &hand.cfg;
    let dmg_db = damage_store(ctx.db, &hand.exerted, hand.reload.as_ref());
    let physical_mode = ctx.env.config.text("physMode").unwrap_or("AVERAGE");
    let tables = damage::tables(&dmg_db, cfg, physical_mode);
    let hit_cfg = damage::crit_cfg(cfg, false);
    let unscaled = unscaled_damage(ctx.setup);
    let modified =
        unscaled.unwrap_or_else(|| damage::modified(&dmg_db, &hit_cfg, &hand.summed_dmg));
    let effects = damage_effects(ctx.env, ctx.db, cfg, hand.crit_chance);
    let is_hit = cfg.flags.contains(ModFlags::HIT);
    let total_average: f64 = (0..5).map(|i| hand.hits.mitigated_hit(i).average).sum();
    for (index, (converted, gained)) in conversions(hand, &tables).into_iter().enumerate() {
        let kind = TYPES[index];
        if !is_hit || !hand.hits.can_deal[index] {
            b.set_breakdown(
                kind,
                disabled_damage_breakdown(&dmg_db, cfg, kind, hand.hits.can_deal[index]),
            );
            continue;
        }
        let (hit_min, hit_max) = modified[index];
        let (mut lines, table) = if unscaled.is_some() {
            (
                vec![format!(
                    "{} to {} ^8(unscalable hit damage)",
                    g(hit_min),
                    g(hit_max)
                )],
                BreakdownTable::damage_types_poe2(),
            )
        } else {
            let keep = tables.keep[index];
            let mut lines = base_lines(ctx, weapon, hand, index, (converted, gained), keep);
            let mut table = BreakdownTable::damage_types_poe2();
            table.rows.extend(table_row(&dmg_db, &hit_cfg, hand, index));
            lines.push("Hit damage:".to_owned());
            lines.push(format!("{} to {} ^8(total damage)", d(hit_min), d(hit_max)));
            multiplier_lines(&mut lines, &effects);
            (lines, table)
        };
        if ctx.env.mode.effective() && ctx.enemy.mitigates && (hit_min != 0.0 || hit_max != 0.0) {
            let parts = mitigation_parts(
                &dmg_db,
                &hit_cfg,
                ctx.enemy,
                (index, hand.hits.stored_hit_avg[index]),
                hand.hits.can_deal,
                ctx.is_trap_or_mine,
            );
            mitigation_lines(b, &mut lines, ctx, index, &parts);
        }
        let hit = hand.hits.mitigated_hit(index);
        lines.push(format!("= {} to {}", d(hit.min), d(hit.max)));
        if hit.average > 0.0 {
            lines.push(format!(
                "Portion of total damage: {}%",
                d(hit.average / total_average * 100.0)
            ));
        }
        b.set_breakdown(
            kind,
            CalcBreakdown {
                lines,
                tables: vec![table],
                ..CalcBreakdown::default()
            },
        );
    }
}

/// The row of a type in the damage types table (`calcDamage`).
fn table_row(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    hand: &HandResult,
    index: usize,
) -> Option<Vec<String>> {
    let (summed_min, summed_max) = hand.summed_dmg[index];
    if summed_min == 0.0 && summed_max == 0.0 {
        return None;
    }
    let names = damage::damage_names(index);
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let inc = 1.0 + db.sum(ModType::Inc, &names, cfg) / 100.0;
    let more = db.more(&names, cfg);
    let factor = |value: f64| {
        if ne(value, 1.0) {
            format!("x {}", num(value))
        } else {
            String::new()
        }
    };
    Some(vec![
        TYPES[index].to_owned(),
        format!("{} to {}", num(summed_min), num(summed_max)),
        factor(inc),
        factor(more),
        String::new(),
        format!(
            "{} to {}",
            num(round(summed_min * inc * more)),
            num(round(summed_max * inc * more))
        ),
        String::new(),
    ])
}

/// The line of the enemy mitigation, and `breakdown[damageType.."EffMult"]`.
fn mitigation_lines(
    b: &mut Breakdowns,
    lines: &mut Vec<String>,
    ctx: &PassContext<'_>,
    index: usize,
    parts: &Mitigation,
) {
    let source = (parts.source != index || ctx.enemy.resists_of_player[parts.source].is_some())
        .then(|| source_label(ctx, parts.source));
    let shows = ne(parts.mult, 1.0)
        || parts.pen != 0.0
        || source.is_some()
        || parts.invert > 0.0
        || ne(parts.normal, parts.resist);
    if shows {
        lines.push(format!("x {} ^8(effective DPS modifier)", f(parts.mult, 3)));
        let name = format!("{}EffMult", TYPES[index]);
        b.set(name, eff_mult(index, parts, source.as_deref()));
    }
}

/// The resistance that applies instead of the one of the type (`sourceRes`).
fn source_label(ctx: &PassContext<'_>, source: usize) -> String {
    let kind = TYPES[source];
    if ctx.enemy.resists_of_player[source].is_some() {
        format!("Your {kind} Resistance")
    } else {
        kind.to_owned()
    }
}

/// The lines of double and triple damage.
fn multiplier_lines(lines: &mut Vec<String>, effects: &DamageEffects) {
    if effects.double_effect != 0.0 {
        if effects.triple_effect == 0.0 {
            lines.push(format!(
                "x {} ^8(multiplier from {}% chance to deal double damage)",
                f(1.0 + effects.double_effect, 2),
                d(effects.double_chance)
            ));
        } else {
            lines.push(format!(
                "x {} ^8(1 + {} + {} multiplier from {}% chance to deal double damage and {}% \
                 chance to deal triple damage)",
                f(1.0 + effects.double_effect + effects.triple_effect, 2),
                f(effects.double_effect, 2),
                f(effects.triple_effect, 2),
                f(effects.double_chance, 1),
                d(effects.triple_chance)
            ));
        }
    } else if effects.triple_effect != 0.0 {
        lines.push(format!(
            "x {} ^8(multiplier from {}% chance to deal triple damage)",
            f(1.0 + effects.triple_effect, 2),
            d(effects.triple_chance)
        ));
    }
}

/// The resistance after penetration.
fn penetration_lines(
    out: &mut Vec<String>,
    parts: &Mitigation,
    (resist, pen): (f64, f64),
    uses_resist: bool,
) {
    let min_pen = parts.min_pen;
    out.push("Effective resistance:".to_owned());
    out.push(format!("{}% ^8(resistance)", d(resist)));
    if pen < 0.0 {
        out.push(format!("+ {}% ^8(penetration)", d(-pen)));
    } else if pen.is_infinite() {
        out.push("- infinite ^8(penetration)".to_owned());
    } else if pen > 0.0 {
        out.push(format!("- {}% ^8(penetration)", d(pen)));
    }
    let total = if !uses_resist {
        out.push("x 0% ^8(resistance ignored)".to_owned());
        "= 0%".to_owned()
    } else if resist <= min_pen {
        format!(
            "= {}% ^8(negative resistance unaffected by penetration)",
            d(resist)
        )
    } else if resist - pen < min_pen {
        format!(
            "= {}% ^8(penetration cannot bring resistances below {}%)",
            d((resist - pen).max(min_pen)),
            d(min_pen)
        )
    } else {
        format!("= {}%", d(resist - pen))
    };
    out.push(total);
}

/// `breakdown.effMult` (`CalcBreakdown.lua:115-170`).
fn eff_mult(index: usize, parts: &Mitigation, source: Option<&str>) -> Vec<String> {
    let physical = index == 0;
    let form = if physical {
        "physical damage reduction"
    } else {
        "resistance"
    };
    let resist = parts.resist;
    let ignored = !parts.cannot_pen_ignore
        && parts.ignore_non_negative_ele_res
        && resist >= 0.0
        && parts.invert == 0.0;
    let pen = if parts.cannot_pen_ignore || ignored || physical {
        0.0
    } else {
        parts.pen
    };
    let uses_resist = parts.uses_resist && !ignored;
    let mut out = Vec::new();
    if let Some(source) = source {
        out.push(format!("Enemy {form}: {}% ^8({source})", d(resist)));
    } else if resist != 0.0 {
        out.push(format!("Enemy {form}: {}%", d(resist)));
    }
    if parts.invert != 0.0 && uses_resist {
        out.extend([
            "Effective resistance:".to_owned(),
            format!(
                "{}% ^8(non-inverted hit after penetration)",
                g(parts.normal)
            ),
            format!("{}% ^8(inverted hit after penetration)", g(parts.inverted)),
            format!(
                "= {}% ^8(weighted average from {}% inversion chance)",
                g(parts.effective),
                f(parts.invert * 100.0, 0)
            ),
        ]);
    } else if pen != 0.0 || !uses_resist {
        penetration_lines(&mut out, parts, (resist, pen), uses_resist);
    }
    if uses_resist {
        let resist_mult = 1.0 - parts.effective / 100.0;
        let taken = 1.0 + parts.taken_inc / 100.0;
        MultiChain::default()
            .label("Effective DPS modifier:")
            .factor(format!("{} ^8({form})", f(resist_mult, 2)), resist_mult)
            .factor(
                format!("{} ^8(increased/reduced damage taken)", f(taken, 2)),
                taken,
            )
            .factor(
                format!("{} ^8(more/less damage taken)", f(parts.taken_more, 2)),
                parts.taken_more,
            )
            .total(format!("= {}", f(parts.mult, 3)))
            .write(&mut out);
    } else {
        out.push("Effective DPS modifier:".to_owned());
        out.push(format!(
            "= {} ^8(increased/reduced damage taken)",
            f(parts.mult, 3)
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{eff_mult, penetration_lines};
    use crate::calc::damage::Mitigation;

    fn fire_mitigation(resist: f64, pen: f64, normal: f64) -> Mitigation {
        Mitigation {
            resist,
            min_pen: 0.0,
            pen,
            uses_resist: true,
            cannot_pen_ignore: false,
            ignore_non_negative_ele_res: false,
            normal,
            inverted: 0.0,
            invert: 0.0,
            effective: normal,
            taken_inc: 0.0,
            taken_more: 1.0,
            mult: 1.0 - normal / 100.0,
            source: 3,
        }
    }

    #[test]
    fn infinite_penetration_shows_infinite_line() {
        let parts = fire_mitigation(50.0, f64::INFINITY, 0.0);
        let mut out = Vec::new();
        penetration_lines(&mut out, &parts, (50.0, f64::INFINITY), true);
        assert_eq!(
            out,
            [
                "Effective resistance:",
                "50% ^8(resistance)",
                "- infinite ^8(penetration)",
                "= 0% ^8(penetration cannot bring resistances below 0%)",
            ]
        );
    }

    #[test]
    fn penetration_breakdown_uses_unpenetrated_enemy_resistance() {
        let parts = fire_mitigation(50.0, 30.0, 20.0);
        assert_eq!(
            eff_mult(3, &parts, None),
            [
                "Enemy resistance: 50%",
                "Effective resistance:",
                "50% ^8(resistance)",
                "- 30% ^8(penetration)",
                "= 20%",
                "Effective DPS modifier:",
                "x 0.80 ^8(resistance)",
                "= 0.800",
            ]
        );
    }

    #[test]
    fn ignored_non_negative_resistance_shows_as_ignored_without_penetration() {
        let mut parts = fire_mitigation(50.0, 30.0, 0.0);
        parts.ignore_non_negative_ele_res = true;
        assert_eq!(
            eff_mult(3, &parts, None),
            [
                "Enemy resistance: 50%",
                "Effective resistance:",
                "50% ^8(resistance)",
                "x 0% ^8(resistance ignored)",
                "= 0%",
                "Effective DPS modifier:",
                "= 1.000 ^8(increased/reduced damage taken)",
            ]
        );
    }
}
