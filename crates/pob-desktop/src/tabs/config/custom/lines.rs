//! Whether the mod parser of the game reads each custom modifier line. Upstream colours a line
//! that it reads blue and a line that it does not read red.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use gpui::{Hsla, rgb};
use pob_core::Game;

/// Colour of a line that the mod parser reads (`--stat-mana`).
fn supported() -> Hsla {
    rgb(0x78_a8_ff).into()
}

/// The parse results of the lines of one game, and the lines that wait for a result.
#[derive(Default)]
pub(super) struct LineSupport {
    game: Option<Game>,
    known: HashMap<String, bool>,
    pending: HashSet<String>,
}

impl LineSupport {
    /// The lines of `texts` that `game` has no result for and that no check waits for. They are
    /// marked as waiting. A new game forgets the results of the old one.
    pub(super) fn missing<'a>(
        &mut self,
        game: Game,
        texts: impl IntoIterator<Item = &'a str>,
    ) -> Vec<String> {
        if self.game != Some(game) {
            *self = Self {
                game: Some(game),
                ..Self::default()
            };
        }
        let mut missing = Vec::new();
        for line in texts.into_iter().flat_map(str::lines) {
            if !line.trim().is_empty()
                && !self.known.contains_key(line)
                && self.pending.insert(line.to_owned())
            {
                missing.push(line.to_owned());
            }
        }
        missing
    }

    /// Keeps the results of a check of `lines` for `game`.
    pub(super) fn store(&mut self, game: Game, lines: Vec<String>, results: &[bool]) {
        if self.game != Some(game) {
            return;
        }
        for (line, supported) in lines.into_iter().zip(results) {
            self.pending.remove(&line);
            self.known.insert(line, *supported);
        }
    }

    /// The colour of each line of `text` that has a result, by byte range.
    pub(super) fn spans(&self, text: &str, unsupported: Hsla) -> Vec<(Range<usize>, Hsla)> {
        let mut spans = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let end = start + line.len();
            if let Some(known) = self.known.get(line).filter(|_| !line.trim().is_empty()) {
                let color = if *known { supported() } else { unsupported };
                spans.push((start..end, color));
            }
            start = end + 1;
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use gpui::rgb;
    use pob_core::Game;

    use super::LineSupport;

    #[test]
    fn checks_each_new_line_once_and_colours_the_known_lines() {
        let red = rgb(0xff_00_00).into();
        let mut support = LineSupport::default();
        let text = "+10 to Strength\n\nnonsense\n+10 to Strength";
        assert_eq!(
            support.missing(Game::Poe1, [text]),
            ["+10 to Strength", "nonsense"]
        );
        assert_eq!(support.missing(Game::Poe1, [text]), Vec::<String>::new());
        assert_eq!(support.spans(text, red), []);
        support.store(
            Game::Poe1,
            vec!["+10 to Strength".to_owned(), "nonsense".to_owned()],
            &[true, false],
        );
        let spans = support.spans(text, red);
        let ranges: Vec<_> = spans.iter().map(|(range, _)| range.clone()).collect();
        assert_eq!(ranges, [0..15, 17..25, 26..41]);
        assert_eq!(spans[1].1, red);
        assert_eq!(support.missing(Game::Poe2, [text]).len(), 2);
    }
}
