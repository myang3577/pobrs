//! Modifier lines that change the magnitude of other modifiers of the item, such as "50% increased
//! Suffix Modifier magnitudes".

/// Which lines a magnitude line scales.
#[derive(Debug, Clone, PartialEq)]
pub struct Magnitude {
    /// Tags that a line needs, all of them.
    tags: Vec<String>,
    /// Tags of which a line needs at least one.
    any_tags: Vec<&'static str>,
    /// Change of the value scalar, in percent.
    quality: f64,
    /// Multiplier of the value scalar ("are doubled").
    multiplier: Option<f64>,
    /// `implicit`, `explicit`, or `enchant`. Absent for all three.
    mod_type: Option<String>,
}

const MAGNITUDES: &str = " modifier magnitudes";

/// Maps tag words that differ from the mod tag names.
fn tag_word(word: &str) -> &str {
    match word {
        "defence" => "defences",
        "enchantment" => "enchant",
        other => other,
    }
}

/// `(%d+)%% (increased|reduced) ?([%a%s]*) modifier magnitudes` and
/// `(%d+)%% (increased|reduced) effect of (suffix|prefix)es`.
fn percent_pattern(line: &str) -> Option<(f64, String)> {
    let mut rest = line;
    while let Some(percent) = rest.find('%') {
        let digits_start = rest[..percent]
            .rfind(|c: char| !c.is_ascii_digit())
            .map_or(0, |i| i + 1);
        let amount = rest[digits_start..percent].parse::<f64>().ok();
        let after = &rest[percent + 1..];
        rest = after;
        let Some(amount) = amount else {
            continue;
        };
        let Some((sign, tail)) =
            [("increased", 1.0), ("reduced", -1.0)]
                .iter()
                .find_map(|(word, sign)| {
                    after
                        .strip_prefix(' ')
                        .and_then(|t| t.strip_prefix(word))
                        .map(|t| (*sign, t))
                })
        else {
            continue;
        };
        if let Some(tags) = tail.trim_start().strip_prefix("effect of ") {
            if let Some(kind) = ["suffix", "prefix"]
                .into_iter()
                .find(|kind| tags.starts_with(&format!("{kind}es")))
            {
                return Some((sign * amount, kind.to_owned()));
            }
        } else if let Some(end) = tail.find(MAGNITUDES) {
            let tags = tail[..end].trim_start();
            if tags.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
                return Some((sign * amount, tags.to_owned()));
            }
        }
    }
    None
}

/// `([%a%s]*) modifier magnitudes are doubled`: the tag words before the phrase.
fn doubled_pattern(line: &str) -> Option<String> {
    let end = line.find(&format!("{MAGNITUDES} are doubled"))?;
    let before = &line[..end];
    let start = before
        .rfind(|c: char| !(c.is_ascii_alphabetic() || c.is_ascii_whitespace()))
        .map_or(0, |i| i + 1);
    Some(before[start..].to_owned())
}

impl Magnitude {
    /// Reads a resolved modifier line. Returns `None` when the line does not change magnitudes.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let lower = text.to_lowercase();
        let (quality, tags, multiplier) = if let Some((quality, tags)) = percent_pattern(&lower) {
            (quality, tags, None)
        } else {
            (100.0, doubled_pattern(&lower)?, Some(2.0))
        };
        if tags.trim() == "explicit physical and chaos damage" {
            return Some(Self {
                tags: vec!["damage".to_owned()],
                any_tags: vec!["physical", "chaos"],
                quality,
                multiplier: None,
                mod_type: Some("explicit".to_owned()),
            });
        }
        let mut magnitude = Self {
            tags: Vec::new(),
            any_tags: Vec::new(),
            quality,
            multiplier,
            mod_type: None,
        };
        for word in tags.split_whitespace().map(tag_word) {
            if matches!(word, "implicit" | "explicit" | "enchant") {
                magnitude.mod_type = Some(word.to_owned());
            } else {
                magnitude.tags.push(word.to_owned());
            }
        }
        Some(magnitude)
    }

    /// Returns true when the magnitude applies to a line of `kind` (`implicit`, `explicit`, or
    /// `enchant`) with the tags that `has` accepts.
    #[must_use]
    pub fn applies(&self, kind: &str, has: impl Fn(&str) -> bool) -> bool {
        self.mod_type.as_deref().is_none_or(|t| t == kind)
            && self.tags.iter().all(|tag| has(tag))
            && (self.any_tags.is_empty() || self.any_tags.iter().any(|tag| has(tag)))
    }

    /// The value scalar of a line after the magnitude.
    #[must_use]
    pub fn scale(&self, scalar: f64) -> f64 {
        match self.multiplier {
            Some(multiplier) => scalar * multiplier,
            None => scalar + self.quality / 100.0,
        }
    }
}
