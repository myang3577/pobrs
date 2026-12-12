//! `breakdown.EffectiveSourceRate`: the rate of the skill or event that triggers
//! (`CalcTriggers.lua:443-742`).

use pob_core::breakdown::lua_format::{d, f};

use super::{BrandActivation, TriggerText};

/// The lines of `breakdown.EffectiveSourceRate`, as the trigger calculation changes the rate.
#[derive(Default)]
pub(in crate::calc) struct SourceRate {
    pub lines: Vec<String>,
}

impl SourceRate {
    /// The first lines: the rate of the skill `source` that triggers, if the rule has one.
    pub(in crate::calc) fn new(
        text: &TriggerText,
        trigger_name: &str,
        source: Option<(&str, f64)>,
    ) -> Self {
        let mut lines = Vec::new();
        if let (Some(brand), Some((name, rate))) = (&text.brand, source) {
            lines = brand_lines(brand, (trigger_name, name), rate);
        } else if let Some((name, rate)) = source {
            if text.every_hit_kills {
                lines.push("Assuming every attack kills".to_owned());
            }
            let name = text.source_name.unwrap_or(name);
            let kind = if text.use_cast_rate {
                "cast rate"
            } else {
                "attack rate"
            };
            lines.push(format!("{} ^8({name} {kind})", f(rate, 2)));
        }
        Self { lines }
    }

    /// Inserts `line` as upstream's `t_insert(list, 2, line)`.
    fn insert_second(&mut self, line: String) {
        let index = self.lines.len().min(1);
        self.lines.insert(index, line);
    }

    /// Only the attacks with one of the two weapons trigger.
    pub(in crate::calc) fn dual_wield(&mut self) {
        self.insert_second("/ 2 ^8(due to dual wielding)".to_owned());
    }

    /// Unleash repeats the spell that triggers.
    pub(in crate::calc) fn unleash(&mut self, multiplier: f64) {
        self.lines.push(format!(
            "x {} ^8(multiplier from Unleash)",
            f(multiplier, 2)
        ));
    }

    /// Repeats of the skill that triggers do not trigger.
    pub(in crate::calc) fn repeats(&mut self, repeats: f64) {
        if repeats > 1.0 {
            self.lines.push(format!(
                "/{} ^8(repeated attacks/casts do not count)",
                d(repeats)
            ));
        }
    }

    /// A warcry exerts the attacks that trigger: `rate` and `duration` give the exerted attacks,
    /// up to `exerts`, which happen every cast time and cooldown.
    pub(in crate::calc) fn warcry(
        &mut self,
        (rate, duration, exerts): (f64, f64, f64),
        (hits, cast_time, cooldown): (f64, f64, f64),
    ) {
        self.lines.push(format!(
            "^8(min({} * {}, {}) = {} average number of exerted attacks capped by exerted count)",
            f(rate, 2),
            f(duration, 2),
            d(exerts),
            f(hits, 2)
        ));
        self.lines.push(format!(
            "= {} / ({} + {}) ^8(the calculated number of exerted attacks happens every \
             cooldown + duration)",
            f(hits, 2),
            f(cast_time, 2),
            f(cooldown, 2)
        ));
    }

    /// Manaforged Arrows triggers when the skill spends `threshold` mana: `own` is the mana cost
    /// of the triggered skill, and `cost` the one of the skill that triggers.
    pub(in crate::calc) fn mana_spent(&mut self, (own, multiplier): (f64, f64), cost: f64) {
        if cost <= 0.0 {
            self.lines.push("Source skill has no mana cost".to_owned());
            return;
        }
        let threshold = own * multiplier;
        let uses = threshold / cost;
        let first = self.lines.first().cloned().unwrap_or_default();
        self.lines = vec![
            format!("{} ^8(Mana cost of trigger source)", f(cost, 4)),
            String::new(),
            format!("{} ^8(Mana Cost of triggered)", f(own, 4)),
            format!("{} ^8(Manaforged threshold multiplier)", f(multiplier, 2)),
            format!("= {} ^8(Manaforged trigger threshold)", f(threshold, 4)),
            String::new(),
            format!("{} ^8(Manaforged trigger threshold)", f(threshold, 4)),
            format!("/ {} ^8(Mana cost of trigger source)", f(cost, 4)),
            format!("= {} ^8(Skill usages required)", f(uses, 2)),
            String::new(),
            first,
            format!(
                "/ ceil({}) ^8({} Skill usages required)",
                f(uses, 2),
                d(uses.ceil())
            ),
        ];
    }

    /// Doom Blast triggers when the hex expires, after `duration`, or when it replaces another
    /// one at `rate`.
    pub(in crate::calc) fn hex_expiration(&mut self, (name, rate): (&str, f64), duration: f64) {
        self.set_first(format!("1 / {} ^8(source curse duration)", f(duration, 2)));
        let expiration = 1.0 / duration;
        if expiration > rate {
            self.insert_second(format!(
                "max({}, {}) ^8(If a curse expires instantly curse expiration is equivalent to \
                 curse replacement)",
                f(expiration, 2),
                f(rate, 2)
            ));
            self.insert_second(format!("{} ^8({name} cast rate)", f(rate, 2)));
        }
    }

    /// Doom Blast triggers when the hex and Hexblast are cast one after the other.
    pub(in crate::calc) fn hexblast(&mut self, rate: f64, hexblast: f64) {
        self.set_first(format!(
            "1 / ({} + {}) ^8(sum of triggered curse and hexblast cast time)",
            f(1.0 / rate, 2),
            f(1.0 / hexblast, 2)
        ));
    }

    fn set_first(&mut self, line: String) {
        match self.lines.first_mut() {
            Some(first) => *first = line,
            None => self.lines.push(line),
        }
    }

    /// The curses that Vixen's Entrapment triggers, with its cooldown.
    pub(in crate::calc) fn vixen(&mut self, (cooldown, recovery): (f64, f64), rates: (f64, f64)) {
        let (effective, rate) = rates;
        self.lines.push(format!(
            "{} / {} = {} ^8(Vixen's trigger cooldown)",
            f(cooldown * recovery, 2),
            f(recovery, 2),
            f(cooldown, 2)
        ));
        self.lines.push(format!(
            "{} ^8(Simulated trigger rate of a curse socketed in Vixen's given ^7{} ^8CD and ^7{} \
             ^8source rate)",
            f(effective, 2),
            f(cooldown, 2),
            f(rate, 2)
        ));
    }

    /// The last line, unless the trigger shows the rate of the source as final.
    pub(in crate::calc) fn finish(mut self, text: &TriggerText, effective: f64) -> Vec<String> {
        if !text.final_source_rate {
            self.lines
                .push(format!("= {} ^8(Effective source rate)", f(effective, 2)));
        }
        self.lines
    }
}

/// The activation rate of Arcanist Brand.
fn brand_lines(
    brand: &BrandActivation,
    (trigger_name, brand_name): (&str, &str),
    rate: f64,
) -> Vec<String> {
    vec![
        format!(
            "{} ^8(base activation cooldown of {trigger_name})",
            f(brand.repeat_frequency, 2)
        ),
        format!("* {} ^8(more activation frequency)", f(brand.more, 2)),
        format!("* {} ^8(increased activation frequency)", f(brand.inc, 2)),
        format!("* {} ^8(attached Brands)", d(brand.attached)),
        format!("= {} ^8(activation rate of {brand_name})", f(rate, 2)),
    ]
}

#[cfg(test)]
mod tests {
    use super::{SourceRate, TriggerText};

    #[test]
    fn the_rate_of_the_source_changes_line_by_line() {
        let text = TriggerText::default();
        let mut rate = SourceRate::new(&text, "Cast On Critical Strike", Some(("Cyclone", 4.8)));
        rate.dual_wield();
        rate.repeats(2.0);
        assert_eq!(
            rate.finish(&text, 1.2),
            [
                "4.80 ^8(Cyclone attack rate)",
                "/ 2 ^8(due to dual wielding)",
                "/2 ^8(repeated attacks/casts do not count)",
                "= 1.20 ^8(Effective source rate)",
            ]
        );
    }

    #[test]
    fn a_trigger_without_a_source_shows_only_the_effective_rate() {
        let text = TriggerText::default();
        let rate = SourceRate::new(&text, "Tempest Shield", None);
        assert_eq!(
            rate.finish(&text, 0.98),
            ["= 0.98 ^8(Effective source rate)"]
        );
    }
}
