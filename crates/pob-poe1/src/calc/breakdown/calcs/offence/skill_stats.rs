//! Modifiers, durations, cooldowns, and placement of a skill (`CalcOffence.lua:1140-1690`).

use pob_core::breakdown::lua_format::{d, f, ne, num};
use pob_core::breakdown::{Breakdowns, CalcBreakdown, MultiChain};
use pob_core::mod_db::{EvalConfig, ModStore, ModType};

/// `breakdown.mod`: increased and more modifiers of `names`, when they change the value.
#[must_use]
pub(in crate::calc) fn mod_lines(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    names: &[&str],
) -> Option<Vec<String>> {
    let inc = db.sum(ModType::Inc, names, cfg);
    let more = db.more(names, cfg);
    (inc != 0.0 || ne(more, 1.0)).then(|| {
        vec![
            format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
            format!("x {} ^8(more/less)", f(more, 2)),
            format!("= {}", f((1.0 + inc / 100.0) * more, 2)),
        ]
    })
}

/// `breakdown[name] = breakdown.mod(...)`, which removes the breakdown when the modifiers do not
/// change the value.
pub(in crate::calc) fn set_mod(
    b: &mut Breakdowns,
    name: &str,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    names: &[&str],
) {
    match mod_lines(db, cfg, names) {
        Some(lines) => b.set(name, lines),
        None => b.remove(name),
    }
}

/// A duration that rounds up to server ticks.
pub(in crate::calc) struct Duration {
    pub base: f64,
    /// Duration modifier, when the breakdown shows it.
    pub modifier: Option<f64>,
    /// Multiplier of a debuff that expires slower or faster, when the breakdown shows it.
    pub debuff: Option<f64>,
    /// Whether the debuff multiplier shows before the duration modifier.
    pub debuff_first: bool,
    pub total: f64,
}

/// A duration (`CalcOffence.lua:1516-1527` and the other durations of the skill).
pub(in crate::calc) fn duration(b: &mut Breakdowns, name: &str, duration: &Duration) {
    let mut lines = vec![format!("{}s ^8(base)", f(duration.base, 2))];
    let modifier = duration
        .modifier
        .map(|modifier| format!("x {} ^8(duration modifier)", f(modifier, 4)));
    let debuff = duration
        .debuff
        .filter(|mult| ne(*mult, 1.0))
        .map(|mult| format!("/ {} ^8(debuff expires slower/faster)", f(1.0 / mult, 3)));
    if duration.debuff_first {
        lines.extend(debuff.into_iter().chain(modifier));
    } else {
        lines.extend(modifier.into_iter().chain(debuff));
    }
    lines.push("rounded up to nearest server tick".to_owned());
    lines.push(format!("= {}s", f(duration.total, 3)));
    b.set(name, lines);
}

/// Adds a first line that names the duration to the modifier breakdown `name`.
pub(in crate::calc) fn label_mod(b: &mut Breakdowns, name: &str, label: &str) {
    if let Some(breakdown) = b.get(name).cloned() {
        let mut lines = vec![label.to_owned()];
        lines.extend(breakdown.lines);
        b.set(name, lines);
    }
}

/// `breakdown[durationType.."Uptime"]` (`CalcOffence.lua:1666-1688`).
pub(in crate::calc) fn uptime(
    b: &mut Breakdowns,
    name: &str,
    (duration, cooldown, waits): (f64, f64, bool),
    uptime: f64,
) {
    let first = if waits {
        format!(
            "{}s / ({}s + {}s)",
            f(duration, 2),
            f(cooldown, 2),
            f(duration, 2)
        )
    } else {
        format!("{}s / {}s", f(duration, 2), f(cooldown, 2))
    };
    b.set(name, vec![first, format!("= {}%", d(uptime))]);
}

/// `breakdown.Cooldown` (`CalcOffence.lua:1326-1337`).
pub(in crate::calc) fn cooldown(
    b: &mut Breakdowns,
    (base, inc): (f64, f64),
    rounded: bool,
    total: f64,
) {
    let mut lines = vec![
        format!("{}s ^8(base)", f(base, 2)),
        format!(
            "/ {} ^8(increased/reduced cooldown recovery)",
            f(1.0 + inc / 100.0, 2)
        ),
    ];
    if rounded {
        lines.push("rounded up to nearest server tick".to_owned());
    }
    lines.push(format!("= {}s", f(total, 3)));
    b.set("Cooldown", lines);
}

/// `breakdown.TrapCooldown` (`CalcOffence.lua:1309-1316`).
pub(in crate::calc) fn trap_cooldown(b: &mut Breakdowns, (base, inc): (f64, f64), total: f64) {
    b.set(
        "TrapCooldown",
        vec![
            format!("{}s ^8(base)", f(base, 2)),
            format!(
                "/ {} ^8(increased/reduced cooldown recovery)",
                f(1.0 + inc / 100.0, 2)
            ),
            "rounded up to nearest server tick".to_owned(),
            format!("= {}s", f(total, 3)),
        ],
    );
}

/// `breakdown.StoredUses` (`CalcOffence.lua:1343-1350`).
pub(in crate::calc) fn stored_uses(b: &mut Breakdowns, base: f64, additional: f64) {
    let plural = |count: f64| if ne(count, 1.0) { "s" } else { "" };
    let mut lines = vec![format!("{} ^8(skill use{})", d(base), plural(base))];
    if additional != 0.0 {
        let total = base + additional;
        lines.push(format!(
            "+ {} ^8(additional use{})",
            d(additional),
            plural(additional)
        ));
        lines.push(format!("= {} ^8(total use{})", d(total), plural(total)));
    }
    b.set("StoredUses", lines);
}

/// A rate of throwing or placing, from its base rate and its modifiers.
pub(in crate::calc) struct Rate<'a> {
    pub label: &'a str,
    /// Text and value of the base rate.
    pub base: (&'a str, f64),
    /// Texts and values of the factors.
    pub factors: Vec<(&'a str, f64)>,
    pub total: f64,
}

/// A rate such as `breakdown.TrapThrowingSpeed` (`CalcOffence.lua:1287-1296`).
pub(in crate::calc) fn rate(b: &mut Breakdowns, name: &str, rate: &Rate<'_>) {
    let mut lines = Vec::new();
    let (text, base) = rate.base;
    let mut chain = MultiChain::new(Some((format!("{} ^8({text})", f(base, 2)), base)))
        .label(rate.label)
        .total(format!("= {} ^8per second", f(rate.total, 2)));
    for &(text, value) in &rate.factors {
        chain = chain.factor(format!("{} ^8({text})", f(value, 2)), value);
    }
    chain.write(&mut lines);
    b.set(name, lines);
}

/// A time per throw from a rate and its time modifier, such as `breakdown.TrapThrowingTime`.
pub(in crate::calc) fn throwing_time(
    b: &mut Breakdowns,
    name: &str,
    (rate, time_mod): (f64, f64),
    time: f64,
) {
    let base = 1.0 / (rate * time_mod);
    let mut lines = Vec::new();
    MultiChain::new(Some((
        format!("{} ^8(base throwing time)", f(base, 2)),
        base,
    )))
    .label("Throwing time:")
    .factor(format!("{} ^8(total modifier)", f(time_mod, 2)), time_mod)
    .total(format!("= {} ^8seconds per throw", f(time, 2)))
    .write(&mut lines);
    b.set(name, lines);
}

/// `breakdown.ActiveTotemLimit` (`CalcOffence.lua:1440-1444`).
pub(in crate::calc) fn active_totems(b: &mut Breakdowns, summoned: f64, configured: bool) {
    let source = if configured {
        " ^8(overridden from the Configuration tab)"
    } else {
        " ^8(can be overridden in the Configuration tab)"
    };
    b.set(
        "ActiveTotemLimit",
        vec![format!("Totems Summoned: {}{source}", num(summoned))],
    );
}

/// `breakdown.TotemLife` (`CalcOffence.lua:1452-1458`).
pub(in crate::calc) fn totem_life(
    b: &mut Breakdowns,
    level: f64,
    (base, multiplier, modifier): (f64, f64, f64),
    total: f64,
) {
    let level = num(level);
    b.set(
        "TotemLife",
        vec![
            format!("Totem level: {level}"),
            format!("{} ^8(base life for a level {level} monster)", num(base)),
            format!(
                "x {} ^8(life multiplier for this totem type)",
                num(multiplier)
            ),
            format!("x {} ^8(totem life modifier)", num(modifier)),
            format!("= {}", num(total)),
        ],
    );
}

/// A breakdown that only shows a radius, such as `breakdown.WeaponRange`.
pub(in crate::calc) fn radius_only(b: &mut Breakdowns, name: &str, radius: f64) {
    b.set_breakdown(
        name,
        CalcBreakdown {
            radius: Some(radius),
            ..CalcBreakdown::default()
        },
    );
}

/// `breakdown.WarcryEffectMod` (`CalcOffence.lua:1233-1245`).
pub(in crate::calc) fn warcry_effect(
    b: &mut Breakdowns,
    effect: f64,
    (uptime, max_hit): (f64, bool),
    total: f64,
) {
    let mut lines = vec![format!("{} ^8(effect modifiers)", f(effect, 2))];
    if max_hit {
        lines.push("* 100% uptime (WarcryMaxHit Override)".to_owned());
    } else if ne(uptime, 1.0) {
        lines.push(format!("* {}% ^8(uptime)", f(uptime * 100.0, 2)));
    }
    if max_hit || ne(uptime, 1.0) {
        lines.push(format!("= {}%", f(total * 100.0, 1)));
    }
    b.set("WarcryEffectMod", lines);
}

/// `breakdown[pool.."ReservedMod"]` (`CalcOffence.lua:1204-1217`).
pub(in crate::calc) fn reserved_mod(
    b: &mut Breakdowns,
    pool: &str,
    (inc, more, efficiency): (f64, f64, f64),
    total: f64,
) {
    if inc == 0.0 && !ne(more, 1.0) {
        return;
    }
    b.set(
        format!("{pool}ReservedMod"),
        vec![
            format!("{} ^8(increased/reduced)", f(1.0 + inc / 100.0, 2)),
            format!("x {} ^8(more/less)", f(more, 2)),
            format!("/ {} ^8(reservation efficiency)", f(efficiency, 2)),
            format!("= {}", f(total, 2)),
        ],
    );
}
