//! What a flask, charm, or tincture does when it is used: the lines of its card
//! (`ItemsTabClass:AddItemTooltip`).

use pob_format::localize_number;

/// A line of what an item does when it is used, for example `Consumes 10 of 30 Charges on use`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardUsageLine {
    /// The line with its values.
    pub text: String,
    /// Whether the modifiers or the quality of the item change a value of its base. A buff line of
    /// the base is always shown as modified, like upstream.
    pub modified: bool,
}

/// A value of an item and the value of its base.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stat {
    /// Value of the item.
    pub value: f64,
    /// Value of the base.
    pub base: f64,
}

impl Stat {
    fn modified(self) -> bool {
        (self.value - self.base).abs() > f64::EPSILON
    }
}

/// Life or mana that a flask recovers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recovery {
    /// Recovery over the duration of the flask.
    pub gradual: f64,
    /// Recovery at once.
    pub instant: f64,
    /// Total recovery of the item and of its base.
    pub total: Stat,
}

/// The values of a flask or a charm (`flaskData` and `charmData` of `Item.lua`).
#[derive(Debug, Clone, PartialEq)]
pub struct ConsumableCard {
    /// Life that a life flask recovers.
    pub life: Option<Recovery>,
    /// Mana that a mana flask recovers.
    pub mana: Option<Recovery>,
    /// Duration in seconds.
    pub duration: Stat,
    /// Charges of one use.
    pub charges_used: Stat,
    /// Most charges.
    pub charges_max: Stat,
    /// Buff lines of the base.
    pub buff: Vec<String>,
}

/// `%d` of Lua: the whole part of the number.
fn whole(value: f64) -> String {
    localize_number(&value.trunc().to_string())
}

fn line(text: String, modified: bool) -> CardUsageLine {
    CardUsageLine { text, modified }
}

impl ConsumableCard {
    /// The lines of the card.
    #[must_use]
    pub fn lines(&self) -> Vec<CardUsageLine> {
        let mut out = Vec::new();
        let duration = self.duration;
        for (resource, recovery) in [("Life", self.life), ("Mana", self.mana)] {
            let Some(recovery) = recovery else { continue };
            if recovery.gradual != 0.0 {
                out.push(line(
                    format!(
                        "Recovers {} {resource} over {}0 Seconds",
                        whole(recovery.gradual),
                        localize_number(&format!("{:.1}", duration.value))
                    ),
                    recovery.total.modified() || duration.modified(),
                ));
            }
            if recovery.instant != 0.0 {
                out.push(line(
                    format!("Recovers {} {resource} instantly", whole(recovery.instant)),
                    recovery.total.modified(),
                ));
            }
        }
        if self.life.is_none() && self.mana.is_none() {
            out.push(line(
                format!(
                    "Lasts {} Seconds",
                    localize_number(&format!("{:.2}", duration.value))
                ),
                duration.modified(),
            ));
        }
        out.push(line(
            format!(
                "Consumes {} of {} Charges on use",
                whole(self.charges_used.value),
                whole(self.charges_max.value)
            ),
            self.charges_used.modified() || self.charges_max.modified(),
        ));
        out.extend(self.buff.iter().map(|text| line(text.clone(), true)));
        out
    }
}

/// The values of a tincture (`tinctureData` of `Item.lua`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TinctureCard {
    /// Seconds between two Mana Burn stacks.
    pub mana_burn: Stat,
    /// Seconds of the cooldown after the tincture is deactivated.
    pub cooldown: Stat,
}

impl TinctureCard {
    /// The lines of the card.
    #[must_use]
    pub fn lines(&self) -> Vec<CardUsageLine> {
        vec![
            line(
                format!(
                    "Inflicts Mana Burn every {} Seconds",
                    localize_number(&format!("{:.2}", self.mana_burn.value))
                ),
                self.mana_burn.modified(),
            ),
            line(
                format!(
                    "{} Second Cooldown When Deactivated",
                    localize_number(&format!("{:.2}", self.cooldown.value))
                ),
                self.cooldown.modified(),
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::{ConsumableCard, Recovery, Stat, TinctureCard};

    fn stat(value: f64, base: f64) -> Stat {
        Stat { value, base }
    }

    #[test]
    fn a_life_flask_shows_its_recovery_duration_and_charges() {
        let card = ConsumableCard {
            life: Some(Recovery {
                gradual: 1920.6,
                instant: 0.0,
                total: stat(1920.6, 1600.0),
            }),
            mana: None,
            duration: stat(3.5, 3.5),
            charges_used: stat(15.0, 15.0),
            charges_max: stat(45.0, 45.0),
            buff: Vec::new(),
        };
        let lines = card.lines();
        let texts: Vec<_> = lines.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(
            texts,
            [
                "Recovers 1,920 Life over 3.50 Seconds",
                "Consumes 15 of 45 Charges on use"
            ]
        );
        assert!(lines[0].modified);
        assert!(!lines[1].modified);
    }

    #[test]
    fn a_utility_flask_lasts_and_shows_its_buff() {
        let card = ConsumableCard {
            life: None,
            mana: None,
            duration: stat(4.8, 4.0),
            charges_used: stat(30.0, 30.0),
            charges_max: stat(50.0, 60.0),
            buff: vec!["+40% to Fire Resistance".to_owned()],
        };
        let texts: Vec<_> = card.lines().into_iter().map(|line| line.text).collect();
        assert_eq!(
            texts,
            [
                "Lasts 4.80 Seconds",
                "Consumes 30 of 50 Charges on use",
                "+40% to Fire Resistance"
            ]
        );
    }

    #[test]
    fn a_tincture_shows_its_mana_burn_and_cooldown() {
        let card = TinctureCard {
            mana_burn: stat(0.71, 0.71),
            cooldown: stat(6.0, 8.0),
        };
        let lines = card.lines();
        assert_eq!(lines[0].text, "Inflicts Mana Burn every 0.71 Seconds");
        assert_eq!(lines[1].text, "6.00 Second Cooldown When Deactivated");
        assert!(lines[1].modified && !lines[0].modified);
    }
}
