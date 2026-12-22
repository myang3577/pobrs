//! Parses `.csd` stat description files from game bundles (`Data/StatDescriptions/*.csd` for
//! `PoE` 2, `Metadata/StatDescriptions/*.csd` for `PoE` 1), matching upstream
//! `Export/statdesc.lua`.

use std::collections::HashMap;

use pob_core::Game;
use pob_game_files::GameFiles;

use super::csd_line;
use crate::extract::tables::decode_utf16_le;

/// Limit matching one stat's minimum value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::extract) enum Limit {
    Not(i32),
    Range(Option<i32>, Option<i32>),
}

impl Limit {
    pub(in crate::extract) const fn matches(self, value: f64) -> bool {
        match self {
            Self::Not(forbidden) => (value - forbidden as f64).abs() > f64::EPSILON,
            Self::Range(min, max) => {
                let above_min = match min {
                    Some(lo) => value >= lo as f64,
                    None => true,
                };
                let below_max = match max {
                    Some(hi) => value <= hi as f64,
                    None => true,
                };
                above_min && below_max
            }
        }
    }
}

/// One transform directive on a stat description line (for example `negate 1`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::extract) struct SpecialOp {
    pub(in crate::extract) key: String,
    pub(in crate::extract) stat_index: Option<usize>,
}

/// One wording variant inside a stat descriptor.
#[derive(Debug, Clone)]
pub(in crate::extract) struct Variant {
    pub(in crate::extract) limits: Vec<Limit>,
    pub(in crate::extract) text: String,
    pub(in crate::extract) ops: Vec<SpecialOp>,
    /// Whether the variant describes gem quality only (`gem_quality`).
    pub(in crate::extract) gem_quality: bool,
    /// The `ReminderText` IDs of the `reminderstring` directives, in file order.
    pub(in crate::extract) reminder_ids: Vec<String>,
}

/// A parsed stat descriptor block (`description` ...).
#[derive(Debug, Clone)]
pub(in crate::extract) struct Descriptor {
    pub(in crate::extract) order: u32,
    pub(in crate::extract) stats: Vec<String>,
    pub(in crate::extract) variants: Vec<Variant>,
}

/// Loaded stat descriptions indexed by stat ID.
pub(crate) struct StatDescriptorTable {
    pub(in crate::extract) game: Game,
    pub(in crate::extract) descriptors: Vec<Descriptor>,
    pub(in crate::extract) by_stat: HashMap<String, usize>,
}

struct ParseCursor {
    next_order: u32,
    current: Option<usize>,
    has_stats: bool,
    in_default_lang: bool,
}

impl StatDescriptorTable {
    /// Loads the `.csd` file and its `include` chain for `game`.
    pub(in crate::extract) fn load(files: &GameFiles, game: Game) -> Result<Self, String> {
        let entry_path = match game {
            Game::Poe1 => "Metadata/StatDescriptions/tincture_stat_descriptions.csd",
            Game::Poe2 => "Data/StatDescriptions/stat_descriptions.csd",
        };
        Self::load_files(files, game, &[entry_path])
    }

    pub(crate) fn load_files(
        files: &GameFiles,
        game: Game,
        paths: &[&str],
    ) -> Result<Self, String> {
        let mut table = Self {
            game,
            descriptors: Vec::new(),
            by_stat: HashMap::new(),
        };
        for path in paths {
            table.parse_file(files, path, &mut 1)?;
        }
        Ok(table)
    }

    fn parse_file(
        &mut self,
        files: &GameFiles,
        path: &str,
        next_order: &mut u32,
    ) -> Result<(), String> {
        let text = read_csd(files, path)?;
        let mut cursor = ParseCursor {
            next_order: *next_order,
            current: None,
            has_stats: false,
            in_default_lang: false,
        };
        for line in csd_lines(&text) {
            if let Some(include_path) = parse_include(line, self.game) {
                self.parse_file(files, &include_path, &mut cursor.next_order)?;
            } else {
                self.process_line(line, &mut cursor)
                    .map_err(|err| format!("{path}: {err}"))?;
            }
        }
        *next_order = cursor.next_order;
        Ok(())
    }

    fn process_line(&mut self, line: &str, cursor: &mut ParseCursor) -> Result<(), String> {
        if let Some(stat) = csd_line::no_description(line) {
            let idx = self.push_descriptor(0);
            self.by_stat.insert(stat.to_owned(), idx);
            return Ok(());
        }
        if csd_line::is_description_header(line) {
            let idx = self.push_descriptor(cursor.next_order);
            cursor.next_order += 1;
            cursor.current = Some(idx);
            cursor.has_stats = false;
            cursor.in_default_lang = true;
            return Ok(());
        }
        let Some(cur_idx) = cursor.current else {
            return Ok(());
        };
        if !cursor.has_stats {
            if let Some(stats) = csd_line::stat_list(line) {
                for stat in &stats {
                    self.by_stat.insert(stat.clone(), cur_idx);
                }
                self.descriptors[cur_idx].stats = stats;
                cursor.has_stats = true;
            }
            return Ok(());
        }
        if csd_line::is_lang_header(line) {
            cursor.in_default_lang = false;
            return Ok(());
        }
        if cursor.in_default_lang
            && !line.contains("table_only")
            && let Some(mut variant) = csd_line::variant(line, self.game)?
        {
            variant.text = csd_line::describe_text(self.game, &variant.text);
            self.descriptors[cur_idx].variants.push(variant);
        }
        Ok(())
    }

    fn push_descriptor(&mut self, order: u32) -> usize {
        let idx = self.descriptors.len();
        self.descriptors.push(Descriptor {
            order,
            stats: Vec::new(),
            variants: Vec::new(),
        });
        idx
    }

    /// Returns the order of `stat` (used by `PoE` 1 granted-effect ordering).
    pub(in crate::extract) fn stat_order(&self, stat: &str) -> Option<u32> {
        let idx = *self.by_stat.get(stat)?;
        Some(self.descriptors[idx].order)
    }
}

/// The folder of the `.csd` files of `game` in the bundle index.
pub(in crate::extract) const fn csd_folder(game: Game) -> &'static str {
    match game {
        Game::Poe1 => "Metadata/StatDescriptions/",
        Game::Poe2 => "Data/StatDescriptions/",
    }
}

/// Reads and decodes a `.csd` file.
pub(in crate::extract) fn read_csd(files: &GameFiles, path: &str) -> Result<String, String> {
    let raw = files
        .read(path)
        .map_err(|err| format!("failed to read {path}: {err}"))?;
    decode_utf16_le(&raw).map_err(|err| format!("failed to decode {path}: {err}"))
}

/// The lines of a `.csd` file, as `text:gmatch("[^\r\n]+")` gives them.
pub(in crate::extract) fn csd_lines(text: &str) -> impl Iterator<Item = &str> {
    text.split(['\r', '\n']).filter(|line| !line.is_empty())
}

/// The path of `line:match('include "Metadata/StatDescriptions/(.+)"$')`.
fn parse_include(line: &str, game: Game) -> Option<String> {
    let folder = csd_folder(game);
    let key = format!("include \"{folder}");
    let start = line.find(&key)? + key.len();
    let name = line[start..].strip_suffix('"')?;
    (!name.is_empty()).then(|| format!("{folder}{name}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_includes_of_the_game_folder() {
        assert_eq!(
            parse_include(
                "include \"Metadata/StatDescriptions/stat_descriptions.csd\"",
                Game::Poe1
            )
            .as_deref(),
            Some("Metadata/StatDescriptions/stat_descriptions.csd")
        );
        assert_eq!(
            parse_include("include \"Metadata/StatDescriptions/a.csd\"", Game::Poe2),
            None
        );
    }
}
