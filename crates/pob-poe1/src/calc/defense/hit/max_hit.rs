//! Maximum hit taken quadratic solver and conversion smoothing (`CalcDefence.lua`).

use pob_core::BreakdownUnit::{Multiplier, Number, Percent};
use pob_core::breakdown::StatBreakdown;

use super::super::pool_drain::pool_overkill;
use super::super::pools::{HitTypeInfo, PoolSpec, taken_hit_from_damage};
use crate::calc::modlib::round;

fn solve_quadratic_armor_hit(convert: f64, convert_pct: f64, t: &HitTypeInfo, dr_max: f64) -> f64 {
    let flat_dr = t.flat_dr_pct / 100.0;
    let ovw = t.overwhelm_pct / 100.0;
    let taken_m = t.after_reduction_taken_mult;
    let r_x_c = t.resist_mult * convert;
    let a = 5.0 * (1.0 - flat_dr + ovw) * taken_m * r_x_c * r_x_c;
    let pool_adj = t.total_hit_pool - t.taken_flat * taken_m;
    let b = ((ovw - flat_dr) * t.eff_applied_armor * taken_m - 5.0 * pool_adj) * r_x_c;
    let c = -t.eff_applied_armor * pool_adj;
    let raw = if a == 0.0 {
        f64::INFINITY
    } else {
        ((b * b - 4.0 * a * c).max(0.0).sqrt() - b) / (2.0 * a)
    };
    let no_dr = if r_x_c <= 0.0 || taken_m <= 0.0 {
        f64::INFINITY
    } else {
        t.total_hit_pool / convert_pct * 100.0 / t.resist_mult / taken_m
            * (1.0 - t.taken_flat * taken_m / t.total_hit_pool.max(f64::EPSILON))
    };
    let max_dr_denom = 1.0 - (dr_max - t.overwhelm_pct) / 100.0;
    let max_dr = if max_dr_denom <= 0.0 {
        f64::INFINITY
    } else {
        no_dr / max_dr_denom
    };
    raw.min(max_dr).max(no_dr).floor()
}

fn solve_part_max_hit(convert_pct: f64, t: &HitTypeInfo, dr_max: f64) -> (f64, bool) {
    let convert = convert_pct / 100.0;
    if convert <= 0.0 {
        let taken_without = t.taken_flat.max(0.0) * t.after_reduction_taken_mult;
        let val = if taken_without >= t.total_hit_pool {
            0.0
        } else {
            f64::INFINITY
        };
        return (val, false);
    }
    if t.eff_applied_armor == 0.0 && (convert_pct - 100.0).abs() < f64::EPSILON {
        let dr_multi = t.resist_mult * (1.0 - t.damage_reduction_pct / 100.0);
        let val = if dr_multi <= 0.0 || t.after_reduction_taken_mult <= 0.0 {
            f64::INFINITY
        } else {
            (t.total_hit_pool / convert / dr_multi - t.taken_flat).max(0.0)
                / t.after_reduction_taken_mult
        };
        return (val, false);
    }
    let hit = solve_quadratic_armor_hit(convert, convert_pct, t, dr_max);
    (hit, (convert_pct - 100.0).abs() > f64::EPSILON)
}

fn smoothing_step(
    pass: u32,
    overkill: f64,
    prev_overkill: Option<f64>,
    pass_damages: &[f64; 5],
    info: &[HitTypeInfo; 5],
) -> (f64, f64) {
    let mut pass_ratio = 0.0_f64;
    for (i, d) in pass_damages.iter().enumerate() {
        if *d > 0.0 && info[i].total_hit_pool > 0.0 {
            pass_ratio =
                pass_ratio.max((overkill + info[i].total_hit_pool) / info[i].total_hit_pool);
        }
    }
    if pass_ratio <= 0.0 {
        pass_ratio = 1.0;
    }
    let step_size = match prev_overkill {
        Some(prev) if pass > 1 && prev != 0.0 && !prev.is_nan() => {
            ((overkill - prev) / prev).abs().min(2.0)
        }
        _ => 1.0,
    };
    let step_adj = if step_size > 1.0 {
        -overkill / step_size
    } else if pass > 1 {
        -overkill * step_size
    } else {
        0.0
    };
    (pass_ratio, step_adj)
}

fn smooth_max_hit(
    mut incoming: f64,
    from_idx: usize,
    shift_table: &[[f64; 5]; 5],
    info: &[HitTypeInfo; 5],
    (spec, dr_max): (&PoolSpec, f64),
    passes: u32,
) -> f64 {
    let mut prev_overkill: Option<f64> = None;
    for n in 1..=passes {
        let (_, pass_damages) =
            taken_hit_from_damage(incoming, from_idx, shift_table, info, dr_max);
        let overkill = pool_overkill(pass_damages, spec);
        let (pass_ratio, step_adj) =
            smoothing_step(n, overkill, prev_overkill, &pass_damages, info);
        prev_overkill = Some(overkill);
        incoming = (incoming + step_adj) / pass_ratio.sqrt();
        if overkill > -1.0 && overkill < 1.0 {
            break;
        }
    }
    incoming
}

/// Computes `<Type>MaximumHitTaken` for `from_idx`, and whether conversion smoothing
/// approximates it.
pub(super) fn max_hit_for_type(
    from_idx: usize,
    shift_table: &[[f64; 5]; 5],
    info: &[HitTypeInfo; 5],
    (spec, dr_max): (&PoolSpec, f64),
    passes: u32,
    mut breakdown: Option<&mut StatBreakdown>,
) -> (f64, bool) {
    let mut part_min = f64::INFINITY;
    let mut use_smoothing = false;
    for (to_idx, pct) in shift_table[from_idx].iter().enumerate() {
        let t = &info[to_idx];
        if *pct > 0.0 || t.taken_flat != 0.0 {
            let (hit, smooth) = solve_part_max_hit(*pct, t, dr_max);
            if let Some(b) = breakdown.as_deref_mut() {
                let kind = super::super::pools::DAMAGE_TYPES[to_idx];
                b.add_components(&[
                    (&format!("{kind} hit pool"), t.total_hit_pool, Number),
                    (&format!("Damage taken as {kind}"), *pct, Percent),
                    (
                        &format!("{kind} resistance multiplier"),
                        t.resist_mult,
                        Multiplier,
                    ),
                    (
                        &format!("{kind} armour applied"),
                        t.eff_applied_armor,
                        Number,
                    ),
                    (
                        &format!("{kind} additional damage reduction"),
                        t.flat_dr_pct,
                        Percent,
                    ),
                    (
                        &format!("{kind} damage taken multiplier after reduction"),
                        t.after_reduction_taken_mult,
                        Multiplier,
                    ),
                    (&format!("{kind} flat damage taken"), t.taken_flat, Number),
                    (&format!("{kind} overwhelm"), t.overwhelm_pct, Percent),
                    (&format!("{kind} maximum hit before smoothing"), hit, Number),
                ]);
            }
            part_min = part_min.min(hit);
            use_smoothing |= smooth;
        }
    }
    if part_min.is_infinite() {
        return (f64::INFINITY, use_smoothing);
    }
    let enemy_mult = info[from_idx].enemy_damage_mult;
    if enemy_mult <= 0.0 {
        return (f64::INFINITY, use_smoothing);
    }
    let final_hit = if use_smoothing {
        smooth_max_hit(
            part_min,
            from_idx,
            shift_table,
            info,
            (spec, dr_max),
            passes,
        )
    } else {
        part_min
    };
    if let Some(b) = breakdown {
        b.add_components(&[
            ("Damage reduction cap", dr_max, Percent),
            (
                "Hit limit before enemy damage multiplier",
                final_hit,
                Number,
            ),
            ("Enemy damage multiplier", enemy_mult, Multiplier),
        ]);
    }
    (round(final_hit / enemy_mult), use_smoothing)
}
