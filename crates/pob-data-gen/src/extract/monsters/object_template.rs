//! Reads monster `.ot` object template files for `Stats { ... }` blocks and `extends` chains,
//! matching `getOTStats` in upstream `Export/Scripts/minions.lua`.

use std::collections::{HashMap, HashSet};

use pob_game_files::GameFiles;

use crate::extract::tables::decode_utf16_le;

/// Cached reader for UTF-16LE `.ot` object template files inside a game install.
pub(super) struct ObjectTemplateReader<'a> {
    files: &'a GameFiles,
    cache: HashMap<String, Option<String>>,
}

impl<'a> ObjectTemplateReader<'a> {
    pub(super) fn new(files: &'a GameFiles) -> Self {
        Self {
            files,
            cache: HashMap::new(),
        }
    }

    /// Appends `(stat_id, value)` pairs from `template_path` and its `extends` ancestors.
    pub(super) fn collect_stats(&mut self, template_path: &str, out: &mut Vec<(String, f64)>) {
        let mut visited = HashSet::new();
        self.collect_inner(template_path, &mut visited, out);
    }

    fn collect_inner(
        &mut self,
        template_path: &str,
        visited: &mut HashSet<String>,
        out: &mut Vec<(String, f64)>,
    ) {
        if !visited.insert(template_path.to_owned()) {
            return;
        }
        let Some(text) = self.load_text(template_path) else {
            return;
        };
        let mut in_stats = false;
        for line in text.split(['\r', '\n']).filter(|line| !line.is_empty()) {
            if let Some(super_class) = parse_extends(line)
                && super_class != "Metadata/Monsters/Monster"
                && super_class != "nothing"
            {
                self.collect_inner(super_class, visited, out);
            }
            if line.starts_with("Stats") {
                in_stats = true;
            } else if in_stats && line.starts_with('}') {
                in_stats = false;
            } else if in_stats
                && !line.contains("//")
                && let Some((key, value)) = parse_stat_assignment(line)
            {
                out.push((key, value));
            }
        }
    }

    fn load_text(&mut self, template_path: &str) -> Option<String> {
        let path = format!("{template_path}.ot");
        if let Some(cached) = self.cache.get(&path) {
            return cached.clone();
        }
        let loaded = self
            .files
            .read(&path)
            .ok()
            .and_then(|bytes| decode_utf16_le(&bytes).ok());
        self.cache.insert(path, loaded.clone());
        loaded
    }
}

/// Extracts `<target>` from `extends "<target>"` anywhere on a line
/// (Lua `line:match('extends "(.+)"')`).
fn parse_extends(line: &str) -> Option<&str> {
    let start = line.find("extends \"")? + "extends \"".len();
    let rest = &line[start..];
    let end = rest.rfind('"')?;
    (end > 0).then_some(&rest[..end])
}

/// Parses `key = number` after stripping all whitespace, matching Lua `tonumber`.
fn parse_stat_assignment(line: &str) -> Option<(String, f64)> {
    let compact: String = line.chars().filter(|ch| !ch.is_whitespace()).collect();
    let (key, value) = compact.split_once('=')?;
    let parsed = value.parse::<f64>().ok()?;
    Some((key.to_owned(), parsed))
}
