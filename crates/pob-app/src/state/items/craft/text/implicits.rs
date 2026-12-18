//! Implicit-section and corruption line editing helpers on [`CraftText`].

use std::ops::Range;

use super::CraftText;

impl CraftText {
    /// Replaces the text of the line whose original zero-based index is `original`.
    pub(in super::super) fn replace_original_line(
        &mut self,
        original: usize,
        text: String,
    ) -> bool {
        let Some(index) = self.index_of_original(original) else {
            return false;
        };
        self.lines[index].text = text;
        true
    }

    /// Ensures the item has a `Corrupted` line, keeping `Twice Corrupted` if already present.
    pub(in super::super) fn ensure_corrupted(&mut self) {
        if self.properties.corrupted {
            return;
        }
        self.set_properties(
            |line| matches!(line, "Twice Corrupted" | "Corrupted"),
            ["Corrupted".to_owned()],
        );
        self.properties.corrupted = true;
    }

    /// Position of the first implicit line, or where a new implicit line should be inserted.
    pub(in super::super) fn first_implicit_position(&self) -> usize {
        self.sources
            .iter()
            .filter(|source| source.implicit())
            .filter_map(|source| self.index_of_original(source.lines.start))
            .min()
            .map_or_else(
                || self.mod_position(true),
                |pos| self.before_advanced_header(pos),
            )
    }

    /// Inserts implicit modifier `lines` starting at `position`.
    pub(in super::super) fn insert_implicit_lines_at(
        &mut self,
        position: usize,
        lines: impl IntoIterator<Item = String>,
    ) {
        for (offset, text) in lines.into_iter().enumerate() {
            self.insert_mod_at(position + offset, text, true);
        }
    }

    /// Current text position and raw text of each line counted by `Implicits:`.
    pub(in super::super) fn implicit_entries(&self) -> Vec<(usize, Range<usize>, String)> {
        let mut entries: Vec<_> = self
            .sources
            .iter()
            .filter(|source| source.implicit())
            .filter_map(|source| {
                let index = self.index_of_original(source.lines.start)?;
                Some((index, source.lines.clone(), self.text_at(index).to_owned()))
            })
            .collect();
        entries.sort_by_key(|(index, _, _)| *index);
        entries
    }
}
