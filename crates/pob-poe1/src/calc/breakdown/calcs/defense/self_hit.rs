//! `breakdown.SelfHitDamage`: the damage that a skill deals to the player
//! (`calcs.applyDmgTakenConversion`, `CalcOffence.lua:6018-6163`).

use pob_core::breakdown::Breakdowns;
use pob_core::breakdown::lua_format::{d, f, ne};

/// The part of a hit that the player takes as one damage type.
pub(in crate::calc) struct TakenPart<'a> {
    pub kind: &'a str,
    /// Share of the hit that the player takes as this type.
    pub share: f64,
    /// Damage of this type before mitigation.
    pub damage: f64,
    /// Resistance, damage reduction, and damage taken modifiers, as one factor.
    pub mult: f64,
}

/// What a modifier that damages the player says about its damage.
#[derive(Clone)]
pub(in crate::calc) enum SelfHitSource {
    /// Trauma: the damage per stack, the stacks, and whether they are the sustainable ones.
    Trauma(f64, f64, bool),
    /// Heartbound Loop, with the minions of each cast.
    HeartboundLoop(f64),
    StormSecret,
    EyeOfInnocence,
    /// Echoes of Creation: life, percent of life, and the average number of warcries.
    EchoesOfCreation(f64, f64, f64),
    /// Scold's Bridle: mana cost, and percent of it.
    ScoldsBridle(f64, f64),
    EnmitysEmbrace,
}

/// One modifier that damages the player.
pub(in crate::calc) struct SelfHitText<'a> {
    pub source: SelfHitSource,
    /// Damage of the hit, before the player takes it as other types.
    pub base: f64,
    pub parts: &'a [TakenPart<'a>],
    /// Damage that the player takes from one hit.
    pub taken: f64,
}

impl SelfHitText<'_> {
    /// The lines of `applyDmgTakenConversion`.
    fn taken_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for part in self.parts.iter().filter(|part| part.share != 0.0) {
            let kind = part.kind;
            lines.push(format!("{kind} Damage Taken"));
            if ne(part.share, 1.0) {
                lines.push(format!(
                    "^8=^7 {}^8 (Base Damage)^7 * {}^8 (Damage taken as {kind})",
                    d(self.base),
                    f(part.share, 2)
                ));
            }
            if ne(part.mult, 1.0) {
                lines.push(format!(
                    "^8=^7 {}^8 ({kind} Damage)^7 * {}^8 (Damage taken multi)",
                    d(part.damage),
                    f(part.mult, 4)
                ));
            }
            lines.push(format!(
                "^8=^7 {}^8 ({kind} Damage taken)",
                d(part.damage * part.mult)
            ));
            lines.push(String::new());
        }
        lines
    }

    /// The first line, with the damage of the hit.
    fn base_line(&self) -> String {
        let base = self.base;
        match self.source {
            SelfHitSource::Trauma(per_stack, stacks, sustainable) => format!(
                "{} ^8(base Physical damage)^7 * {} ^8({} trauma)^7 = {} Physical damage",
                d(per_stack),
                f(stacks, 2),
                if sustainable {
                    "sustainable"
                } else {
                    "current"
                },
                f(base, 2)
            ),
            SelfHitSource::EchoesOfCreation(life, percent, warcries) => format!(
                "Echoes of Creation base damage: {} ^8(Life)^7 * {}% * {} ^8(Avg. Warcry \
                 Count)^7 = {}",
                d(life),
                d(percent),
                f(warcries, 2),
                f(base, 2)
            ),
            SelfHitSource::ScoldsBridle(cost, percent) => format!(
                "Scold's Bridle base damage: {} ^8(Mana Cost)^7 * {}% = {}",
                d(cost),
                d(percent),
                f(base, 2)
            ),
            _ => format!("{} base damage: {}", self.name(), d(base)),
        }
    }

    const fn name(&self) -> &'static str {
        match self.source {
            SelfHitSource::Trauma(..) => "Trauma",
            SelfHitSource::HeartboundLoop(_) => "Heartbound Loop",
            SelfHitSource::StormSecret => "Storm Secret",
            SelfHitSource::EyeOfInnocence => "Eye of Innocence",
            SelfHitSource::EchoesOfCreation(..) => "Echoes of Creation",
            SelfHitSource::ScoldsBridle(..) => "Scold's Bridle",
            SelfHitSource::EnmitysEmbrace => "Enmity's Embrace",
        }
    }

    /// The last line, with the damage that the player takes.
    fn total_line(&self) -> String {
        let (name, taken) = (self.name(), self.taken);
        match self.source {
            SelfHitSource::HeartboundLoop(minions) => format!(
                "Total {name} damage taken per cast/attack: {} * {} ^8(minions per cast)^7 = {}",
                f(taken, 2),
                d(minions),
                f(taken * minions, 2)
            ),
            SelfHitSource::StormSecret => format!(
                "Total {name} damage taken per Herald of Thunder Hit: {}",
                f(taken, 2)
            ),
            SelfHitSource::EchoesOfCreation(..) => {
                format!("Total {name} damage taken per Attack: {} ", f(taken, 2))
            }
            _ => format!(
                "Total {name} damage taken per cast/attack: {} ",
                f(taken, 2)
            ),
        }
    }
}

/// `breakdown.SelfHitDamage`: the lines of each modifier, with an empty line between them.
pub(in crate::calc) fn self_hit_damage(b: &mut Breakdowns, hits: &[SelfHitText<'_>]) {
    let mut lines = Vec::new();
    for hit in hits {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(hit.base_line());
        lines.push(String::new());
        lines.extend(hit.taken_lines());
        lines.push(hit.total_line());
    }
    if !lines.is_empty() {
        b.set("SelfHitDamage", lines);
    }
}

#[cfg(test)]
mod tests {
    use super::{Breakdowns, SelfHitSource, SelfHitText, TakenPart, self_hit_damage};

    #[test]
    fn trauma_shows_each_type_that_the_player_takes() {
        let parts = [
            TakenPart {
                kind: "Physical",
                share: 0.5,
                damage: 100.0,
                mult: 0.8,
            },
            TakenPart {
                kind: "Fire",
                share: 0.5,
                damage: 100.0,
                mult: 1.0,
            },
        ];
        let hit = SelfHitText {
            source: SelfHitSource::Trauma(100.0, 2.0, false),
            base: 200.0,
            parts: &parts,
            taken: 180.0,
        };
        let mut b = Breakdowns::default();
        self_hit_damage(&mut b, &[hit]);
        let lines = b.get("SelfHitDamage").map(|x| x.lines.clone());
        assert_eq!(
            lines.unwrap_or_default(),
            [
                "100 ^8(base Physical damage)^7 * 2.00 ^8(current trauma)^7 = 200.00 Physical \
                 damage",
                "",
                "Physical Damage Taken",
                "^8=^7 200^8 (Base Damage)^7 * 0.50^8 (Damage taken as Physical)",
                "^8=^7 100^8 (Physical Damage)^7 * 0.8000^8 (Damage taken multi)",
                "^8=^7 80^8 (Physical Damage taken)",
                "",
                "Fire Damage Taken",
                "^8=^7 200^8 (Base Damage)^7 * 0.50^8 (Damage taken as Fire)",
                "^8=^7 100^8 (Fire Damage taken)",
                "",
                "Total Trauma damage taken per cast/attack: 180.00 ",
            ]
        );
    }
}
