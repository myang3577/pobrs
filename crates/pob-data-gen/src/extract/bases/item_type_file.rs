//! Reads `.it` item base-type definition files from game bundles (`extends`, `tag`, `remove_tag`,
//! and `max_quality`), matching `getBaseItemTags` and `getMaximumQuality` in upstream `bases.lua`.

use std::collections::HashMap;

use pob_game_files::GameFiles;

/// Decodes a `UTF-16LE` game text file (`.it`, `.csd`), stripping a leading `BOM` if present.
pub(super) fn decode_utf16_le(bytes: &[u8]) -> Result<String, String> {
    if !bytes.len().is_multiple_of(2) {
        return Err(format!("UTF-16LE file has odd byte length {}", bytes.len()));
    }
    let mut units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|chunk| u16::from_le_bytes(*chunk))
        .peekable();
    if units.peek() == Some(&0xFEFF) {
        let _ = units.next();
    }
    Ok(char::decode_utf16(units)
        .map(|ch| ch.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect())
}

/// Resolved inheritance data from an `.it` file chain.
#[derive(Debug, Clone, Default)]
pub(super) struct ItemTypeData {
    pub(super) tags: Vec<String>,
    pub(super) max_quality: f64,
}

/// Caches parsed `.it` files across all bases of an export.
pub(super) struct ItemTypeCache<'a> {
    files: &'a GameFiles,
    cache: HashMap<String, Option<ItemTypeData>>,
}

impl<'a> ItemTypeCache<'a> {
    pub(super) fn new(files: &'a GameFiles) -> Self {
        Self {
            files,
            cache: HashMap::new(),
        }
    }

    /// Returns the tags and maximum quality for `base_type`, or `None` if absent.
    pub(super) fn get(&mut self, base_type: &str) -> Result<Option<ItemTypeData>, String> {
        if base_type == "nothing" {
            return Ok(Some(ItemTypeData::default()));
        }
        if let Some(cached) = self.cache.get(base_type) {
            return Ok(cached.clone());
        }
        let path = format!("{base_type}.it");
        let Ok(raw) = self.files.read(&path) else {
            self.cache.insert(base_type.to_owned(), None);
            return Ok(None);
        };
        let text =
            decode_utf16_le(&raw).map_err(|err| format!("failed to decode {path}: {err}"))?;
        let data = self.parse_it_text(&path, &text)?;
        self.cache.insert(base_type.to_owned(), Some(data.clone()));
        Ok(Some(data))
    }

    fn parse_it_text(&mut self, path: &str, text: &str) -> Result<ItemTypeData, String> {
        let mut tags = Vec::new();
        let mut parent_quality = 0.0;
        let mut own_quality = None;
        for line in text.lines() {
            if let Some(super_class) = quoted_after(line, "extends ") {
                if let Some(parent) = self.get(super_class)? {
                    tags.extend(parent.tags);
                    parent_quality = parent.max_quality;
                }
            } else {
                apply_it_line(path, line, &mut tags, &mut own_quality)?;
            }
        }
        Ok(ItemTypeData {
            tags,
            max_quality: own_quality.unwrap_or(parent_quality),
        })
    }
}

fn apply_it_line(
    path: &str,
    line: &str,
    tags: &mut Vec<String>,
    own_quality: &mut Option<f64>,
) -> Result<(), String> {
    if let Some(tag) = quoted_after(line, "remove_tag") {
        if let Some(pos) = tags.iter().position(|existing| existing == tag) {
            tags.remove(pos);
        }
        return Ok(());
    }
    if let Some(tag) = quoted_after(line, "tag") {
        tags.push(tag.to_owned());
        return Ok(());
    }
    if own_quality.is_none()
        && let Some(value) = line.split_once("max_quality = ").map(|(_, rest)| rest)
    {
        let parsed: f64 = value
            .trim()
            .parse()
            .map_err(|err| format!("{path}: invalid max_quality '{value}': {err}"))?;
        *own_quality = Some(parsed);
    }
    Ok(())
}

fn quoted_after<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.split_once(keyword)?.1;
    let after_open = rest.split_once('"')?.1;
    Some(after_open.split_once('"')?.0)
}
