//! Extracts keyword popup definitions and surface-text aliases (`data/keywords-<game>.json`)
//! from local `PoE` 1 and `PoE` 2 game installs.

mod aliases;
mod cleanup;
pub(in crate::extract) mod cli;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use pob_core::Game;
use pob_game_files::{DatRow, GameFiles, SpecSchema};
use serde::{Deserialize, Serialize};

use self::aliases::{AliasCollector, is_non_player_id};
use self::cleanup::{clean_description, extract_bracket_links};
use crate::assets::export::replace_file_atomic;
use crate::extract::descriptions::csd::{csd_folder, csd_lines, read_csd};
use crate::extract::descriptions::csd_line;
use crate::extract::tables::{col_key, col_str, open_pinned_install, read_table};

/// One exported keyword definition from `KeywordPopups.datc64`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeywordEntry {
    /// Display title of the keyword popup.
    pub name: String,
    /// Cleaned description text preserving `[Id]` and `[Id|Label]` links to exported keywords.
    pub description: String,
}

/// Complete `data/keywords-<game>.json` payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeywordsExport {
    /// Game the keywords belong to.
    pub game: Game,
    /// Pinned game client build (`CFBundleVersion`) the keywords were extracted from.
    pub client_build: u32,
    /// Keyword definitions keyed by `KeywordPopups.Id`.
    pub keywords: BTreeMap<String, KeywordEntry>,
    /// Lowercase surface text mapped to the target `KeywordPopups.Id`.
    pub aliases: BTreeMap<String, String>,
}

impl KeywordsExport {
    /// Loads exported keywords from a JSON file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read or does not match the keyword export schema.
    pub fn from_path(path: &Path) -> Result<Self, String> {
        let bytes =
            fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
        serde_json::from_slice(&bytes)
            .map_err(|err| format!("invalid keywords in {}: {err}", path.display()))
    }
}

/// Summary printed to stdout by `pob-data-gen export-keywords`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(in crate::extract) struct KeywordExportSummary {
    /// Exported game.
    pub(in crate::extract) game: Game,
    /// Pinned game client build.
    pub(in crate::extract) client_build: u32,
    /// Number of exported keyword definitions.
    pub(in crate::extract) keyword_count: usize,
    /// Number of exported surface-text aliases.
    pub(in crate::extract) alias_count: usize,
    /// Number of `KeywordPopups` rows skipped (item/mod references, empty, `Test`, `DNT*`).
    pub(in crate::extract) skipped_row_count: usize,
    /// Candidate alias labels dropped by placeholder or generic-word rules.
    pub(in crate::extract) dropped_labels: Vec<String>,
}

/// Extracted keyword payload together with export statistics.
pub(super) struct ExtractedKeywords {
    pub(super) export: KeywordsExport,
    pub(super) skipped_row_count: usize,
    pub(super) dropped_labels: Vec<String>,
}

/// Extracts `data/keywords-<game>.json` from the pinned local game install and writes it
/// atomically with sorted keys.
///
/// # Errors
///
/// Returns an error if the pin file lacks `client_build`, the installed build differs from the
/// pin, any required game table or `.csd` file fails to read, or writing the output fails.
pub(in crate::extract) fn export_keywords(
    game: Game,
    pins_path: &Path,
    install_path: &Path,
    out_path: &Path,
) -> Result<KeywordExportSummary, String> {
    let (open, _, client_build) = open_pinned_install(game, pins_path, install_path)?;
    let extracted = extract_keywords_from_files(&open.files, &open.schema, game, client_build)?;
    let json_text = serialize_keywords(&extracted.export)?;
    replace_file_atomic(out_path, &format!("{json_text}\n"))?;
    // Validate the written file through the public reader.
    let _ = KeywordsExport::from_path(out_path)?;
    Ok(KeywordExportSummary {
        game,
        client_build,
        keyword_count: extracted.export.keywords.len(),
        alias_count: extracted.export.aliases.len(),
        skipped_row_count: extracted.skipped_row_count,
        dropped_labels: extracted.dropped_labels,
    })
}

/// Extracts keywords and aliases from already-opened game files and schema.
///
/// # Errors
///
/// Returns an error if any required `.datc64` table or `.csd` file cannot be read or parsed.
pub(super) fn extract_keywords_from_files(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    client_build: u32,
) -> Result<ExtractedKeywords, String> {
    let table = read_table(files, schema, game, "KeywordPopups")?;
    let mut raw_rows: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut skipped_row_count = 0_usize;

    for row in table.rows() {
        let Some((id, name, desc)) = parse_text_keyword_row(row)? else {
            skipped_row_count += 1;
            continue;
        };
        raw_rows.insert(id, (name, desc));
    }

    let exported_ids: BTreeSet<String> = raw_rows.keys().cloned().collect();
    let mut keywords = BTreeMap::new();
    let mut collector = AliasCollector::default();

    for (id, (name, raw_desc)) in &raw_rows {
        record_text_links(
            raw_desc,
            &exported_ids,
            !is_non_player_id(id),
            &mut collector,
        );
        keywords.insert(
            id.clone(),
            KeywordEntry {
                name: name.trim().to_owned(),
                description: clean_description(raw_desc, &exported_ids),
            },
        );
    }

    collector.record_canonical_names(&keywords);
    collect_skill_and_gem_links(files, schema, game, &exported_ids, &mut collector)?;
    collect_csd_links(files, game, &exported_ids, &mut collector)?;

    let built = collector.build();
    Ok(ExtractedKeywords {
        export: KeywordsExport {
            game,
            client_build,
            keywords,
            aliases: built.aliases,
        },
        skipped_row_count,
        dropped_labels: built.dropped_labels,
    })
}

/// Returns `Some((id, name, description))` for an exported text keyword row, or `None` when the
/// row is skipped (`ItemReference`, `ModReference`, empty `Name`/`Description`, `Test`, `DNT*`).
fn parse_text_keyword_row(row: DatRow<'_>) -> Result<Option<(String, String, String)>, String> {
    if col_key(row, "ItemReference")?.is_some() || col_key(row, "ModReference")?.is_some() {
        return Ok(None);
    }
    let id = col_str(row, "Id")?;
    let name = col_str(row, "Name")?;
    let desc = col_str(row, "Description")?;
    if id.is_empty()
        || name.trim().is_empty()
        || desc.trim().is_empty()
        || id == "Test"
        || is_dnt_text(&id)
        || is_dnt_text(&name)
        || is_dnt_text(&desc)
    {
        return Ok(None);
    }
    Ok(Some((id, name, desc)))
}

/// Returns whether a field carries a `DNT` / `[DNT*]` do-not-translate marker.
fn is_dnt_text(text: &str) -> bool {
    let trimmed = text.trim();
    trimmed.starts_with("DNT") || trimmed.starts_with("[DNT")
}

/// Records all bracket links in `text` whose ID is in `exported_ids`.
fn record_text_links(
    text: &str,
    exported_ids: &BTreeSet<String>,
    player_facing: bool,
    collector: &mut AliasCollector,
) {
    for link in extract_bracket_links(text) {
        if exported_ids.contains(link.id) {
            collector.record_link(link.id, link.label, player_facing);
        }
    }
}

/// Collects `[Id]` / `[Id|Label]` links from `ActiveSkills.Description`, `GemEffects.Description`,
/// and `GemTags.Name`.
fn collect_skill_and_gem_links(
    files: &GameFiles,
    schema: &SpecSchema,
    game: Game,
    exported_ids: &BTreeSet<String>,
    collector: &mut AliasCollector,
) -> Result<(), String> {
    for (table_name, column) in [
        ("ActiveSkills", "Description"),
        ("GemEffects", "Description"),
        ("GemTags", "Name"),
    ] {
        let table = read_table(files, schema, game, table_name)?;
        for row in table.rows() {
            let text = col_str(row, column)?;
            record_text_links(&text, exported_ids, true, collector);
        }
    }
    Ok(())
}

/// Collects `[Id]` / `[Id|Label]` links from the English (default language) lines of every `.csd`
/// file under the game's stat descriptions directory.
fn collect_csd_links(
    files: &GameFiles,
    game: Game,
    exported_ids: &BTreeSet<String>,
    collector: &mut AliasCollector,
) -> Result<(), String> {
    let prefix = csd_folder(game).to_ascii_lowercase();
    let paths = files
        .paths()
        .map_err(|err| format!("failed to list game bundle paths: {err}"))?;
    for path in paths {
        let lower = path.to_ascii_lowercase();
        let is_csd = Path::new(&lower)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("csd"));
        if !(lower.starts_with(&prefix) && is_csd) {
            continue;
        }
        let player_facing = !lower.ends_with("/monster_stat_descriptions.csd");
        let text = read_csd(files, &path)?;
        record_csd_english_links(&text, exported_ids, player_facing, collector);
    }
    Ok(())
}

/// Extracts links from default-language (English) quoted lines in one `.csd` file.
fn record_csd_english_links(
    text: &str,
    exported_ids: &BTreeSet<String>,
    player_facing: bool,
    collector: &mut AliasCollector,
) {
    let mut in_other_lang = false;
    for raw_line in csd_lines(text) {
        let line = raw_line.trim();
        if csd_line::is_lang_header(line) {
            in_other_lang = true;
            continue;
        }
        if csd_line::is_description_header(line) || csd_line::no_description(line).is_some() {
            in_other_lang = false;
            continue;
        }
        if !in_other_lang && line.contains('"') {
            record_quoted_links(line, exported_ids, player_facing, collector);
        }
    }
}

/// Extracts bracket links from the double-quoted segments of one `.csd` line.
fn record_quoted_links(
    line: &str,
    exported_ids: &BTreeSet<String>,
    player_facing: bool,
    collector: &mut AliasCollector,
) {
    for quoted in line.split('"').skip(1).step_by(2) {
        record_text_links(quoted, exported_ids, player_facing, collector);
    }
}

/// Serializes `export` as compact JSON with recursively sorted object keys.
fn serialize_keywords(export: &KeywordsExport) -> Result<String, String> {
    let mut value = serde_json::to_value(export)
        .map_err(|err| format!("failed to encode keywords export: {err}"))?;
    value.sort_all_objects();
    serde_json::to_string(&value)
        .map_err(|err| format!("failed to serialize keywords export: {err}"))
}
