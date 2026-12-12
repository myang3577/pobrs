//! Pools that protect life, and the effective hit pool (`CalcDefence.lua`
//! `calcs.buildDefenceEstimations`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne, num};

/// `breakdown.preventedLifeLossTotal` (`CalcDefence.lua:2296-2329`): the life loss that is
/// prevented, the initial and final loss below half life that Petrified Blood prevents, the share
/// of life that is low life, and the total.
pub(in crate::calc) fn prevented_life_loss(
    b: &mut Breakdowns,
    prevented: f64,
    (initial, below_half, portion): (f64, f64, f64),
    total: f64,
) {
    let mut lines = vec!["Total life protected:".to_owned()];
    let any = prevented != 0.0;
    let plus = if any { "+ " } else { "" };
    if any {
        lines.push(format!(
            "{} ^8(portion taken over 4 seconds instead)",
            f(prevented / 100.0, 2)
        ));
    }
    let not_taken = format!(
        "* {} ^8(portion not already taken over time)",
        f(1.0 - prevented / 100.0, 2)
    );
    if below_half != 0.0 && ne(portion, 1.0) {
        if any {
            lines.push(String::new());
        }
        lines.push(format!(
            "{plus}{} ^8(initial portion taken by petrified blood)",
            f(initial / 100.0, 2)
        ));
        if any {
            lines.push(not_taken);
        }
        lines.push(format!(
            "* {} ^8(portion of life on low life)",
            f(portion, 2)
        ));
        lines.push(format!(
            "= {} ^8(final portion taken by petrified blood)",
            f(below_half * portion / 100.0, 2)
        ));
        lines.push(String::new());
    } else if below_half != 0.0 {
        let what = if any { "initial portion" } else { "portion" };
        lines.push(format!(
            "{plus}{} ^8({what} taken by petrified blood)",
            f(initial / 100.0, 2)
        ));
        if any {
            lines.push(not_taken);
            lines.push(format!(
                "= {} ^8(final portion taken by petrified blood)",
                f(below_half / 100.0, 2)
            ));
        }
    }
    lines.push(format!(
        "{} ^8(portion taken from life)",
        f(1.0 - total / 100.0, 2)
    ));
    b.set("preventedLifeLossTotal", lines);
}

/// Mana and energy shield that Mind over Matter uses before life (`calcMoMEBPool`).
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct MomPool {
    pub total: f64,
    /// Mana that Mind over Matter could use.
    pub max_mana: f64,
    pub mana: f64,
    pub energy_shield: f64,
}

/// `breakdown.sharedMindOverMatter` and `breakdown[damageType.."MindOverMatter"]`
/// (`CalcDefence.lua:2400-2445`): the life, the share of damage taken from mana, the pool, and
/// whether energy shield protects mana.
pub(in crate::calc) fn mind_over_matter(
    b: &mut Breakdowns,
    name: &str,
    (life, share): (f64, f64),
    pool: &MomPool,
    energy_shield_protects_mana: bool,
) {
    let used = pool.mana + pool.energy_shield;
    let shadowed = if ne(pool.mana, pool.max_mana) {
        format!(
            " ({} mana shadowed by energy shield)",
            d(pool.max_mana - pool.mana)
        )
    } else {
        String::new()
    };
    let mut lines = vec![
        "Effective life from Mind over Matter:".to_owned(),
        format!(
            "{} life ({} life is protected)",
            d(life),
            d(used / share - used)
        ),
        format!("{} mana{shadowed}", d(pool.mana)),
    ];
    let es = if energy_shield_protects_mana {
        lines.push(format!("{} energy shield", d(pool.energy_shield)));
        format!("+ {} ", d(pool.energy_shield))
    } else {
        String::new()
    };
    lines.push(format!(
        "{} + {} {es}= {}",
        d(life),
        d(pool.mana),
        d(pool.total)
    ));
    b.set(name, lines);
}

/// A pool that takes a share of damage before life: guard skills and Frost Shield
/// (`CalcDefence.lua:2455-2500`). `label` names the limit, and `rate` is the share in percent.
pub(in crate::calc) fn absorb(
    b: &mut Breakdowns,
    name: &str,
    label: &str,
    (limit, rate): (f64, f64),
) {
    let share = rate / 100.0;
    b.set(
        name,
        vec![
            "Total life protected:".to_owned(),
            format!("{} ^8({label} limit)", d(limit)),
            format!("/ {} ^8(portion taken from {label})", f(share, 2)),
            format!(
                "x {} ^8(portion taken from life and energy shield)",
                f(1.0 - share, 2)
            ),
            format!("= {}", d(limit / share * (1.0 - share))),
        ],
    );
}

/// `breakdown[damageType.."TotalPool"]` (`CalcDefence.lua:2608-2621`): the life, the pool through
/// Mind over Matter, the total pool, the name of the pool through Mind over Matter, and whether
/// energy shield shows.
pub(in crate::calc) fn total_pool(
    b: &mut Breakdowns,
    kind: &str,
    (life, mom, total): (f64, f64, f64),
    (mana_text, energy_shield): (&str, bool),
) {
    let mut lines = vec![format!("Life: {}", d(life))];
    if ne(mom, life) {
        lines.push(format!("{mana_text} through MoM: {}", d(mom - life)));
    }
    if energy_shield {
        lines.push(format!("Non-bypassed Energy Shield: {}", d(total - mom)));
    }
    lines.push(format!("TotalPool: {}", d(total)));
    b.set(format!("{kind}TotalPool"), lines);
}

/// `breakdown[damageType.."DotEHP"]` (`CalcDefence.lua:3403-3410`).
pub(in crate::calc) fn dot_ehp(b: &mut Breakdowns, kind: &str, (pool, mult): (f64, f64)) {
    b.set(
        format!("{kind}DotEHP"),
        vec![
            format!("Total Pool: {}", d(pool)),
            format!("Dot Damage Taken modifier: {}", f(mult, 2)),
            format!("Total Effective Dot Pool: {}", d(pool / mult)),
        ],
    );
}

/// The article and name of a damage category, as in `a Melee hit` or `an Average hit`.
fn category_name(category: &str) -> String {
    let article = if matches!(category, "Average" | "Untyped") {
        "n "
    } else {
        " "
    };
    format!("{article}{category}")
}

/// `breakdown.ConfiguredDamageChance` (`CalcDefence.lua:2860-2873`): the chance to block, the
/// block effect when it shows, the suppression effect, the average avoid chance, and the chance.
pub(in crate::calc) fn damage_chance(
    b: &mut Breakdowns,
    category: &str,
    (block, block_effect): (f64, Option<f64>),
    (suppression, avoid, chance): (f64, f64, f64),
) {
    let mut lines = vec![format!(
        "{} ^8(chance for block to fail)",
        f(1.0 - block, 2)
    )];
    if let Some(effect) = block_effect {
        lines.push(format!("x {} ^8(block effect)", f(effect / 100.0, 2)));
    }
    if ne(suppression, 1.0) {
        lines.push(format!("x {} ^8(suppression effect)", f(suppression, 3)));
    }
    if avoid > 0.0 {
        lines.push(format!(
            "x {} ^8(chance for avoidance to fail)",
            f(1.0 - avoid / 100.0, 2)
        ));
    }
    lines.push(format!(
        "= {}% ^8(of damage taken from a{} hit)",
        f(chance, 1),
        category_name(category)
    ));
    b.set("ConfiguredDamageChance", lines);
}

/// Chances that avoid the hit of the enemy.
pub(in crate::calc) struct NotHit {
    pub melee_evade: f64,
    pub projectile_evade: f64,
    pub attack_dodge: f64,
    pub spell_dodge: f64,
    /// Chance to avoid projectiles, when no chance to avoid one damage type replaces it.
    pub avoid_projectiles: Option<f64>,
    pub avoid_all: f64,
    pub worst_of: f64,
    pub chance: f64,
}

/// `x <chance> ^8(chance for avoidance to fail)` of the chance to avoid projectiles, of which
/// `share` applies.
fn projectile_line(lines: &mut Vec<String>, hit: &NotHit, share: f64) {
    if let Some(chance) = hit.avoid_projectiles.filter(|chance| *chance > 0.0) {
        lines.push(format!(
            "x {} ^8(chance for avoidance to fail)",
            f(1.0 - chance / share / 100.0, 2)
        ));
    }
}

/// The lines of attack hits.
fn attack_lines(lines: &mut Vec<String>, hit: &NotHit, evade: f64) {
    if evade > 0.0 {
        lines.push(format!(
            "{} ^8(chance for evasion to fail)",
            f(1.0 - evade / 100.0, 2)
        ));
    }
    if hit.attack_dodge > 0.0 {
        lines.push(format!(
            "x {} ^8(chance for dodge to fail)",
            f(1.0 - hit.attack_dodge / 100.0, 2)
        ));
    }
}

/// The lines of a hit that is an average of attacks and spells.
fn average_lines(lines: &mut Vec<String>, hit: &NotHit) {
    if hit.melee_evade > 0.0 || hit.projectile_evade > 0.0 {
        let evade = f64::midpoint(hit.melee_evade, hit.projectile_evade);
        lines.push(format!(
            "{} ^8(chance for evasion to fail, only applies to the attack portion)",
            f(1.0 - evade / 100.0, 2)
        ));
    }
    if hit.attack_dodge > 0.0 || hit.spell_dodge > 0.0 {
        let dodge = f64::midpoint(hit.attack_dodge, hit.spell_dodge);
        lines.push(format!(
            "x{} ^8(chance for dodge to fail)",
            f(1.0 - dodge / 100.0, 2)
        ));
    }
    projectile_line(lines, hit, 2.0);
}

/// The lines of the evasion and dodge of the configured category.
fn avoidance_lines(lines: &mut Vec<String>, category: &str, hit: &NotHit) {
    match category {
        "Melee" => attack_lines(lines, hit, hit.melee_evade),
        "Projectile" => {
            attack_lines(lines, hit, hit.projectile_evade);
            projectile_line(lines, hit, 1.0);
        }
        "Spell" | "SpellProjectile" => {
            if hit.spell_dodge > 0.0 {
                lines.push(format!(
                    "{} ^8(chance for dodge to fail)",
                    f(1.0 - hit.spell_dodge / 100.0, 2)
                ));
            }
            if category == "SpellProjectile" {
                projectile_line(lines, hit, 1.0);
            }
        }
        "Average" => average_lines(lines, hit),
        _ => {}
    }
}

/// `breakdown.ConfiguredNotHitChance` (`CalcDefence.lua:2879-2919`).
pub(in crate::calc) fn not_hit_chance(b: &mut Breakdowns, category: &str, hit: &NotHit) {
    let mut lines = Vec::new();
    avoidance_lines(&mut lines, category, hit);
    if hit.avoid_all > 0.0 {
        lines.push(format!(
            "x {} ^8(chance for damage avoidance to fail)",
            f(1.0 - hit.avoid_all / 100.0, 2)
        ));
    }
    if hit.worst_of > 1.0 {
        lines.push(format!("unlucky worst of {}", d(hit.worst_of)));
    }
    lines.push(format!(
        "= {}% ^8(chance to be hit by a{} hit)",
        d(100.0 - hit.chance),
        category_name(category)
    ));
    b.set("ConfiguredNotHitChance", lines);
}

/// `breakdown.TotalNumberOfHits`, `breakdown.TotalEHP` (`CalcDefence.lua:2920-2935`): the
/// mitigated hits, the chance not to be hit, the hits, and the damage of the enemy.
pub(in crate::calc) fn effective_hit_pool(
    b: &mut Breakdowns,
    (mitigated, not_hit, hits): (f64, f64, f64),
    incoming: f64,
) {
    b.set(
        "TotalNumberOfHits",
        vec![
            format!("{} ^8(Number of mitigated hits)", f(mitigated, 2)),
            format!(
                "/ {} ^8(Chance to even be hit)",
                f(1.0 - not_hit / 100.0, 2)
            ),
            format!(
                "= {} ^8(total average number of hits you can take)",
                f(hits, 2)
            ),
        ],
    );
    b.set(
        "TotalEHP",
        vec![
            format!(
                "{} ^8(total average number of hits you can take)",
                f(hits, 2)
            ),
            format!("x {} ^8(total incoming damage)", d(incoming)),
            format!("= {} ^8(total damage you can take)", d(hits * incoming)),
        ],
    );
}

/// `breakdown.EHPSurvivalTime` (`CalcDefence.lua:2993-3003`).
pub(in crate::calc) fn survival_time(b: &mut Breakdowns, hits: f64, skill_time: f64) {
    b.set(
        "EHPSurvivalTime",
        vec![
            format!(
                "{} ^8(total average number of hits you can take)",
                f(hits, 2)
            ),
            format!("x {} ^8enemy attack/cast time", f(skill_time, 2)),
            format!(
                "= {} seconds ^8(total time it would take to die)",
                f(hits * skill_time, 2)
            ),
        ],
    );
}

/// A minion or totem that takes damage before the player (`allyLifeList`).
pub(in crate::calc) struct AllyEntry {
    /// The output of the pool, such as `TotalMinionLife`.
    pub pool: &'static str,
    pub name: String,
    pub life: f64,
    pub count: f64,
}

impl AllyEntry {
    /// One ally of `pool`.
    pub(in crate::calc) fn single(pool: &'static str, name: &str, life: f64) -> Self {
        Self {
            pool,
            name: name.to_owned(),
            life,
            count: 1.0,
        }
    }
}

/// `breakdown[ally.life]` of the pools that have allies (`CalcDefence.lua:2574-2589`).
pub(in crate::calc) fn ally_life(b: &mut Breakdowns, entries: &[AllyEntry]) {
    for entry in entries {
        let count = if entry.count > 1.0 {
            format!("{}x ", num(entry.count))
        } else {
            String::new()
        };
        let line = format!("{} ^8({count}{})", d(entry.life), entry.name);
        b.entry(entry.pool).lines.push(line);
    }
}

/// `breakdown[ally.life]` of a pool that the configuration sets.
pub(in crate::calc) fn configured_ally_life(b: &mut Breakdowns, pool: &str, life: f64) {
    b.set(pool, vec![format!("{} ^8(from config)", d(life))]);
}
