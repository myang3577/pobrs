//! The client lines that link to keywords.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use pob_core::keywords::{fill_placeholders, line_key};

use super::cleanup::{clean_description, has_bracket_link};

/// Collects the lines of English client text that link to an exported keyword.
pub(super) struct LineCollector<'a> {
    exported_ids: &'a BTreeSet<String>,
    /// How often the client has each linked form of a line, by the key of the line.
    lines: BTreeMap<String, BTreeMap<String, usize>>,
}

impl<'a> LineCollector<'a> {
    pub(super) const fn new(exported_ids: &'a BTreeSet<String>) -> Self {
        Self {
            exported_ids,
            lines: BTreeMap::new(),
        }
    }

    /// Records the lines of `text` that have a link to an exported keyword.
    pub(super) fn record(&mut self, text: &str) {
        let cleaned = clean_description(text, self.exported_ids);
        for line in cleaned.split('\n').map(str::trim) {
            if !has_bracket_link(line) {
                continue;
            }
            let line = fill_placeholders(line).into_owned();
            let key = line_key(&line);
            // A line that is only a value would link every number.
            if !key.contains(char::is_alphabetic) {
                continue;
            }
            *self.lines.entry(key).or_default().entry(line).or_default() += 1;
        }
    }

    /// The linked form of each line, sorted. Some lines have different links in different files of
    /// the client: the most frequent form wins, then the first in the alphabet.
    pub(super) fn build(self) -> Vec<String> {
        let mut lines: Vec<String> = self
            .lines
            .into_values()
            .filter_map(|forms| {
                forms
                    .into_iter()
                    .max_by_key(|(form, count)| (*count, Reverse(form.clone())))
                    .map(|(form, _)| form)
            })
            .collect();
        lines.sort_unstable();
        lines
    }
}
