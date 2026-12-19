//! Stats of skills of one kind: curses, Perfect Timing, warcries, Remnants, minion revival, Ice
//! Crystals, totems, and Parry (`CalcOffence.lua:1716-2111` and `6651-6713`).

use pob_core::breakdown::lua_format::{d, f, ne, num};
use pob_core::breakdown::{Breakdowns, MultiChain};
use pob_core::mod_db::{EvalConfig, ModStore};

use super::mod_lines;

/// `breakdown.<name> = breakdown.mod(skillModList, skillCfg, ...)`.
pub(in crate::calc) fn modifiers(
    b: &mut Breakdowns,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    name: &str,
    names: &[&str],
) {
    if let Some(lines) = mod_lines(db, cfg, names) {
        b.set(name, lines);
    }
}

/// `breakdown.CurseDelay`: the base delay, the delay and activation modifiers, and the delay
/// rounded up to the server tick.
pub(in crate::calc) fn curse_delay(
    b: &mut Breakdowns,
    (base, delay): (f64, f64),
    (delay_mod, activation_mod): (f64, f64),
) {
    if !ne(delay, base) {
        return;
    }
    let mut lines = vec![format!("{}s ^8(base)", f(base, 2))];
    if ne(delay_mod, 1.0) {
        lines.push(format!("x {} ^8(delay modifier)", f(delay_mod, 4)));
    }
    if ne(activation_mod, 1.0) {
        lines.push(format!(
            "/ {} ^8(activation modifier)",
            f(activation_mod, 4)
        ));
    }
    lines.push("rounded up to nearest server tick".to_owned());
    lines.push(format!("= {}s", f(delay, 3)));
    b.set("CurseDelay", lines);
}

/// `breakdown.PerfectTiming`.
pub(in crate::calc) fn perfect_timing(b: &mut Breakdowns, base: f64, factor: f64) {
    b.set(
        "PerfectTiming",
        vec![
            format!("{}s ^8(Base Timing)", f(base, 3)),
            format!("x {} ^8(effect modifiers)", f(factor, 2)),
            "\n".to_owned(),
            format!("= {}s ^8(Perfect Timing Window)", f(base * factor, 3)),
        ],
    );
}

/// `breakdown.WarcryEffectMod`: the effect modifiers, scaled by the uptime of the warcry.
/// `max_hit` is the `WarcryMaxHit` condition, which makes the uptime 100%.
pub(in crate::calc) fn warcry_effect(b: &mut Breakdowns, effect: f64, uptime: f64, max_hit: bool) {
    let mut lines = vec![format!("{} ^8(effect modifiers)", f(effect, 2))];
    if max_hit || ne(uptime, 1.0) {
        lines.push(if max_hit {
            "* 100% uptime (WarcryMaxHit Override)".to_owned()
        } else {
            format!("* {}% ^8(uptime)", f(uptime * 100.0, 2))
        });
        lines.push(format!("= {}%", f(effect * uptime * 100.0, 1)));
    }
    b.set("WarcryEffectMod", lines);
}

/// What one Remnant or flame of a skill gives: the output name, the text of the base value and of
/// the total, and whether the values are percentages.
struct RemnantGain {
    name: &'static str,
    base: &'static str,
    total: &'static str,
    percent: bool,
}

const REMNANT_GAINS: [RemnantGain; 4] = [
    RemnantGain {
        name: "LifeGainPerRemnant",
        base: "base life per remnant",
        total: "life per remnant",
        percent: false,
    },
    RemnantGain {
        name: "ManaGainPerRemnant",
        base: "base mana per remnant",
        total: "mana per remnant",
        percent: false,
    },
    RemnantGain {
        name: "BreachFlameLifeLeech",
        base: "base life leech per flame",
        total: "life leech per flame",
        percent: true,
    },
    RemnantGain {
        name: "BreachFlameManaLeech",
        base: "base mana leech per flame",
        total: "mana leech per flame",
        percent: true,
    },
];

/// `breakdown.<name>` of a gain per Remnant or per flame, such as `ManaGainPerRemnant`, from its
/// base value and the Remnant effect modifier.
pub(in crate::calc) fn remnant_gain(b: &mut Breakdowns, name: &str, base: f64, effect: f64) {
    let Some(gain) = REMNANT_GAINS.iter().find(|gain| gain.name == name) else {
        return;
    };
    let unit = if gain.percent { "%" } else { "" };
    b.set(
        name,
        vec![
            format!("{}{unit} ^8({})", d(base), gain.base),
            format!("x {} ^8(remnant effect modifier)", f(effect, 2)),
            format!("= {}{unit} ^8({})", d((base * effect).floor()), gain.total),
        ],
    );
}

/// `breakdown.ChaosGainPerFlame`. `doubled` is whether the flames have double effect on the
/// player.
pub(in crate::calc) fn chaos_gain_per_flame(
    b: &mut Breakdowns,
    (base, effect): (f64, f64),
    doubled: bool,
    gain: f64,
) {
    let mut lines = vec![
        format!("{}% ^8(base chaos gain per flame)", d(base)),
        format!("x {} ^8(remnant effect modifier)", f(effect, 2)),
    ];
    if doubled {
        lines.push("x 2 ^8(doubled effect of Flames of Chayula on you)".to_owned());
    }
    lines.push(format!(
        "= {}% ^8(damage gained as chaos per flame)",
        d(gain)
    ));
    b.set("ChaosGainPerFlame", lines);
}

/// `breakdown.MinionRevivalSpeed`.
pub(in crate::calc) fn minion_revival(b: &mut Breakdowns, base: f64, speed: f64) {
    b.set(
        "MinionRevivalSpeed",
        vec![
            format!("{}s ^8(Base Revival Time)", f(base, 3)),
            format!("x 1 / {} ^8(effect modifiers)", f(speed, 2)),
            "\n".to_owned(),
            format!("= {}s ^8(Total Revival Time)", f(base / speed, 3)),
        ],
    );
}

/// `breakdown.IceCrystalLife`.
pub(in crate::calc) fn ice_crystal_life(b: &mut Breakdowns, base: f64, factor: f64) {
    b.set(
        "IceCrystalLife",
        vec![
            format!("{} ^8(Base Crystal Life)", f(base, 0)),
            format!("x {} ^8(effect modifiers)", f(factor, 2)),
            "\n".to_owned(),
            format!("= {} ^8(Ice Crystal Life)", f(base * factor, 0)),
        ],
    );
}

/// The values of the placement of a totem.
pub(in crate::calc) struct TotemPlacement {
    /// Base placement speed.
    pub base: f64,
    /// Increased and more placement speed.
    pub modifiers: (f64, f64),
    pub action_speed: f64,
    pub speed: f64,
}

/// `breakdown.TotemPlacementTime`.
pub(in crate::calc) fn totem_placement(b: &mut Breakdowns, placement: &TotemPlacement) {
    let (inc, more) = placement.modifiers;
    let increased = 1.0 + inc / 100.0;
    let mut lines = Vec::new();
    let base = format!("{} ^8(base placement speed)", f(placement.base, 2));
    MultiChain::new(Some((base, placement.base)))
        .label("Placement speed:")
        .factor(
            format!("{} ^8(increased/reduced placement speed)", f(increased, 2)),
            increased,
        )
        .factor(
            format!("{} ^8(more/less placement speed)", f(more, 2)),
            more,
        )
        .factor(
            format!("{} ^8(action speed modifier)", f(placement.action_speed, 2)),
            placement.action_speed,
        )
        .total(format!("= {} ^8per second", f(placement.speed, 2)))
        .write(&mut lines);
    b.set("TotemPlacementTime", lines);
}

/// `breakdown.ActiveTotemLimit`. `configured` is whether the configuration sets the number of
/// summoned totems.
pub(in crate::calc) fn active_totem_limit(b: &mut Breakdowns, summoned: f64, configured: bool) {
    let source = if configured {
        "overridden from the Configuration tab"
    } else {
        "can be overridden in the Configuration tab"
    };
    b.set(
        "ActiveTotemLimit",
        vec![format!("Totems Summoned: {} ^8({source})", num(summoned))],
    );
}

/// `breakdown.TotemLife`: the life of an allied monster of the totem level, the life multiplier of
/// the totem type, and the life modifier.
pub(in crate::calc) fn totem_life(
    b: &mut Breakdowns,
    (level, monster_life): (f64, f64),
    (life_mult, life_mod): (f64, f64),
    total: f64,
) {
    let level = num(level);
    b.set(
        "TotemLife",
        vec![
            format!("Totem level: {level}"),
            format!(
                "{} ^8(base life for a level {level} monster)",
                num(monster_life)
            ),
            format!(
                "x {} ^8(life multiplier for this totem type)",
                num(life_mult)
            ),
            format!("x {} ^8(totem life modifier)", num(life_mod)),
            format!("= {}", num(total)),
        ],
    );
}

/// `breakdown.ParryDebuffMagnitudeMod`: the modifiers of the magnitude, and the damage taken that
/// the debuff gives. `more` is the more multiplier times the debuff effect modifier.
pub(in crate::calc) fn parry_magnitude(
    b: &mut Breakdowns,
    (inc, more): (f64, f64),
    factor: f64,
    base: f64,
) {
    b.set(
        "ParryDebuffMagnitudeMod",
        vec![
            "Modifiers to Parry Debuff Magnitude:".to_owned(),
            String::new(),
            format!("x {} ^8(increased magnitude)", f(1.0 + inc / 100.0, 2)),
            format!("x {} ^8(more magnitude)", f(more + 1.0, 2)),
            format!("= {}", f(factor, 2)),
            String::new(),
            "Resulting Parry Debuff Magnitude:".to_owned(),
            format!("{}% more damage taken ^8(base magnitude)", f(base, 2)),
            format!("x {}", f(factor, 2)),
            format!("= {}% more damage taken", f(base * factor, 2)),
            "^8Note: Only the highest Parry Debuff magnitude will be counted".to_owned(),
        ],
    );
}

/// `breakdown.ParryDebuffDuration`.
pub(in crate::calc) fn parry_duration(
    b: &mut Breakdowns,
    (base, factor): (f64, f64),
    expiration: f64,
    total: f64,
) {
    let mut lines = vec![
        "Duration of parry debuff on enemy:\n".to_owned(),
        String::new(),
        format!("{}s ^8(base duration)", f(base, 2)),
        format!("x {} ^8(modifier)", f(factor, 2)),
    ];
    if ne(expiration, 1.0) {
        lines.push(format!(
            "x {} ^8(buff expiration multiplier)",
            f(expiration, 2)
        ));
    }
    lines.push(format!("= {}s", f(total, 2)));
    b.set("ParryDebuffDuration", lines);
}

/// `breakdown.ParryRangeNonProj` or `breakdown.ParryRangeProj`.
pub(in crate::calc) fn parry_range(b: &mut Breakdowns, name: &str, base: f64, factor: f64) {
    let (title, kind) = if name == "ParryRangeProj" {
        ("Max Parry distance vs. projectiles:\n", "projectiles")
    } else {
        ("Max Parry distance vs. non-projectiles:", "non-projectiles")
    };
    b.set(
        name,
        vec![
            title.to_owned(),
            String::new(),
            format!("{} m ^8(base parry range for {kind})", f(base, 1)),
            format!("x {} ^8(modifier)", f(factor, 1)),
            format!("= {} m", f(base * factor, 1)),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(b: &Breakdowns, name: &str) -> Vec<String> {
        b.get(name).map_or_default(|b| b.lines.clone())
    }

    #[test]
    fn remnant_gains_round_down_and_show_percentages_for_flames() {
        let mut b = Breakdowns::default();
        // `ManaGainPerRemnant` of an upstream build.
        remnant_gain(&mut b, "ManaGainPerRemnant", 224.0, 1.4);
        assert_eq!(
            lines(&b, "ManaGainPerRemnant"),
            [
                "224 ^8(base mana per remnant)",
                "x 1.40 ^8(remnant effect modifier)",
                "= 313 ^8(mana per remnant)",
            ]
        );
        remnant_gain(&mut b, "BreachFlameLifeLeech", 3.0, 1.5);
        assert_eq!(
            lines(&b, "BreachFlameLifeLeech").last().map(String::as_str),
            Some("= 4% ^8(life leech per flame)")
        );
    }

    #[test]
    fn revival_and_crystal_life_show_the_base_and_the_modifiers() {
        let mut b = Breakdowns::default();
        // `MinionRevivalSpeed` and `IceCrystalLife` of upstream builds.
        minion_revival(&mut b, 7.5, 1.25);
        assert_eq!(
            lines(&b, "MinionRevivalSpeed"),
            [
                "7.500s ^8(Base Revival Time)",
                "x 1 / 1.25 ^8(effect modifiers)",
                "\n",
                "= 6.000s ^8(Total Revival Time)",
            ]
        );
        ice_crystal_life(&mut b, 16227.0, 1.0);
        assert_eq!(
            lines(&b, "IceCrystalLife"),
            [
                "16,227 ^8(Base Crystal Life)",
                "x 1.00 ^8(effect modifiers)",
                "\n",
                "= 16,227 ^8(Ice Crystal Life)",
            ]
        );
    }

    #[test]
    fn totems_show_the_placement_speed_the_summoned_totems_and_the_life() {
        let mut b = Breakdowns::default();
        // A Spell Totem of an upstream build with 3 totems in the configuration.
        let placement = TotemPlacement {
            base: 1.0 / 0.6,
            modifiers: (294.0, 1.0),
            action_speed: 1.0,
            speed: 1.0 / 0.6 * 3.94,
        };
        totem_placement(&mut b, &placement);
        assert_eq!(
            lines(&b, "TotemPlacementTime"),
            [
                "Placement speed:",
                "1.67 ^8(base placement speed)",
                "x 3.94 ^8(increased/reduced placement speed)",
                "= 6.57 ^8per second",
            ]
        );
        active_totem_limit(&mut b, 3.0, true);
        assert_eq!(
            lines(&b, "ActiveTotemLimit"),
            ["Totems Summoned: 3 ^8(overridden from the Configuration tab)"]
        );
        totem_life(&mut b, (48.0, 3438.0), (1.0, 1.0), 3438.0);
        assert_eq!(
            lines(&b, "TotemLife"),
            [
                "Totem level: 48",
                "3,438 ^8(base life for a level 48 monster)",
                "x 1 ^8(life multiplier for this totem type)",
                "x 1 ^8(totem life modifier)",
                "= 3,438",
            ]
        );
    }

    #[test]
    fn a_curse_delay_shows_only_the_modifiers_that_change_it() {
        let mut b = Breakdowns::default();
        curse_delay(&mut b, (1.5, 1.5), (1.0, 1.0));
        assert!(b.get("CurseDelay").is_none());
        curse_delay(&mut b, (1.5, 1.2), (1.0, 1.25));
        assert_eq!(
            lines(&b, "CurseDelay"),
            [
                "1.50s ^8(base)",
                "/ 1.2500 ^8(activation modifier)",
                "rounded up to nearest server tick",
                "= 1.200s",
            ]
        );
    }

    #[test]
    fn warcry_effect_shows_the_uptime_when_it_is_not_full() {
        let mut b = Breakdowns::default();
        warcry_effect(&mut b, 1.2, 1.0, false);
        assert_eq!(lines(&b, "WarcryEffectMod"), ["1.20 ^8(effect modifiers)"]);
        warcry_effect(&mut b, 1.2, 0.5, false);
        assert_eq!(
            lines(&b, "WarcryEffectMod"),
            [
                "1.20 ^8(effect modifiers)",
                "* 50.00% ^8(uptime)",
                "= 60.0%",
            ]
        );
    }
}
