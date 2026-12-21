//! Life loss prevention, mind over matter, guard, allies, and the total pools
//! (`CalcDefence.lua:2860-3204`, `3829-3836`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne};

use crate::calc::skill::minions::AllyLife;

/// `breakdown.preventedLifeLossTotal` (`CalcDefence.lua:2863-2890`). `prevented` holds the percent
/// of life loss taken over 4 seconds, and the percents of life loss below half life that Petrified
/// Blood takes before and after it. `portion` is the part of the life on low life.
pub(in crate::calc) fn prevented_life_loss(
    b: &mut Breakdowns,
    prevented: (f64, f64, f64),
    portion: f64,
    total: f64,
) {
    let (over_time, _, below_half) = prevented;
    let mut lines = vec!["Total life protected:".to_owned()];
    if over_time != 0.0 {
        lines.push(format!(
            "{} ^8(portion taken over 4 seconds instead)",
            f(over_time / 100.0, 2)
        ));
    }
    if below_half != 0.0 {
        petrified_blood(&mut lines, prevented, portion);
    }
    lines.push(format!(
        "{} ^8(portion taken from life)",
        f(1.0 - total / 100.0, 2)
    ));
    b.set("preventedLifeLossTotal", lines);
}

/// The lines of the life loss below half life that Petrified Blood takes.
fn petrified_blood(lines: &mut Vec<String>, prevented: (f64, f64, f64), portion: f64) {
    let (over_time, initial, below_half) = prevented;
    let both = over_time != 0.0;
    let plus = if both { "+ " } else { "" };
    let initial = f(initial / 100.0, 2);
    let not_taken = format!(
        "* {} ^8(portion not already taken over time)",
        f(1.0 - over_time / 100.0, 2)
    );
    let final_portion = |value: f64| {
        format!(
            "= {} ^8(final portion taken by petrified blood)",
            f(value / 100.0, 2)
        )
    };
    if !ne(portion, 1.0) {
        let what = if both { "initial portion" } else { "portion" };
        lines.push(format!(
            "{plus}{initial} ^8({what} taken by petrified blood)"
        ));
        if both {
            lines.push(not_taken);
            lines.push(final_portion(below_half));
        }
        return;
    }
    if both {
        lines.push(String::new());
    }
    lines.push(format!(
        "{plus}{initial} ^8(initial portion taken by petrified blood)"
    ));
    if both {
        lines.push(not_taken);
    }
    lines.push(format!(
        "* {} ^8(portion of life on low life)",
        f(portion, 2)
    ));
    lines.push(final_portion(below_half * portion));
    lines.push(String::new());
}

/// Values of mind over matter.
pub(in crate::calc) struct MindOverMatter {
    /// Mana, and the energy shield that protects it.
    pub source: f64,
    /// Whether energy shield protects the mana.
    pub with_energy_shield: bool,
    /// Percent of damage taken from mana.
    pub share: f64,
    pub effective_life: f64,
}

/// `breakdown.sharedMindOverMatter` and `breakdown[damageType.."MindOverMatter"]`
/// (`CalcDefence.lua:2944-2953`, `2991-3000`).
pub(in crate::calc) fn mind_over_matter(b: &mut Breakdowns, name: String, mom: &MindOverMatter) {
    let fraction = mom.share / 100.0;
    let protected = if mom.share >= 100.0 {
        f64::INFINITY
    } else {
        mom.source / fraction * (1.0 - fraction)
    };
    let text = if mom.with_energy_shield {
        "unreserved mana + non-bypassed energy shield"
    } else {
        "unreserved mana"
    };
    b.set(
        name,
        vec![
            "Total life protected:".to_owned(),
            format!("{} ^8({text})", d(mom.source)),
            format!("/ {} ^8(portion taken from mana)", f(fraction, 2)),
            format!("x {} ^8(portion taken from life)", f(1.0 - fraction, 2)),
            format!("= {}", d(protected)),
            format!("Effective life: {}", d(mom.effective_life)),
        ],
    );
}

/// `breakdown.sharedGuardAbsorb`, `breakdown[damageType.."GuardAbsorb"]`, and
/// `breakdown.FrostShieldLife` (`CalcDefence.lua:3015-3045`, `3077-3086`): a pool that takes
/// `rate` percent of each hit until it loses `limit`.
pub(in crate::calc) fn absorb(
    b: &mut Breakdowns,
    name: &str,
    kind: &str,
    (limit, rate): (f64, f64),
) {
    let fraction = rate / 100.0;
    let protected = limit / fraction * (1.0 - fraction);
    b.set(
        name,
        vec![
            "Total life protected:".to_owned(),
            format!("{} ^8({kind} limit)", d(limit)),
            format!("/ {} ^8(portion taken from {kind})", f(fraction, 2)),
            format!(
                "x {} ^8(portion taken from life and energy shield)",
                f(1.0 - fraction, 2)
            ),
            format!("= {}", d(protected)),
        ],
    );
}

/// `breakdown.TotalSpectreLife` and `breakdown.TotalCompanionLife` (`CalcDefence.lua:3091-3099`,
/// `3149-3160`): the life of each ally, by name. `weight` is the part of the life of an ally
/// without Loyalty that counts, when Loyalty supports other companions.
pub(in crate::calc) fn ally_life(b: &mut Breakdowns, name: &str, lives: &[AllyLife], weight: f64) {
    b.set(
        name,
        lives
            .iter()
            .map(|ally| {
                let (life, name) = (ally.life, &ally.name);
                if ally.loyalty_redirect.is_none() && weight < 1.0 {
                    let part = f(weight * 100.0, 1);
                    format!("{} x {part}% = {} ^8({name})", d(life), f(life * weight, 1))
                } else {
                    format!("{} ^8({name})", d(life))
                }
            })
            .collect(),
    );
}

/// The life of the allies from the Configuration tab.
pub(in crate::calc) fn ally_life_override(b: &mut Breakdowns, name: &str, life: f64) {
    b.set(name, vec![format!("{} ^8(from config)", d(life))]);
}

/// `breakdown.CompanionAllyDamageMitigation` (`CalcDefence.lua:3136-3142`).
pub(in crate::calc) fn companion_mitigation(
    b: &mut Breakdowns,
    (base, from_deflected): (f64, f64),
    deflect: f64,
    total: f64,
) {
    b.set(
        "CompanionAllyDamageMitigation",
        vec![
            format!("{}% ^8(taken from hits)", d(base)),
            format!(
                "+ {}% x {} ^8(taken from deflected hits, scaled by deflect chance)",
                d(from_deflected),
                f(deflect / 100.0, 2)
            ),
            format!("= {}%", f(total, 1)),
        ],
    );
}

/// Values of the total pool against one damage type.
pub(in crate::calc) struct TotalPool<'a> {
    pub damage_type: &'a str,
    pub life: f64,
    /// Life with the mana that mind over matter adds.
    pub mana_effective_life: f64,
    /// Energy shield after the chaos multiplier, with Eternal Life.
    pub eternal_life: Option<f64>,
    /// Whether energy shield takes double damage from chaos.
    pub chaos_double: bool,
    /// Whether energy shield takes a part of the damage.
    pub energy_shield: bool,
    pub before_ward: f64,
    pub ward: f64,
    pub total: f64,
}

/// `breakdown[damageType.."TotalPool"]` (`CalcDefence.lua:3185-3203`).
pub(in crate::calc) fn total_pool(b: &mut Breakdowns, pool: &TotalPool<'_>) {
    let mut lines = vec![format!("Life: {}", d(pool.life))];
    if ne(pool.mana_effective_life, pool.life) {
        lines.push(format!(
            "Mana through MoM: {}",
            d(pool.mana_effective_life - pool.life)
        ));
    }
    if let Some(energy_shield) = pool.eternal_life {
        // Upstream's `and`/`or` chain gives `true`, not the note, for chaos damage.
        let note = if pool.chaos_double { "true" } else { "" };
        lines.push(format!("Energy Shield: {}{note}", d(energy_shield)));
        lines.push(format!(
            "Life change prevented by Eternal Life: {}",
            d(pool.before_ward - pool.mana_effective_life - energy_shield)
        ));
    } else if pool.energy_shield {
        lines.push(format!(
            "Non-bypassed Energy Shield: {}",
            d(pool.before_ward - pool.mana_effective_life)
        ));
    }
    if pool.ward > 0.0 {
        lines.push(format!("Runic Ward: {}", d(pool.ward)));
    }
    lines.push(format!("Total Pool: {}", d(pool.total)));
    b.set(format!("{}TotalPool", pool.damage_type), lines);
}

/// `breakdown[damageType.."DotEHP"]` (`CalcDefence.lua:3829-3836`).
pub(in crate::calc) fn dot_ehp(
    b: &mut Breakdowns,
    damage_type: &str,
    (pool, mult, ehp): (f64, f64, f64),
) {
    b.set(
        format!("{damage_type}DotEHP"),
        vec![
            format!("Total Pool: {}", d(pool)),
            format!("Dot Damage Taken modifier: {}", f(mult, 2)),
            format!("Total Effective Dot Pool: {}", d(ehp)),
        ],
    );
}
