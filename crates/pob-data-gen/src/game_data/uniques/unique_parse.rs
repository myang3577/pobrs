//! Unique item text parsing, variant base selection, and attribute requirement computation.

use std::collections::{BTreeMap, HashSet};

use pob_core::Game;

use super::UniqueItemDef;
use super::text::{BaseIndex, non_empty_lines, sanitise_text, strip_brace_tags};
use crate::game_data::BaseItemDef;

#[derive(Default)]
struct VariantSelection {
    variant_count: usize,
    version_count: usize,
    base_count: usize,
    selected_variant: Option<usize>,
    selected_version: Option<usize>,
    selected_base: Option<usize>,
    has_alt: [bool; 5],
    selected_alt: [Option<usize>; 5],
    group_selections: BTreeMap<usize, usize>,
    uses_groups: bool,
    base_type_ids: BTreeMap<usize, String>,
    single_base_type_id: Option<String>,
}

impl VariantSelection {
    fn active_variants(&self) -> HashSet<usize> {
        let mut active = HashSet::new();
        if self.uses_groups {
            for &val in self.group_selections.values() {
                active.insert(val);
            }
            return active;
        }
        if self.variant_count > 0 {
            let primary = self
                .selected_variant
                .unwrap_or(self.variant_count)
                .min(self.variant_count);
            active.insert(primary);
            for idx in 0..5 {
                if self.has_alt[idx] {
                    let alt = self.selected_alt[idx]
                        .unwrap_or(self.variant_count)
                        .min(self.variant_count);
                    active.insert(alt);
                }
            }
        }
        active
    }

    fn active_version(&self) -> Option<usize> {
        (self.version_count > 0).then(|| {
            self.selected_version
                .unwrap_or(self.version_count)
                .min(self.version_count)
        })
    }

    fn active_base(&self) -> Option<usize> {
        (self.base_count > 0).then(|| {
            self.selected_base
                .unwrap_or(self.base_count)
                .min(self.base_count)
        })
    }

    fn matches_tags(&self, line: &str) -> bool {
        let active_vars = self.active_variants();
        let active_ver = self.active_version();
        let active_base = self.active_base();
        leading_brace_tags(line).all(|tag| {
            if let Some(ids) = tag.strip_prefix("variant:") {
                parse_id_list(ids).any(|id| active_vars.contains(&id))
            } else if let Some(ids) = tag.strip_prefix("version:") {
                active_ver.is_none_or(|ver| parse_id_list(ids).any(|id| id == ver))
            } else if let Some(ids) = tag.strip_prefix("base:") {
                active_base.is_none_or(|b| parse_id_list(ids).any(|id| id == b))
            } else {
                true
            }
        })
    }
}

fn leading_brace_tags(mut rest: &str) -> impl Iterator<Item = &str> {
    std::iter::from_fn(move || {
        let after_open = rest.strip_prefix('{')?;
        let (tag, after_close) = after_open.split_once('}')?;
        rest = after_close;
        Some(tag)
    })
}

fn parse_id_list(text: &str) -> impl Iterator<Item = usize> + '_ {
    text.split(',')
        .filter_map(|part| part.trim().parse::<usize>().ok())
}

struct ScannedUnique<'a> {
    sel: VariantSelection,
    league: Option<String>,
    source: Option<String>,
    explicit_level_req: Option<u32>,
    base_candidates: Vec<(&'a str, String)>,
    top_down_base: Option<String>,
    base_line_texts: HashSet<String>,
}

fn scan_unique_lines<'a>(remaining: &[&'a str], bases: &BaseIndex<'_>) -> ScannedUnique<'a> {
    let mut scanned = ScannedUnique {
        sel: VariantSelection::default(),
        league: None,
        source: None,
        explicit_level_req: None,
        base_candidates: Vec::new(),
        top_down_base: None,
        base_line_texts: HashSet::new(),
    };
    let mut past_implicits = false;
    for &line in remaining {
        scan_one_unique_line(line, bases, &mut past_implicits, &mut scanned);
    }
    scanned
}

fn scan_one_unique_line<'a>(
    line: &'a str,
    bases: &BaseIndex<'_>,
    past_implicits: &mut bool,
    scanned: &mut ScannedUnique<'a>,
) {
    if apply_variant_line(line, &mut scanned.sel) {
        return;
    }
    if let Some(val) = line.strip_prefix("League:") {
        scanned.league = Some(val.trim().to_owned());
    } else if let Some(val) = line.strip_prefix("Source:") {
        scanned.source = Some(val.trim().to_owned());
    } else if let Some(val) = line
        .strip_prefix("LevelReq:")
        .or_else(|| line.strip_prefix("Requires Level"))
    {
        scanned.explicit_level_req = parse_leading_u32(val.trim());
    } else if line.starts_with("Implicits:") {
        *past_implicits = true;
    } else if !*past_implicits {
        let stripped = strip_brace_tags(line);
        if bases.has_name(&stripped) {
            scanned.base_line_texts.insert(stripped.clone());
            scanned.base_candidates.push((line, stripped.clone()));
            if base_line_matches_current(line, &scanned.sel) {
                scanned.top_down_base = Some(stripped);
            }
        }
    }
}

fn base_line_matches_current(line: &str, sel: &VariantSelection) -> bool {
    let Some(current_variant) = sel.selected_variant else {
        return true;
    };
    for tag in leading_brace_tags(line) {
        if let Some(ids) = tag.strip_prefix("variant:") {
            return parse_id_list(ids).any(|id| id == current_variant);
        }
    }
    true
}

fn apply_variant_line(line: &str, sel: &mut VariantSelection) -> bool {
    if apply_variant_counter_or_selection(line, sel) {
        return true;
    }
    apply_alt_variant_line(line, sel)
}

fn apply_variant_counter_or_selection(line: &str, sel: &mut VariantSelection) -> bool {
    if line.starts_with("Variant:") {
        sel.variant_count += 1;
    } else if line.starts_with("Version:") {
        sel.version_count += 1;
    } else if line.starts_with("Base Variant:") {
        sel.base_count += 1;
    } else if let Some(val) = line.strip_prefix("Selected Variant:") {
        sel.selected_variant = val.trim().parse().ok();
    } else if let Some(val) = line.strip_prefix("Selected Version:") {
        sel.selected_version = val.trim().parse().ok();
    } else if let Some(val) = line.strip_prefix("Selected Base Variant:") {
        sel.selected_base = val.trim().parse().ok();
    } else if let Some(val) = line.strip_prefix("Selected Variant Group:") {
        parse_variant_group_selection(val.trim(), sel);
    } else if let Some(val) = line.strip_prefix("Base Type Id:") {
        parse_base_type_id(val.trim(), sel);
    } else {
        return false;
    }
    true
}

fn parse_variant_group_selection(trimmed: &str, sel: &mut VariantSelection) {
    if let Some((g, v)) = trimmed.split_once('=')
        && let (Ok(gid), Ok(vid)) = (g.trim().parse(), v.trim().parse())
    {
        sel.uses_groups = true;
        sel.group_selections.insert(gid, vid);
    }
}

fn parse_base_type_id(trimmed: &str, sel: &mut VariantSelection) {
    if let Some((idx, id)) = trimmed.split_once('=')
        && let Ok(n) = idx.trim().parse::<usize>()
    {
        sel.base_type_ids.insert(n, id.trim().to_owned());
    } else {
        sel.single_base_type_id = Some(trimmed.to_owned());
    }
}

fn apply_alt_variant_line(line: &str, sel: &mut VariantSelection) -> bool {
    const HAS_ALT: [&str; 5] = [
        "Has Alt Variant:",
        "Has Alt Variant Two:",
        "Has Alt Variant Three:",
        "Has Alt Variant Four:",
        "Has Alt Variant Five:",
    ];
    const SEL_ALT: [&str; 5] = [
        "Selected Alt Variant:",
        "Selected Alt Variant Two:",
        "Selected Alt Variant Three:",
        "Selected Alt Variant Four:",
        "Selected Alt Variant Five:",
    ];
    for (idx, prefix) in HAS_ALT.iter().enumerate() {
        if let Some(val) = line.strip_prefix(prefix) {
            sel.has_alt[idx] = val.trim() == "true";
            return true;
        }
    }
    for (idx, prefix) in SEL_ALT.iter().enumerate() {
        if let Some(val) = line.strip_prefix(prefix) {
            sel.selected_alt[idx] = val.trim().parse().ok();
            return true;
        }
    }
    false
}

/// Parses one raw unique item block into a normalized [`UniqueItemDef`].
pub(super) fn parse_unique(
    game: Game,
    raw: &str,
    bases: &BaseIndex<'_>,
) -> Result<UniqueItemDef, String> {
    let cleaned = sanitise_text(raw);
    let lines = non_empty_lines(&cleaned);
    let mut title: Option<String> = None;
    let mut remaining: Vec<&str> = Vec::with_capacity(lines.len());
    for line in lines {
        if line.starts_with("Rarity: ") || line.starts_with("Item Class: ") {
            continue;
        }
        if title.is_none() {
            title = Some(line.to_owned());
        } else {
            remaining.push(line);
        }
    }
    let title = title.ok_or("unique block has no item title")?;
    let first_line = remaining
        .first()
        .ok_or_else(|| format!("unique '{title}' has no base item line"))?;
    let scanned = scan_unique_lines(&remaining, bases);
    let base = resolve_unique_base(game, &scanned, bases).ok_or_else(|| {
        format!("unique '{title}' has no known base (first line after the title: {first_line:?})")
    })?;
    let base_name = base.name.clone();

    let mut tagged_bases: Vec<&str> = Vec::new();
    let mut body: Vec<&str> = Vec::new();
    for &line in &remaining {
        let stripped = strip_brace_tags(line);
        if !scanned.base_line_texts.contains(&stripped) {
            body.push(line);
        } else if stripped != line {
            tagged_bases.push(line);
        }
    }

    let mut out_lines = Vec::with_capacity(3 + tagged_bases.len() + body.len());
    out_lines.push("Rarity: UNIQUE".to_owned());
    out_lines.push(title.clone());
    out_lines.push(base_name.clone());
    for line in tagged_bases.into_iter().chain(body.iter().copied()) {
        out_lines.push(line.to_owned());
    }

    let req_level = scanned.explicit_level_req.unwrap_or(base.req_level);
    let (req_str, req_dex, req_int) = compute_attr_reqs(&title, base, &body, &scanned.sel);

    Ok(UniqueItemDef {
        name: title,
        base_name,
        item_type: base.item_type.clone(),
        raw: out_lines.join("\n"),
        league: scanned.league,
        source: scanned.source,
        req_level,
        req_str,
        req_dex,
        req_int,
    })
}

fn resolve_unique_base<'a>(
    game: Game,
    scanned: &ScannedUnique<'_>,
    bases: &BaseIndex<'a>,
) -> Option<&'a BaseItemDef> {
    scanned.base_candidates.first()?;
    let sel = &scanned.sel;
    if game == Game::Poe2 {
        if let Some(base_idx) = sel.active_base()
            && let Some(id) = sel.base_type_ids.get(&base_idx)
            && let Some(base) = bases.by_id(id)
        {
            return Some(base);
        }
        if let Some(id) = &sel.single_base_type_id
            && let Some(base) = bases.by_id(id)
        {
            return Some(base);
        }
    }
    if sel.uses_groups || sel.version_count > 0 {
        let chosen_name = scanned
            .base_candidates
            .iter()
            .find(|(raw_line, _)| sel.matches_tags(raw_line))
            .or_else(|| scanned.base_candidates.last())
            .map(|(_, name)| name.as_str())?;
        return bases.default_by_name(chosen_name);
    }
    let chosen_name = scanned
        .top_down_base
        .as_deref()
        .or_else(|| scanned.base_candidates.last().map(|(_, n)| n.as_str()))?;
    bases.default_by_name(chosen_name)
}

fn parse_leading_u32(text: &str) -> Option<u32> {
    let end = text.bytes().take_while(u8::is_ascii_digit).count();
    (end > 0).then(|| text[..end].parse().ok()).flatten()
}

#[derive(Default)]
struct AttrReqMods {
    no_attr_reqs: bool,
    add: [f64; 3],
    inc: [f64; 3],
}

fn apply_attr_req_line(text: &str, mods: &mut AttrReqMods) {
    if text.eq_ignore_ascii_case("Has no Attribute Requirements") {
        mods.no_attr_reqs = true;
    } else if let Some((val, rest)) = parse_flat_req_line(text) {
        match rest {
            "Strength Requirement" => mods.add[0] += val,
            "Dexterity Requirement" => mods.add[1] += val,
            "Intelligence Requirement" => mods.add[2] += val,
            "Strength and Intelligence Requirement" => {
                mods.add[0] += val;
                mods.add[2] += val;
            }
            "Strength and Dexterity Requirement" => {
                mods.add[0] += val;
                mods.add[1] += val;
            }
            "Dexterity and Intelligence Requirement" => {
                mods.add[1] += val;
                mods.add[2] += val;
            }
            _ => {}
        }
    } else if let Some((pct, rest)) = parse_percent_req_line(text) {
        match rest {
            "Strength Requirement" | "Strength Requirements" => mods.inc[0] += pct,
            "Dexterity Requirement" | "Dexterity Requirements" => mods.inc[1] += pct,
            "Intelligence Requirement" | "Intelligence Requirements" => mods.inc[2] += pct,
            "Attribute Requirement" | "Attribute Requirements" => {
                mods.inc[0] += pct;
                mods.inc[1] += pct;
                mods.inc[2] += pct;
            }
            _ => {}
        }
    }
}

fn compute_attr_reqs(
    title: &str,
    base: &BaseItemDef,
    body: &[&str],
    sel: &VariantSelection,
) -> (u32, u32, u32) {
    let mut base_reqs = [
        f64::from(base.req_str),
        f64::from(base.req_dex),
        f64::from(base.req_int),
    ];
    if matches!(
        (title, base.name.as_str()),
        (
            "Tabula Rasa" | "Skin of the Loyal" | "Skin of the Lords",
            "Simple Robe"
        ) | ("The Apostate", "Cabalist Regalia")
    ) {
        base_reqs[2] = 0.0;
    }

    let mut mods = AttrReqMods::default();
    for &raw_line in body {
        if sel.matches_tags(raw_line) {
            let line = strip_brace_tags(raw_line);
            apply_attr_req_line(line.trim(), &mut mods);
        }
    }
    if mods.no_attr_reqs {
        return (0, 0, 0);
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Requirements are clamped to non-negative finite integers"
    )]
    let calc = |idx: usize| -> u32 {
        let total = ((base_reqs[idx] + mods.add[idx]) * (1.0 + mods.inc[idx] / 100.0)).floor();
        if total <= 0.0 || !total.is_finite() {
            0
        } else {
            total as u32
        }
    };
    (calc(0), calc(1), calc(2))
}

fn parse_flat_req_line(text: &str) -> Option<(f64, &str)> {
    let (sign, after_sign) = if let Some(rest) = text.strip_prefix('+') {
        (1.0_f64, rest)
    } else {
        let rest = text.strip_prefix('-')?;
        (-1.0_f64, rest)
    };
    let (val, rest) = if let Some(inner) = after_sign.strip_prefix('(') {
        let (range_text, after_close) = inner.split_once(')')?;
        let (min_s, max_s) = range_text.split_once('-')?;
        let min: f64 = min_s.parse().ok()?;
        let max: f64 = max_s.parse().ok()?;
        (f64::midpoint(min, max), after_close.strip_prefix(' ')?)
    } else {
        let (num_s, after_space) = after_sign.split_once(' ')?;
        (num_s.parse::<f64>().ok()?, after_space)
    };
    Some((sign * val, rest))
}

fn parse_percent_req_line(text: &str) -> Option<(f64, &str)> {
    let (num_s, rest) = text.split_once("% ")?;
    let val: f64 = num_s.parse().ok()?;
    if let Some(target) = rest.strip_prefix("increased ") {
        Some((val, target))
    } else if let Some(target) = rest.strip_prefix("reduced ") {
        Some((-val, target))
    } else {
        None
    }
}
