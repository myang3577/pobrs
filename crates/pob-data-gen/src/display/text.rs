//! Texts of the Calcs tab, such as `{0:output:Life} {color:LIFE}Life`.

use serde::Deserialize;

/// One part of a [`CalcText`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextPart {
    /// Fixed text.
    Text(String),
    /// The text after it has this color.
    Color(String),
    /// An output. Without decimal places, it shows as it is.
    Output {
        /// Output name, such as `Life` or `MainHand.Speed`.
        name: String,
        /// Decimal places of a number.
        places: Option<usize>,
    },
    /// The total of the modifiers of some entries of the cell.
    Mods {
        /// Decimal places.
        places: usize,
        /// Zero-based entries. Factors multiply, and other values add.
        entries: Vec<usize>,
    },
}

/// A text with outputs and modifier totals in it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct CalcText(pub Vec<TextPart>);

impl TryFrom<String> for CalcText {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let mut parts = Vec::new();
        let mut rest = text.as_str();
        while let Some((before, after)) = rest.split_once('{') {
            let (field, after) = after
                .split_once('}')
                .ok_or_else(|| format!("open field in {text:?}"))?;
            push_text(&mut parts, before);
            parts.push(parse_field(field).ok_or_else(|| format!("unknown field in {text:?}"))?);
            rest = after;
        }
        push_text(&mut parts, rest);
        Ok(Self(parts))
    }
}

fn push_text(parts: &mut Vec<TextPart>, text: &str) {
    if !text.is_empty() {
        parts.push(TextPart::Text(text.to_owned()));
    }
}

fn parse_field(field: &str) -> Option<TextPart> {
    let (kind, rest) = field.split_once(':')?;
    if kind == "color" {
        return Some(TextPart::Color(rest.to_owned()));
    }
    if kind == "output" {
        return Some(TextPart::Output {
            name: rest.to_owned(),
            places: None,
        });
    }
    let places = kind.parse().ok()?;
    match rest.split_once(':')? {
        ("output", name) => Some(TextPart::Output {
            name: name.to_owned(),
            places: Some(places),
        }),
        ("mod", entries) => {
            let entries: Option<_> = entries
                .split(',')
                .map(|entry| entry.parse::<usize>().ok()?.checked_sub(1))
                .collect();
            Some(TextPart::Mods {
                places,
                entries: entries?,
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fields_and_text() -> Result<(), String> {
        let text = CalcText::try_from("{color:FIRE}+{0:output:MainHand.X}%{1:mod:1,2}".to_owned())?;
        assert_eq!(
            text.0,
            [
                TextPart::Color("FIRE".to_owned()),
                TextPart::Text("+".to_owned()),
                TextPart::Output {
                    name: "MainHand.X".to_owned(),
                    places: Some(0),
                },
                TextPart::Text("%".to_owned()),
                TextPart::Mods {
                    places: 1,
                    entries: vec![0, 1],
                },
            ]
        );
        Ok(())
    }

    #[test]
    fn rejects_an_unknown_field() {
        assert!(CalcText::try_from("{x}".to_owned()).is_err());
        assert!(CalcText::try_from("{0:output:Life".to_owned()).is_err());
        assert!(CalcText::try_from("{0:mod:0}".to_owned()).is_err());
    }
}
