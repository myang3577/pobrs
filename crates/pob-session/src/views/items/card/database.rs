//! The lines that the card of a database item adds: its variant, league, availability, source, and
//! upgrades (`ItemsTab.lua:4430-4470`).

/// The color of a part of a card text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardColor {
    /// A variant or a version (`^xFFFF30`).
    Variant,
    /// The league of a league-only item (`^xFF5555`).
    League,
    /// A warning (`colorCodes.NEGATIVE`).
    Negative,
    /// Where the item comes from (`colorCodes.SOURCE`).
    Source,
    /// The name of a unique item in a source (`colorCodes.UNIQUE`).
    Unique,
    /// The name of a normal item in a source (`colorCodes.NORMAL`).
    Normal,
    /// The name of a currency item in a source (`colorCodes.CURRENCY`).
    Currency,
    /// The name of a prophecy in a source (`colorCodes.PROPHECY`).
    Prophecy,
}

/// A part of a card text in one color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSpan {
    /// The text.
    pub text: String,
    /// The color.
    pub color: CardColor,
}

/// A line of a card in parts of different colors.
pub type CardText = Vec<CardSpan>;

fn span(text: &str, color: CardColor) -> CardSpan {
    CardSpan {
        text: text.to_owned(),
        color,
    }
}

/// The text of a source or an upgrade, with the names in `unique{...}` style tags in their colors
/// (`ItemsTabClass:FormatItemSource`).
fn source_text(text: &str) -> CardText {
    const TAGS: [(&str, CardColor); 4] = [
        ("unique{", CardColor::Unique),
        ("normal{", CardColor::Normal),
        ("currency{", CardColor::Currency),
        ("prophecy{", CardColor::Prophecy),
    ];
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((at, tag, color)) = TAGS
        .iter()
        .filter_map(|(tag, color)| rest.find(tag).map(|at| (at, *tag, *color)))
        .min_by_key(|(at, _, _)| *at)
    {
        let Some(close) = rest[at..].find('}') else {
            break;
        };
        if at > 0 {
            out.push(span(&rest[..at], CardColor::Source));
        }
        out.push(span(&rest[at + tag.len()..at + close], color));
        rest = &rest[at + close + 1..];
    }
    if !rest.is_empty() {
        out.push(span(rest, CardColor::Source));
    }
    out
}

/// What item text says about a database item.
#[derive(Debug, Clone, Default)]
pub(super) struct DatabaseInfo {
    league: Option<String>,
    unreleased: bool,
    source: Option<String>,
    upgrades: Vec<String>,
}

impl DatabaseInfo {
    /// Reads a `Key: value` line. Returns false when the line is not about the database.
    pub(super) fn add_spec(&mut self, key: &str, value: &str) -> bool {
        let value = value.trim();
        match key {
            "League" => self.league = Some(value.to_owned()),
            "Unreleased" => self.unreleased = value == "true",
            "Source" => self.source = Some(value.to_owned()),
            "Upgrade" => self.upgrades.push(value.to_owned()),
            _ => return false,
        }
        true
    }

    /// The lines of the card, after the `variants` lines.
    pub(super) fn lines(&self, variants: Vec<String>) -> Vec<CardText> {
        let variants = variants
            .into_iter()
            .map(|line| vec![span(&line, CardColor::Variant)]);
        let league = self
            .league
            .iter()
            .map(|league| vec![span(&format!("Exclusive to: {league}"), CardColor::League)]);
        let unreleased = self
            .unreleased
            .then(|| vec![span("Not yet available", CardColor::Negative)]);
        let source = self.source.iter().map(|source| {
            let mut text = vec![span("Source: ", CardColor::Source)];
            text.extend(source_text(source));
            text
        });
        let upgrades = self.upgrades.iter().map(|upgrade| source_text(upgrade));
        variants
            .chain(league)
            .chain(unreleased)
            .chain(source)
            .chain(upgrades)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{CardColor, DatabaseInfo, source_text, span};

    #[test]
    fn a_source_colors_the_names_of_its_items() {
        assert_eq!(
            source_text("Upgrades to unique{Soul Ripper} via currency{Vial of the Ghost}"),
            [
                span("Upgrades to ", CardColor::Source),
                span("Soul Ripper", CardColor::Unique),
                span(" via ", CardColor::Source),
                span("Vial of the Ghost", CardColor::Currency),
            ]
        );
        assert_eq!(
            source_text("Drops in Heist"),
            [span("Drops in Heist", CardColor::Source)]
        );
    }

    #[test]
    fn database_lines_follow_upstream_order() {
        let mut info = DatabaseInfo::default();
        for (key, value) in [
            ("Upgrade", "Upgrades to unique{X}"),
            ("Source", "Drops from unique{Atziri}"),
            ("Unreleased", "true"),
            ("League", "Heist"),
        ] {
            assert!(info.add_spec(key, value));
        }
        let lines: Vec<String> = info
            .lines(vec!["Variant: Pre 3.0.0 (2 variants)".to_owned()])
            .iter()
            .map(|line| line.iter().map(|part| part.text.as_str()).collect())
            .collect();
        assert_eq!(
            lines,
            [
                "Variant: Pre 3.0.0 (2 variants)",
                "Exclusive to: Heist",
                "Not yet available",
                "Source: Drops from Atziri",
                "Upgrades to X",
            ]
        );
    }
}
