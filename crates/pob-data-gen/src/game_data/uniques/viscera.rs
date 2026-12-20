//! Normalizes extracted `PoE` 1 Viscera items into [`RareTemplateDef`] entries matching upstream
//! `Item:BuildRaw()` for `NORMAL` rarity Viscera.

use std::fs;
use std::path::Path;

use super::RareTemplateDef;
use super::text::{BaseIndex, has_value_range, non_empty_lines, sanitise_text};

/// Reads extracted `viscera.json` (array of raw Viscera item texts) and builds `viscera` entries.
pub(super) fn build_viscera(
    path: &Path,
    bases: &BaseIndex<'_>,
) -> Result<Vec<RareTemplateDef>, String> {
    let bytes =
        fs::read(path).map_err(|err| format!("failed to read {}: {err}", path.display()))?;
    let raw_items: Vec<String> = serde_json::from_slice(&bytes)
        .map_err(|err| format!("invalid viscera JSON in {}: {err}", path.display()))?;
    raw_items
        .iter()
        .enumerate()
        .map(|(idx, raw)| {
            format_viscera_item(raw, bases)
                .map_err(|err| format!("{} (item {}): {err}", path.display(), idx + 1))
        })
        .collect()
}

fn format_viscera_item(raw: &str, bases: &BaseIndex<'_>) -> Result<RareTemplateDef, String> {
    let cleaned = sanitise_text(raw);
    let lines = non_empty_lines(&cleaned);
    let name = *lines.first().ok_or("Viscera block has no item title")?;
    let base_name = *lines
        .get(1)
        .ok_or_else(|| format!("Viscera '{name}' has no base item line"))?;
    let base = bases
        .default_by_name(base_name)
        .ok_or_else(|| format!("Viscera '{name}' has unknown base '{base_name}'"))?;
    let (count, implicit_lines) = parse_viscera_implicits(&lines[2..]);

    let mut out_lines = Vec::with_capacity(3 + implicit_lines.len());
    out_lines.push("Rarity: NORMAL".to_owned());
    out_lines.push(name.to_owned());
    out_lines.push(format!("Implicits: {count}"));
    out_lines.extend(implicit_lines);

    Ok(RareTemplateDef {
        name: name.to_owned(),
        base_name: base.name.clone(),
        item_type: base.item_type.clone(),
        raw: out_lines.join("\n"),
    })
}

fn parse_viscera_implicits(tail: &[&str]) -> (usize, Vec<String>) {
    let mut implicit_count: Option<usize> = None;
    let mut lines: Vec<String> = Vec::new();
    for &line in tail {
        if let Some(val) = line.strip_prefix("Implicits:") {
            implicit_count = val.trim().parse().ok();
        } else if implicit_count.is_some() {
            lines.push(line.to_owned());
        }
    }
    let count = implicit_count.unwrap_or(lines.len());
    if count == 2 && lines.len() == 2 && is_wrapped_viscera_mod(&lines[0], &lines[1]) {
        if lines.iter().any(|line| has_value_range(line)) && !lines[0].starts_with("{range:") {
            lines[0] = format!("{{range:0.5}}{}", lines[0]);
        }
        return (1, lines);
    }
    for line in &mut lines {
        if !line.starts_with("{range:") && has_value_range(line) {
            *line = format!("{{range:0.5}}{line}");
        }
    }
    (count, lines)
}

/// Returns whether two extracted Viscera description lines are a single wrapped modifier that
/// upstream `Item:ParseRaw` merges into one `Implicits: 1` entry.
fn is_wrapped_viscera_mod(first: &str, second: &str) -> bool {
    (first.ends_with(" to Energy") && second.starts_with("Shield Recharge Rate "))
        || (first.ends_with(" of") && second.starts_with("their "))
}
