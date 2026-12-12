//! Breakdowns of warcries and the attacks that they exert, which upstream writes the same way for
//! both games (`CalcOffence.lua`).

use super::calc::Breakdowns;
use super::lua_format::{d, f};

/// The values of the uptime of one warcry that exerts the attack.
pub struct CryUptime {
    /// Number of attacks that one warcry exerts.
    pub exerts: f64,
    /// Attacks per second.
    pub speed: f64,
    /// Cooldown of the warcry.
    pub cooldown: f64,
    /// Time that one use of the warcry takes.
    pub cast_time: f64,
    /// Uses that the warcry stores.
    pub stored_uses: f64,
    /// Uptime, in percent.
    pub uptime: f64,
}

/// `breakdown[<Cry>.."UpTimeRatio"]`, such as `AncestralUpTimeRatio`.
pub fn cry_uptime(b: &mut Breakdowns, name: &str, cry: &CryUptime) {
    let mut lines = vec![
        format!("({} ^8(number of exerts)", d(cry.exerts)),
        format!("/ {}) ^8(attacks per second)", f(cry.speed, 2)),
    ];
    if cry.cast_time > 0.0 {
        lines.push(format!("/ ({} ^8(warcry cooldown)", f(cry.cooldown, 2)));
        lines.push(format!("+ {}) ^8(warcry casttime)", f(cry.cast_time, 2)));
    } else {
        lines.push(format!(
            "/ {} ^8(average warcry cooldown)",
            f(cry.cooldown, 2)
        ));
    }
    lines.push(format!("* {} ^8(stored uses)", d(cry.stored_uses)));
    lines.push(format!("= {}%", d(cry.uptime)));
    b.set(format!("{name}UpTimeRatio"), lines);
}

/// `breakdown.IntimidatingAvgDmg`: `chance` is the chance to not deal double damage, in percent.
pub fn intimidating_damage(b: &mut Breakdowns, chance: f64, damage: f64) {
    b.set(
        "IntimidatingAvgDmg",
        vec![
            "Average Intimidating Cry Damage:".to_owned(),
            format!(
                "{}% ^8(base double damage increase to hit 100%)",
                f(chance, 2)
            ),
            format!("x {} ^8(double damage multiplier)", d(2.0)),
            format!("= {}", f(damage, 2)),
        ],
    );
}

/// `breakdown.RallyingAvgDmg`: the damage per nearby ally, and the allies that count.
pub fn rallying_damage(b: &mut Breakdowns, per_ally: f64, allies: f64, damage: f64) {
    b.set(
        "RallyingAvgDmg",
        vec![
            "Average Rallying Cry Damage:".to_owned(),
            format!("{} ^8(average damage multiplier per ally)", f(per_ally, 2)),
            format!("x {} ^8(number of nearby allies (max=5))", d(allies)),
            format!("= {}", f(damage, 2)),
        ],
    );
}

/// `breakdown.<prefix>HitEffect` of Intimidating Cry and Rallying Cry: `1 + damage x uptime`.
pub fn hit_effect(b: &mut Breakdowns, prefix: &str, damage: f64, uptime: f64, effect: f64) {
    b.set(
        format!("{prefix}HitEffect"),
        vec![
            format!("1 + ({} ^8(average exerted damage)", f(damage, 2)),
            format!("x {}) ^8(uptime %)", f(uptime / 100.0, 2)),
            format!("= {}", f(effect, 2)),
        ],
    );
}

/// `breakdown.ExertedAttackUptimeRatio`: the uptime of each warcry that has one, by the name of
/// the warcry, such as `Battlemage`.
pub fn exerted_uptime(b: &mut Breakdowns, cries: &[(&str, f64)], uptime: f64) {
    let mut lines = vec!["Maximum of:".to_owned()];
    lines.extend(
        cries
            .iter()
            .map(|(name, value)| format!("{}% ^8({name} Cry Uptime)", d(*value))),
    );
    lines.push(format!("= {}%", d(uptime)));
    b.set("ExertedAttackUptimeRatio", lines);
}

/// `breakdown.ExertedAttackHitEffect`: the average damage of exerted attacks, by their uptime.
pub fn exerted_hit_effect(b: &mut Breakdowns, damage: f64, uptime: f64, effect: f64) {
    b.set(
        "ExertedAttackHitEffect",
        vec![
            format!("({} ^8(average exerted damage)", f(damage, 2)),
            format!("x {}) ^8(uptime %)", f(uptime / 100.0, 2)),
            format!("= {}", f(effect, 2)),
        ],
    );
}

/// `breakdown.FistOfWarUptimeRatio` and `breakdown.AvgFistOfWarDamageEffect`.
pub fn fist_of_war(
    b: &mut Breakdowns,
    (speed, cooldown, uptime): (f64, f64, f64),
    (damage, effect): (f64, f64),
) {
    b.set(
        "FistOfWarUptimeRatio",
        vec![
            format!("min( (1 / {}) ^8(second per attack)", f(speed, 2)),
            format!("/ {}, 1) ^8(fist of war cooldown)", f(cooldown, 2)),
            format!("= {}%", d(uptime)),
        ],
    );
    b.set(
        "AvgFistOfWarDamageEffect",
        vec![
            format!("1 + ({} ^8(fist of war damage multiplier)", f(damage, 2)),
            format!("x {}) ^8(fist of war uptime ratio)", f(uptime / 100.0, 2)),
            format!("= {}", f(effect, 2)),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, CryUptime, cry_uptime, exerted_uptime};

    #[test]
    fn cry_uptime_shows_the_cast_time_only_when_the_warcry_has_one() {
        let mut b = Breakdowns::default();
        let cry = CryUptime {
            exerts: 4.0,
            speed: 2.5,
            cooldown: 4.0,
            cast_time: 0.0,
            stored_uses: 1.0,
            uptime: 40.0,
        };
        cry_uptime(&mut b, "Seismic", &cry);
        let lines = b.get("SeismicUpTimeRatio").map(|x| x.lines.clone());
        assert_eq!(
            lines.unwrap_or_default(),
            [
                "(4 ^8(number of exerts)",
                "/ 2.50) ^8(attacks per second)",
                "/ 4.00 ^8(average warcry cooldown)",
                "* 1 ^8(stored uses)",
                "= 40%",
            ]
        );
    }

    #[test]
    fn exerted_uptime_lists_each_warcry_with_an_uptime() {
        let mut b = Breakdowns::default();
        exerted_uptime(&mut b, &[], 0.0);
        let lines = b.get("ExertedAttackUptimeRatio").map(|x| x.lines.clone());
        assert_eq!(lines.unwrap_or_default(), ["Maximum of:", "= 0%"]);
        exerted_uptime(&mut b, &[("Battlemage", 25.5)], 25.5);
        let lines = b.get("ExertedAttackUptimeRatio").map(|x| x.lines.clone());
        assert_eq!(
            lines.unwrap_or_default(),
            ["Maximum of:", "25% ^8(Battlemage Cry Uptime)", "= 25%"]
        );
    }
}
