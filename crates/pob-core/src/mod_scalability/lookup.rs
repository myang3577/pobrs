//! Lines whose value the game shows as a name, such as `Legacy of (1-14)`
//! (`itemLib.getLookupOptions`).

use std::collections::BTreeMap;

use super::{ModScalability, range_at, rewrite};

/// The names of the values of a stat format, by format (`data.statLookups`).
pub type StatLookups = BTreeMap<String, BTreeMap<i32, String>>;

/// A line that a modifier line can roll as when the game shows its value as a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupOption {
    /// The value of the line.
    pub index: i32,
    /// The line with the name in place of the value, such as `Legacy of Amethyst`.
    pub line: String,
}

/// Length of `%d+` at the start of `text`.
fn integer_len(text: &str) -> Option<usize> {
    let length = text.bytes().take_while(u8::is_ascii_digit).count();
    (length > 0).then_some(length)
}

/// The bounds of the first `(min-max)` of `line` with whole numbers, or else its first number.
fn value_bounds(line: &str) -> Option<(i32, i32)> {
    let range = line.match_indices('(').find_map(|(at, _)| {
        let body = &line[at + 1..];
        let min = integer_len(body)?;
        let rest = body[min..].strip_prefix('-')?;
        let max = integer_len(rest)?;
        rest[max..]
            .starts_with(')')
            .then(|| (&body[..min], &rest[..max]))
    });
    if let Some((min, max)) = range {
        return Some((min.parse().ok()?, max.parse().ok()?));
    }
    let start = line.find(|c: char| c.is_ascii_digit())?;
    let value = line[start..start + integer_len(&line[start..])?]
        .parse()
        .ok()?;
    Some((value, value))
}

impl ModScalability {
    /// The lines that `line` can roll as when the game shows its only value as a name, one for
    /// each value of its range that `lookups` names. `None` when the game shows the value as a
    /// number.
    #[must_use]
    pub fn lookup_options(&self, line: &str, lookups: &StatLookups) -> Option<Vec<LookupOption>> {
        let ranges = rewrite(line, |rest| match range_at(rest)? {
            (None, _, _, length) => Some((length, "#".to_owned())),
            (Some(_), ..) => None,
        });
        let key = rewrite(&ranges, |rest| Some((integer_len(rest)?, "#".to_owned())));
        if key.matches('#').count() != 1 {
            return None;
        }
        let format = self.lines.get(&key)?.first()?.formats.first()?;
        let names = lookups.get(format)?;
        let (min, max) = value_bounds(line)?;
        Some(
            (min..=max)
                .filter_map(|index| {
                    let name = names.get(&index)?;
                    Some(LookupOption {
                        index,
                        line: key.replace('#', name),
                    })
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{LookupOption, ModScalability, StatLookups};

    #[test]
    fn a_value_shown_as_a_name_has_one_line_for_each_name_of_its_range() -> serde_json::Result<()> {
        let table: ModScalability = serde_json::from_value(json!({
            "Legacy of #": [{"scalable": false, "formats": ["mages_legacy_index"]}],
            "# to maximum Life": [{"scalable": true, "formats": []}],
        }))?;
        let lookups: StatLookups = serde_json::from_value(json!({
            "mages_legacy_index": {"1": "Amethyst", "2": "Basalt", "4": "Diamond"},
        }))?;
        let option = |index, line: &str| LookupOption {
            index,
            line: line.to_owned(),
        };
        assert_eq!(
            table.lookup_options("Legacy of (1-3)", &lookups),
            Some(vec![
                option(1, "Legacy of Amethyst"),
                option(2, "Legacy of Basalt")
            ])
        );
        assert_eq!(
            table.lookup_options("Legacy of 4", &lookups),
            Some(vec![option(4, "Legacy of Diamond")])
        );
        assert_eq!(
            table.lookup_options("+(10-20) to maximum Life", &lookups),
            None
        );
        Ok(())
    }
}
