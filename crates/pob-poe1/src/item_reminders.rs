//! The reminder texts of item modifier lines. The game shows them below a line while Alt is held.
//!
//! An item line keeps only its text, so a line finds its stat description variant by its template:
//! the line and the templates of the item scope with each number written as `#`. A template that
//! more than one list of reminder IDs uses shows no reminder, because the line does not tell which
//! variant made it.

#[cfg(test)]
mod tests;

use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use pob_core::item::card::CardLine;
use pob_core::item::card_note::CardNote;
use pob_data_gen::stat_descriptions::{StatDescriptionVariant, StatDescriptions, StatReminder};

/// The stat description scope of item modifiers.
const ITEM_SCOPE: &str = "stat_descriptions";

/// The reminders of each item line template.
#[derive(Debug, Default)]
pub(crate) struct ItemReminders {
    /// The reminders of a template with `#` numbers: those of the standard rules, then those of
    /// Ruthless.
    by_template: HashMap<Box<str>, [Box<[StatReminder]>; 2]>,
}

impl ItemReminders {
    /// The reminders of the item scope of `descriptions`.
    pub(crate) fn new(descriptions: &StatDescriptions) -> Self {
        // The reminder IDs of each template, with a variant that has them. `None` marks a template
        // of variants with different reminder IDs.
        let mut templates: HashMap<String, Option<(&[String], &StatDescriptionVariant)>> =
            HashMap::new();
        let scope = descriptions.scopes.get(ITEM_SCOPE);
        let all = scope
            .into_iter()
            .flat_map(|scope| &scope.descriptions)
            .flat_map(|description| &description.variants);
        for variant in all {
            let lines: Vec<&str> = variant.text.lines().collect();
            for (index, line) in lines.iter().enumerate() {
                // The reminders of a variant show below its last line.
                let ids: &[String] = if index + 1 == lines.len() {
                    &variant.reminder_ids
                } else {
                    &[]
                };
                match templates.entry(normalized(line, true)) {
                    Entry::Vacant(entry) => {
                        entry.insert(Some((ids, variant)));
                    }
                    Entry::Occupied(mut entry) => {
                        if entry.get().is_some_and(|(known, _)| known != ids) {
                            entry.insert(None);
                        }
                    }
                }
            }
        }
        let by_template = templates
            .into_iter()
            .filter_map(|(template, found)| {
                let (_, variant) = found.filter(|(ids, _)| !ids.is_empty())?;
                let shown = |ruthless| {
                    descriptions
                        .reminders(variant, ruthless)
                        .map(|(id, text)| StatReminder {
                            id: id.to_owned(),
                            text: text.to_owned(),
                        })
                        .collect()
                };
                Some((template.into_boxed_str(), [shown(false), shown(true)]))
            })
            .collect();
        Self { by_template }
    }

    /// The reminders of the item line `text`, with the texts of Ruthless when `ruthless`.
    fn of_line(&self, text: &str, ruthless: bool) -> &[StatReminder] {
        self.by_template
            .get(normalized(text, false).as_str())
            .map_or(&[], |reminders| &reminders[usize::from(ruthless)])
    }

    /// The reminders of each line of a card, once per reminder ID.
    pub(crate) fn texts(&self, ruthless: bool) -> impl FnMut(&str) -> Vec<String> + '_ {
        let mut seen = HashSet::new();
        move |text| {
            self.of_line(text, ruthless)
                .iter()
                .filter(|reminder| seen.insert(reminder.id.as_str()))
                .map(|reminder| reminder.text.clone())
                .collect()
        }
    }

    /// Sets the reminder note of each line of `lines` that has reminders. A card shows each
    /// reminder once, below the first line that has it. A line with another note keeps it.
    pub(crate) fn set_notes(&self, lines: &mut [CardLine], ruthless: bool) {
        let mut reminders = self.texts(ruthless);
        for line in lines {
            let texts = reminders(&line.text);
            if !texts.is_empty() && line.note.is_none() {
                line.note = Some(CardNote::Reminders(texts));
            }
        }
    }
}

/// `text` without its outer spaces and with each number written as `#`: a signed or decimal
/// number, a range such as `(10-20)` or `10-20`, and in a `template` a placeholder such as `{0}` or
/// `{0:+d}`.
fn normalized(text: &str, template: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text.trim();
    while let Some(next) = rest.chars().next() {
        let len = if let Some(len) = number_len(rest, template) {
            out.push('#');
            len
        } else {
            out.push(next);
            next.len_utf8()
        };
        rest = &rest[len..];
    }
    out
}

/// The length of the number at the start of `text`: a value, or a range of two values.
fn number_len(text: &str, template: bool) -> Option<usize> {
    let first = value_len(text, template)?;
    let range = text[first..]
        .strip_prefix('-')
        .and_then(|rest| value_len(rest, template))
        .map_or(0, |len| len + 1);
    Some(first + range)
}

/// The length of the signed value at the start of `text`: digits with an optional fraction, a
/// range in parentheses, or a placeholder of a `template`.
fn value_len(text: &str, template: bool) -> Option<usize> {
    let sign = usize::from(text.starts_with(['+', '-']));
    let body = &text[sign..];
    let len = if body.starts_with(|c: char| c.is_ascii_digit()) {
        let digits = |text: &str| {
            text.find(|c: char| !c.is_ascii_digit())
                .unwrap_or(text.len())
        };
        let whole = digits(body);
        let fraction = body[whole..]
            .strip_prefix('.')
            .map(digits)
            .filter(|len| *len > 0)
            .map_or(0, |len| len + 1);
        whole + fraction
    } else if let Some(inner) = body.strip_prefix('(') {
        let len = number_len(inner, template)?;
        inner[len..].starts_with(')').then_some(len + 2)?
    } else if template && body.starts_with('{') {
        placeholder_len(body)?
    } else {
        return None;
    };
    Some(sign + len)
}

/// The length of the placeholder at the start of `text`: `{`, an optional stat index, an optional
/// `:` format, and `}`.
fn placeholder_len(text: &str) -> Option<usize> {
    let end = text.find('}')?;
    let inner = &text[1..end];
    let index = inner.split_once(':').map_or(inner, |(index, _)| index);
    index.chars().all(|c| c.is_ascii_digit()).then_some(end + 1)
}
