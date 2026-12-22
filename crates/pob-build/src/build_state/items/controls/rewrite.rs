//! Item text and `<ModRange>` rewrite helpers for variant, roll, and `PoE` 2 rune edits.

use std::collections::BTreeMap;

use pob_core::build_xml::{ModRange, RawItem};
use pob_core::item::variant::parse_group_selection;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe1::item::ParsedItem;
use pob_poe2::item::{Item, parse_mod_line};

use super::{ItemRollableMod, VariantSlot};
use crate::BuildError;

/// Tolerance when confirming that a rewritten mod line resolves to the requested roll.
const RANGE_TOLERANCE: f64 = 1e-4;

/// Replaces or inserts ordered `Rune:` lines for `PoE` 2 items. An item whose sockets come only
/// from `SocketCount` modifiers also gets a `Sockets:` line, because the runes of inferred
/// sockets do not apply (`Item.lua:2273-2282`).
pub(in crate::build_state::items) fn rewrite_rune_lines(
    text: &str,
    runes: &[Option<String>],
) -> String {
    let mut replacement: Vec<String> = runes
        .iter()
        .map(|name| format!("Rune: {}", name.as_deref().unwrap_or("None")))
        .collect();
    let lines: Vec<&str> = text.lines().collect();
    let has_rune_sockets = lines.iter().any(|l| {
        l.trim()
            .strip_prefix("Sockets:")
            .is_some_and(|sockets| sockets.contains('S'))
    });
    if !has_rune_sockets && !runes.is_empty() {
        replacement.insert(0, format!("Sockets: {}", vec!["S"; runes.len()].join(" ")));
    }
    let has_rune_line = lines.iter().any(|l| l.trim().starts_with("Rune:"));
    let last_sockets = lines.iter().rposition(|l| l.trim().starts_with("Sockets:"));

    let mut out = Vec::with_capacity(lines.len() + replacement.len());
    let mut inserted = false;
    for (idx, &line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if has_rune_line && trimmed.starts_with("Rune:") {
            if !inserted {
                out.extend(replacement.iter().cloned());
                inserted = true;
            }
            continue;
        }
        out.push(line.to_owned());
        if !has_rune_line && last_sockets == Some(idx) {
            out.extend(replacement.iter().cloned());
            inserted = true;
        }
    }
    if !inserted {
        out.extend(replacement);
    }
    out.join("\n")
}

/// Updates the rune sockets and preserves legacy rolls when the rune section changes size.
pub(super) fn rewrite_item_runes(
    raw: &RawItem,
    runes: &[Option<String>],
    data: Option<&GameDataBundle>,
    parser: &pob_poe2::mod_parser::ModParser,
) -> RawItem {
    let mut updated = raw.clone();
    updated.text = rewrite_rune_lines(&raw.text, runes);
    if raw.mod_ranges.is_empty() {
        return updated;
    }
    let (_, previous) = Item::craft_sources(raw, data, parser);
    let (_, current) = Item::craft_sources(&updated, data, parser);
    let ids: BTreeMap<_, _> = previous
        .iter()
        .zip(current)
        .filter_map(|(old, new)| Some((old.roll_id?, new.roll_id)))
        .collect();
    updated
        .mod_ranges
        .retain_mut(|roll| match ids.get(&roll.id) {
            Some(Some(id)) => {
                roll.id = *id;
                true
            }
            Some(None) => false,
            None => !ids.values().any(|id| *id == Some(roll.id)),
        });
    updated
}

/// Updates any overriding `Selected Variant:` text lines while leaving other variant lines intact.
pub(in crate::build_state::items) fn rewrite_selected_variant_lines(
    text: &str,
    variant: u32,
) -> String {
    let mut changed = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            if line.trim().starts_with("Selected Variant:") {
                changed = true;
                format!("Selected Variant: {variant}")
            } else {
                line.to_owned()
            }
        })
        .collect();
    if changed {
        lines.join("\n")
    } else {
        text.to_owned()
    }
}

/// Updates one selector, inserting a selection next to the variant declarations if needed.
pub(in crate::build_state::items) fn rewrite_alt_selection(
    item: &mut RawItem,
    slot: VariantSlot,
    id: u32,
    group: bool,
) {
    let (key, declaration, number) = match slot {
        VariantSlot::Base => ("Selected Base Variant", "Base Variant:", 0),
        VariantSlot::Version => ("Selected Version", "Version:", 0),
        VariantSlot::Alt(number) => {
            let selectors = [
                ("Selected Alt Variant", &mut item.variant_alt),
                ("Selected Alt Variant Two", &mut item.variant_alt2),
                ("Selected Alt Variant Three", &mut item.variant_alt3),
                ("Selected Alt Variant Four", &mut item.variant_alt4),
                ("Selected Alt Variant Five", &mut item.variant_alt5),
            ];
            let Some((key, attr)) = selectors
                .into_iter()
                .nth(usize::from(number.saturating_sub(1)))
            else {
                return;
            };
            if !group {
                *attr = Some(id);
            }
            (key, "Variant:", number)
        }
        VariantSlot::Primary => return,
    };
    let (key, value) = if group {
        ("Selected Variant Group", format!("{number} = {id}"))
    } else {
        (key, id.to_string())
    };
    let mut lines: Vec<String> = item.text.lines().map(str::to_owned).collect();
    let mut replaced = false;
    for line in &mut lines {
        if let Some(name) = selector_key(line, key, number, group) {
            *line = format!("{name}: {value}");
            replaced = true;
        }
    }
    if !replaced {
        let position = lines
            .iter()
            .rposition(|line| line.trim().starts_with(declaration))
            .map_or(lines.len(), |index| index + 1);
        lines.insert(position, format!("{key}: {value}"));
    }
    let newline = if item.text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let trailing_newline = item.text.ends_with('\n');
    item.text = lines.join(newline);
    if trailing_newline {
        item.text.push_str(newline);
    }
}

fn selector_key<'a>(line: &'a str, key: &str, number: u8, group: bool) -> Option<&'a str> {
    let (name, value) = line.trim().split_once(':')?;
    let matches = if group {
        name == key
            && parse_group_selection(value).is_some_and(|(slot, _)| slot == u32::from(number))
    } else {
        name == key || alt_alias(name, number)
    };
    matches.then_some(name)
}

fn alt_alias(name: &str, number: u8) -> bool {
    match number {
        1 => name == "Alt Variant",
        2..=5 => {
            let word = ["Two", "Three", "Four", "Five"][usize::from(number - 2)];
            ["Alt Variant ", "Selected Alt Variant "]
                .iter()
                .any(|prefix| {
                    name.strip_prefix(prefix)
                        .is_some_and(|suffix| suffix == word || suffix.parse() == Ok(number))
                })
        }
        _ => false,
    }
}

pub(in crate::build_state::items) fn format_range_value(value: f64) -> String {
    let rounded = (value * 10_000.0).round() / 10_000.0;
    let clamped = if rounded == 0.0 { 0.0 } else { rounded };
    let text = format!("{clamped:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Scans an optional `-` followed by digits and optional decimal part starting at `start`.
fn scan_signed_number(bytes: &[u8], start: usize) -> Option<usize> {
    let after_sign = start + usize::from(bytes.get(start) == Some(&b'-'));
    let whole_end = after_sign
        + bytes
            .get(after_sign..)?
            .iter()
            .take_while(|b| b.is_ascii_digit())
            .count();
    if whole_end == after_sign {
        return None;
    }
    if bytes.get(whole_end) != Some(&b'.') {
        return Some(whole_end);
    }
    let frac_start = whole_end + 1;
    let frac_len = bytes.get(frac_start..).map_or(0, |tail| {
        tail.iter().take_while(|b| b.is_ascii_digit()).count()
    });
    Some(frac_start + frac_len)
}

/// Replaces `PoE` 1 `value(min-max)` tokens with `(min-max)` so a `{range:...}` tag takes effect.
fn strip_value_range_tokens(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < line.len() {
        if let Some((range_start, range_end)) = value_range_token(line.as_bytes(), i) {
            if line.as_bytes().get(i) == Some(&b'-') {
                out.push('+');
            }
            out.push_str(&line[range_start..range_end]);
            i = range_end;
            continue;
        }
        let len = line[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&line[i..i + len]);
        i += len;
    }
    out
}

/// Returns the byte span of `(min-max)` when a `value(min-max)` token starts at `start`.
fn value_range_token(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let val_end = scan_signed_number(bytes, start)?;
    (bytes.get(val_end) == Some(&b'(')).then_some(())?;
    let min_end = scan_signed_number(bytes, val_end + 1)?;
    (bytes.get(min_end) == Some(&b'-')).then_some(())?;
    let max_end = scan_signed_number(bytes, min_end + 1)?;
    (bytes.get(max_end) == Some(&b')')).then_some((val_end, max_end + 1))
}

/// Updates an existing `{range:...}` tag on `line`, or inserts one right after leading `{...}`
/// tags.
fn rewrite_line_range(line: &str, value: f64, strip_value_ranges: bool) -> String {
    let working = if strip_value_ranges {
        strip_value_range_tokens(line)
    } else {
        line.to_owned()
    };
    let tag = format!("{{range:{}}}", format_range_value(value));
    if let Some(start) = working.find("{range:")
        && let Some(rel_end) = working[start..].find('}')
    {
        let mut out = String::with_capacity(working.len() + tag.len());
        out.push_str(&working[..start]);
        out.push_str(&tag);
        out.push_str(&working[start + rel_end + 1..]);
        return out;
    }
    let indent_len = working.len() - working.trim_start().len();
    let mut insert_at = indent_len;
    while working[insert_at..].starts_with('{') {
        let Some(rel_close) = working[insert_at..].find('}') else {
            break;
        };
        insert_at += rel_close + 1;
    }
    let mut out = String::with_capacity(working.len() + tag.len());
    out.push_str(&working[..insert_at]);
    out.push_str(&tag);
    out.push_str(&working[insert_at..]);
    out
}

fn replace_line_at(lines: &[&str], index: usize, replacement: String) -> String {
    let mut out: Vec<String> = lines.iter().map(|&line| line.to_owned()).collect();
    if let Some(slot) = out.get_mut(index) {
        *slot = replacement;
    }
    out.join("\n")
}

fn poe1_mod_line_raw(parsed: &ParsedItem, line_id: usize) -> Option<&str> {
    let lists = [
        &parsed.buff_mods,
        &parsed.enchants,
        &parsed.scourge_mods,
        &parsed.implicit_mods,
        &parsed.explicit_mods,
        &parsed.crucible_mods,
    ];
    let index = line_id.checked_sub(1)?;
    lists
        .into_iter()
        .flat_map(|list| list.iter())
        .nth(index)
        .map(|line| line.raw.as_str())
}

fn candidate_line_indices(
    reader: &crate::build_state::items::reader::ItemReader<'_>,
    raw: &RawItem,
    rollable: &ItemRollableMod,
) -> Vec<usize> {
    let lines: Vec<&str> = raw.text.lines().collect();
    match reader.mod_parser() {
        crate::GameModParser::Poe1(parser) => {
            let parsed = ParsedItem::from_raw_item(raw, reader.poe1_options(), parser);
            let raw_target = poe1_mod_line_raw(&parsed, rollable.line_id);
            lines
                .iter()
                .enumerate()
                .filter_map(|(idx, line)| {
                    let trimmed = line.trim();
                    let matches_raw = raw_target.is_some_and(|target| trimmed == target);
                    let matches_text = trimmed.contains(&rollable.text)
                        || (rollable.range_from_value && trimmed.contains('('));
                    (matches_raw || matches_text).then_some(idx)
                })
                .collect()
        }
        crate::GameModParser::Poe2(_) => lines
            .iter()
            .enumerate()
            .filter_map(|(idx, line)| {
                let parsed = parse_mod_line(line.trim());
                let matches = parsed.line == rollable.text
                    || (!parsed.line.is_empty() && rollable.text.starts_with(&parsed.line));
                matches.then_some(idx)
            })
            .collect(),
    }
}

fn effective_range_at(
    reader: &crate::build_state::items::reader::ItemReader<'_>,
    raw: &RawItem,
    line_id: usize,
) -> Option<f64> {
    reader
        .controls(raw)
        .rollable_mods
        .into_iter()
        .find(|line| line.line_id == line_id)
        .map(|line| line.range)
}

/// Rewrites `{range:...}` on the exact modifier line matching `rollable.line_id`.
pub(in crate::build_state::items) fn apply_text_mod_range(
    reader: &crate::build_state::items::reader::ItemReader<'_>,
    item: &mut RawItem,
    rollable: &ItemRollableMod,
    value: f64,
) -> Result<(), BuildError> {
    let lines: Vec<&str> = item.text.lines().collect();
    let probe = if (rollable.range - 0.1234).abs() > 0.05 {
        0.1234
    } else {
        0.8765
    };
    let line_id_u32 = u32::try_from(rollable.line_id).ok();
    for idx in candidate_line_indices(reader, item, rollable) {
        let Some(&orig_line) = lines.get(idx) else {
            continue;
        };
        let mut probed = item.clone();
        if rollable.range_from_value
            && let Some(id) = line_id_u32
        {
            probed.mod_ranges.retain(|entry| entry.id != id);
        }
        probed.text = replace_line_at(
            &lines,
            idx,
            rewrite_line_range(orig_line, probe, rollable.range_from_value),
        );
        if effective_range_at(reader, &probed, rollable.line_id)
            .is_some_and(|got| (got - probe).abs() < RANGE_TOLERANCE)
        {
            if rollable.range_from_value
                && let Some(id) = line_id_u32
            {
                item.mod_ranges.retain(|entry| entry.id != id);
            }
            item.text = replace_line_at(
                &lines,
                idx,
                rewrite_line_range(orig_line, value, rollable.range_from_value),
            );
            return Ok(());
        }
    }
    let Some(id) = line_id_u32 else {
        return Err(BuildError::InvalidInput(format!(
            "cannot update range for mod line {}",
            rollable.line_id
        )));
    };
    item.mod_ranges.retain(|entry| entry.id != id);
    item.mod_ranges.push(ModRange { id, range: value });
    Ok(())
}
