//! The rarity line and the name lines of item text.

use super::{ItemArtRarity, ItemRarity, ResolvedBase};

/// A line of the item text and its index in the text.
#[derive(Debug, Clone)]
pub(super) struct BodyLine {
    pub(super) index: usize,
    pub(super) text: String,
}

/// The rarity line and the name lines of item text, and the rest of the text.
#[derive(Debug, Clone)]
pub(super) struct Header {
    pub(super) art_rarity: ItemArtRarity,
    pub(super) name: String,
    pub(super) base_type: Option<String>,
    /// The lines after the name and base lines.
    pub(super) body: Vec<BodyLine>,
}

fn parse_art_rarity(line: &str) -> Option<ItemArtRarity> {
    let rest = line.strip_prefix("Rarity:")?.trim_start();
    let word: String = rest
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
        .collect();
    if word.is_empty() {
        return None;
    }
    Some(match word.to_ascii_uppercase().as_str() {
        "RELIC" | "FOIL" => ItemArtRarity::Foil,
        "GEM" => ItemArtRarity::Gem,
        "UNIQUE" => ItemArtRarity::Unique,
        "RARE" => ItemArtRarity::Rare,
        "MAGIC" => ItemArtRarity::Magic,
        _ => ItemArtRarity::Normal,
    })
}

impl Header {
    /// Splits the rarity line and the name lines from the rest of the text.
    pub(super) fn parse(raw: &str) -> Self {
        let lines: Vec<&str> = raw
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line))
            .collect();
        let rarity_line = lines
            .iter()
            .enumerate()
            .find_map(|(index, line)| parse_art_rarity(line).map(|rarity| (index, rarity)));
        let (start, art_rarity) = rarity_line
            .map_or((0, ItemArtRarity::Normal), |(index, rarity)| {
                (index + 1, rarity)
            });
        let name_count = match art_rarity.rarity() {
            ItemRarity::Magic | ItemRarity::Normal => 1,
            ItemRarity::Rare | ItemRarity::Unique => 2,
        };
        let after = lines.get(start..).unwrap_or_default();
        let mut names = after.iter().take(name_count).map(|line| line.trim());
        let name = names.next().unwrap_or_default().to_owned();
        let base_type = names
            .next()
            .filter(|line| !line.is_empty())
            .map(str::to_owned);
        let body = after
            .iter()
            .enumerate()
            .skip(name_count)
            .map(|(at, text)| BodyLine {
                index: start + at,
                text: text.trim().to_owned(),
            })
            .collect();
        Self {
            art_rarity,
            name,
            base_type,
            body,
        }
    }

    /// Applies the resolved base of an item whose variants have different bases. A text without
    /// the base lines is the text of another item, so it keeps its own base.
    pub(super) fn with_variant_base(mut self, base: Option<ResolvedBase<'_>>) -> Self {
        let Some(base) = base else {
            return self;
        };
        let has = |line: &String| self.body.iter().any(|body| body.text == *line);
        if base.base_lines.is_empty() || !base.base_lines.iter().all(has) {
            return self;
        }
        self.base_type = Some(base.base_name.to_owned());
        self.body
            .retain(|line| !base.base_lines.contains(&line.text));
        self
    }
}
