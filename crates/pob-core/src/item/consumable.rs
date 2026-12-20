//! The values of a flask, charm, or tincture that its effective stats read (`flaskData`,
//! `charmData`, and `tinctureData` of `Item.lua`), and the lines of the effective stats.

use pob_format::localize_number;

/// Lua `%d`: the whole part of `value`.
#[must_use]
pub fn whole(value: f64) -> String {
    // Adding zero turns `-0` into `0`.
    localize_number(&format!("{:.0}", value.trunc() + 0.0))
}

/// Lua `%+d`: the whole part of `value` with its sign.
#[must_use]
pub fn signed_whole(value: f64) -> String {
    let value = value.trunc();
    let sign = if value < 0.0 { "-" } else { "+" };
    format!("{sign}{}", whole(value.abs()))
}

/// Lua `%.<places>f`.
#[must_use]
pub fn fixed(value: f64, places: usize) -> String {
    localize_number(&format!("{value:.places$}"))
}

/// Life or mana that a flask recovers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlaskResource {
    /// Recovery with the quality and the modifiers of the flask (`lifeBase`, `manaBase`).
    pub base: f64,
    /// Whether the effect of the flask stays at full life or mana (`lifeEffectNotRemoved`).
    pub effect_not_removed: bool,
}

/// The values of a flask (`flaskData`).
#[derive(Debug, Clone, PartialEq)]
pub struct FlaskData {
    /// Life that the flask recovers. `None` for a flask that does not recover life.
    pub life: Option<FlaskResource>,
    /// Mana that the flask recovers. `None` for a flask that does not recover mana.
    pub mana: Option<FlaskResource>,
    /// Percent of the recovery that is instant.
    pub instant_perc: f64,
    /// Duration in seconds.
    pub duration: f64,
    /// Most charges.
    pub charges_max: f64,
    /// Charges of one use.
    pub charges_used: f64,
    /// Factor of the charges that the flask gains (`gainMod`).
    pub gain_mod: f64,
    /// Charges that the flask generates each second (`gainBase`, `PoE` 2).
    pub gain_base: f64,
    /// Increase of the charges that the flask gains (`gainInc`, `PoE` 2).
    pub gain_inc: f64,
    /// Increase of the effect of the flask.
    pub effect_inc: f64,
    /// Percent of the life that the flask recovers again over 10 seconds (`lifeAdditional`).
    pub life_additional: f64,
    /// Whether the flask is magic.
    pub is_magic: bool,
    /// Whether the base is `Iron Flask`.
    pub is_iron: bool,
}

/// The values of a tincture (`tinctureData`, `PoE` 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TinctureData {
    /// Seconds between two Mana Burn stacks.
    pub mana_burn: f64,
    /// Cooldown of the base in seconds.
    pub base_cooldown: f64,
    /// Increase of the cooldown recovery.
    pub cooldown_inc: f64,
    /// Increase of the effect of the tincture.
    pub effect_inc: f64,
    /// Quality in percent.
    pub quality: f64,
    /// Whether the tincture is magic.
    pub is_magic: bool,
}

/// The values of a charm (`charmData`, `PoE` 2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharmData {
    /// Duration in seconds.
    pub duration: f64,
    /// Increase of the effect of the charm.
    pub effect_inc: f64,
    /// Quality in percent.
    pub quality: f64,
    /// Whether the charm is magic.
    pub is_magic: bool,
}

/// The values of an item that is used: a flask, a tincture, or a charm.
#[derive(Debug, Clone, PartialEq)]
pub enum ConsumableData {
    /// A flask.
    Flask(FlaskData),
    /// A tincture.
    Tincture(TinctureData),
    /// A charm.
    Charm(CharmData),
}

/// A part of a stat line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatSpan {
    /// Text of the part.
    pub text: String,
    /// Whether the part is a value, which shows brighter than a label.
    pub value: bool,
}

/// A line of the effective stats, for example `Flask uptime: 100%`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatLine {
    /// The parts of the line in order.
    pub spans: Vec<StatSpan>,
}

impl StatLine {
    /// Reads upstream markup: `^8` starts a label and `^7` starts a value.
    #[must_use]
    pub fn markup(text: &str) -> Self {
        let mut spans = Vec::new();
        let mut value = false;
        let mut rest = text;
        loop {
            let next = rest.find("^7").into_iter().chain(rest.find("^8")).min();
            let (part, tail) = next.map_or((rest, None), |at| (&rest[..at], Some(&rest[at..])));
            if !part.is_empty() {
                spans.push(StatSpan {
                    text: part.to_owned(),
                    value,
                });
            }
            let Some(tail) = tail else { break };
            value = tail.starts_with("^7");
            rest = &tail[2..];
        }
        Self { spans }
    }

    /// The text of the line without colors.
    #[must_use]
    pub fn text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }
}

/// What the build makes of a flask, charm, or tincture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveStats {
    /// Heading, for example `Effective flask stats:`.
    pub heading: String,
    /// The lines.
    pub lines: Vec<StatLine>,
}

impl EffectiveStats {
    /// The heading and the lines without colors.
    #[must_use]
    pub fn texts(&self) -> Vec<String> {
        std::iter::once(self.heading.clone())
            .chain(self.lines.iter().map(StatLine::text))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{StatLine, StatSpan};

    #[test]
    fn markup_splits_labels_and_values() {
        let line = StatLine::markup("^8Flask uptime: ^7100%^8 average");
        let span = |text: &str, value| StatSpan {
            text: text.to_owned(),
            value,
        };
        assert_eq!(
            line.spans,
            [
                span("Flask uptime: ", false),
                span("100%", true),
                span(" average", false)
            ]
        );
        assert_eq!(line.text(), "Flask uptime: 100% average");
    }
}
