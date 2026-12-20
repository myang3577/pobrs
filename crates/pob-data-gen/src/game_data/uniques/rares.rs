//! Builds crafted rare and magic item templates from `data-src/<game>/rares.txt`, matching
//! upstream `Item:ParseRaw` -> `Item:Craft` -> `Item:BuildRaw`.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use pob_core::Game;
use pob_core::mod_scalability::ModScalability;

use super::RareTemplateDef;
use super::mods::{ModEntry, ModsFile};
use super::range::{apply_mod_range, combine_stat_lines, floor_u32};
use super::rares_format::{build_rare_raw, scan_implicit_item_flags};
use super::text::{
    BaseIndex, has_value_range, non_empty_lines, read_item_blocks, sanitise_text, strip_brace_tags,
};
use crate::game_data::BaseItemDef;

/// Upstream `PoE` 1 influence display order in `itemLib.influenceInfo.all`.
pub(super) const INFLUENCE_LINES: [&str; 6] = [
    "Shaper Item",
    "Elder Item",
    "Warlord Item",
    "Hunter Item",
    "Crusader Item",
    "Redeemer Item",
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Rarity {
    Rare,
    Magic,
}

#[derive(Clone)]
pub(super) struct AffixSlot {
    pub(super) mod_id: String,
    pub(super) range: Option<f64>,
}

pub(super) struct CraftedLine {
    pub(super) line: String,
    pub(super) order: f64,
    pub(super) is_prefix: bool,
    pub(super) mod_tags: Vec<String>,
    pub(super) unscalable: bool,
    pub(super) source_index: usize,
}

pub(super) struct ParsedRare {
    pub(super) rarity: Rarity,
    pub(super) title: Option<String>,
    pub(super) base_name_hint: String,
    pub(super) influences: [bool; 6],
    pub(super) prefixes: Vec<AffixSlot>,
    pub(super) suffixes: Vec<AffixSlot>,
    pub(super) variants: Vec<String>,
    pub(super) selected_variant: Option<usize>,
    pub(super) quality: Option<u32>,
    pub(super) radius: Option<String>,
    pub(super) implicit_lines: Vec<String>,
    pub(super) custom_explicit_lines: Vec<String>,
}

pub(super) struct CraftedResult {
    pub(super) explicit_lines: Vec<CraftedLine>,
    pub(super) name_prefix: String,
    pub(super) name_suffix: String,
    pub(super) req_level: u32,
}

/// Builds all rare/magic templates from `rares_path`.
pub(super) fn build_rares(
    game: Game,
    rares_path: &Path,
    bases: &BaseIndex<'_>,
    mods: &ModsFile,
    scalability: &ModScalability,
) -> Result<Vec<RareTemplateDef>, String> {
    let blocks = read_item_blocks(rares_path)?;
    let mut out = Vec::with_capacity(blocks.len());
    for block in &blocks {
        out.push(
            build_one_rare(game, block, bases, mods, scalability)
                .map_err(|err| format!("{}: {err}", rares_path.display()))?,
        );
    }
    if out.is_empty() {
        return Err(format!(
            "no rare item templates built from {}",
            rares_path.display()
        ));
    }
    Ok(out)
}

fn parse_rare_block(raw: &str) -> Result<ParsedRare, String> {
    let cleaned = sanitise_text(raw);
    let lines = non_empty_lines(&cleaned);
    let mut idx = 0;
    let mut rarity = Rarity::Rare;
    if let Some(first) = lines.get(idx)
        && let Some(r) = first.strip_prefix("Rarity: ")
    {
        if r.eq_ignore_ascii_case("MAGIC") {
            rarity = Rarity::Magic;
        }
        idx += 1;
    }

    let name = *lines
        .get(idx)
        .ok_or("rare or magic block has no item title")?;
    let (title, base_name_hint) = match rarity {
        Rarity::Magic => {
            idx += 1;
            (None, name.to_owned())
        }
        Rarity::Rare => {
            let base = *lines
                .get(idx + 1)
                .ok_or_else(|| format!("rare '{name}' has no base item line"))?;
            idx += 2;
            (Some(name.to_owned()), base.to_owned())
        }
    };

    let mut parsed = ParsedRare {
        rarity,
        title,
        base_name_hint,
        influences: [false; 6],
        prefixes: Vec::new(),
        suffixes: Vec::new(),
        variants: Vec::new(),
        selected_variant: None,
        quality: None,
        radius: None,
        implicit_lines: Vec::new(),
        custom_explicit_lines: Vec::new(),
    };
    let mut remaining_implicits = 0_usize;
    for &line in &lines[idx..] {
        apply_rare_line(line, &mut parsed, &mut remaining_implicits);
    }
    Ok(parsed)
}

fn apply_rare_line(line: &str, parsed: &mut ParsedRare, remaining_implicits: &mut usize) {
    if *remaining_implicits > 0 {
        *remaining_implicits -= 1;
        parsed.implicit_lines.push(ensure_implicit_range(line));
        return;
    }
    if let Some(pos) = INFLUENCE_LINES.iter().position(|&inf| inf == line) {
        parsed.influences[pos] = true;
    } else if let Some(val) = line.strip_prefix("Prefix:") {
        parsed.prefixes.push(parse_affix_slot(val.trim()));
    } else if let Some(val) = line.strip_prefix("Suffix:") {
        parsed.suffixes.push(parse_affix_slot(val.trim()));
    } else if let Some(val) = line.strip_prefix("Variant:") {
        parsed.variants.push(val.trim().to_owned());
    } else if let Some(val) = line.strip_prefix("Selected Variant:") {
        parsed.selected_variant = val.trim().parse().ok();
    } else if let Some(val) = line.strip_prefix("Quality:") {
        parsed.quality = val.trim().parse().ok();
    } else if let Some(val) = line.strip_prefix("Radius:") {
        parsed.radius = Some(val.trim().to_owned());
    } else if let Some(val) = line.strip_prefix("Implicits:") {
        *remaining_implicits = val.trim().parse().unwrap_or(0);
    } else if line.starts_with("{custom}") || line.starts_with("{crafted}") {
        parsed.custom_explicit_lines.push(line.to_owned());
    }
}

fn parse_affix_slot(val: &str) -> AffixSlot {
    if val == "None" {
        return AffixSlot {
            mod_id: "None".to_owned(),
            range: None,
        };
    }
    if let Some(after) = val.strip_prefix("{range:")
        && let Some((range_str, mod_id)) = after.split_once('}')
    {
        return AffixSlot {
            mod_id: mod_id.trim().to_owned(),
            range: range_str.trim().parse::<f64>().ok(),
        };
    }
    AffixSlot {
        mod_id: val.to_owned(),
        range: Some(0.5),
    }
}

fn ensure_implicit_range(line: &str) -> String {
    if line.contains("{range:") || !has_value_range(&strip_brace_tags(line)) {
        return line.to_owned();
    }
    let mut split_at = 0;
    let bytes = line.as_bytes();
    while bytes.get(split_at) == Some(&b'{') {
        let Some(rel_end) = line[split_at..].find('}') else {
            break;
        };
        split_at += rel_end + 1;
    }
    format!("{}{{range:0.5}}{}", &line[..split_at], &line[split_at..])
}

fn resolve_rare_base<'a>(
    game: Game,
    parsed: &ParsedRare,
    bases: &BaseIndex<'a>,
) -> Option<&'a BaseItemDef> {
    if parsed.rarity == Rarity::Magic {
        return bases.longest_in(&parsed.base_name_hint);
    }
    let candidates = bases.all_by_name(&parsed.base_name_hint);
    if game == Game::Poe2 && candidates.len() > 1 && !parsed.implicit_lines.is_empty() {
        let selected = parsed
            .selected_variant
            .unwrap_or(parsed.variants.len())
            .min(parsed.variants.len());
        let active_implicits: Vec<String> = parsed
            .implicit_lines
            .iter()
            .filter(|line| implicit_matches_variant(line, selected))
            .map(|line| strip_brace_tags(line))
            .collect();
        if let Some(matched) = candidates.iter().find(|base| {
            base.implicit
                .as_deref()
                .is_some_and(|imp| active_implicits.iter().any(|line| line == imp))
        }) {
            return Some(*matched);
        }
    }
    bases.default_by_name(&parsed.base_name_hint)
}

fn implicit_matches_variant(line: &str, selected: usize) -> bool {
    if let Some(after) = line.strip_prefix("{variant:")
        && let Some((ids, _)) = after.split_once('}')
    {
        return ids
            .split(',')
            .filter_map(|part| part.trim().parse::<usize>().ok())
            .any(|id| id == selected);
    }
    true
}

fn pool_name_for_base(game: Game, base: &BaseItemDef) -> &'static str {
    match (game, base.item_type.as_str(), base.sub_type.as_deref()) {
        (Game::Poe1, "Jewel", Some("Abyss")) => "ModJewelAbyss",
        (Game::Poe1 | Game::Poe2, "Jewel", _) => "ModJewel",
        (_, "Flask", _) => "ModFlask",
        (Game::Poe1, "Tincture", _) => "ModTincture",
        (Game::Poe2, "Charm", _) => "ModCharm",
        (Game::Poe1, _, _) => "ModExplicit",
        (Game::Poe2, _, _) => "ModItem",
    }
}

fn build_one_rare(
    game: Game,
    raw: &str,
    bases: &BaseIndex<'_>,
    mods: &ModsFile,
    scalability: &ModScalability,
) -> Result<RareTemplateDef, String> {
    let mut parsed = parse_rare_block(raw)?;
    let title = parsed.title.as_deref().unwrap_or(&parsed.base_name_hint);
    let base = resolve_rare_base(game, &parsed, bases).ok_or_else(|| {
        format!(
            "template '{title}' has unknown base {:?}",
            parsed.base_name_hint
        )
    })?;

    if parsed.implicit_lines.is_empty()
        && let Some(implicit) = &base.implicit
    {
        for line in implicit.lines() {
            parsed.implicit_lines.push(ensure_implicit_range(line));
        }
    }

    let (prefix_bonus, suffix_bonus, has_all_influences) =
        scan_implicit_item_flags(&parsed.implicit_lines);
    if has_all_influences {
        parsed.influences = [true; 6];
    }

    let pool = mods
        .pool(pool_name_for_base(game, base))
        .map_err(|err| format!("template '{title}': {err}"))?;
    let half_limit = match (parsed.rarity, base.item_type.as_str()) {
        (Rarity::Magic, _) => 1,
        (Rarity::Rare, "Jewel") => 2,
        (Rarity::Rare, _) => 3,
    };
    normalise_slots(&mut parsed.prefixes, half_limit + prefix_bonus, pool);
    normalise_slots(&mut parsed.suffixes, half_limit + suffix_bonus, pool);

    let crafted = craft_affixes(
        game,
        base,
        &parsed.prefixes,
        &parsed.suffixes,
        pool,
        scalability,
    );
    let quality = parsed.quality.or_else(|| default_high_quality(game, base));
    let raw_text = build_rare_raw(game, base, bases, &parsed, &crafted, quality);
    let name = match &parsed.title {
        Some(title) => title.clone(),
        None => format!(
            "{}{}{}",
            crafted.name_prefix, base.name, crafted.name_suffix
        ),
    };

    Ok(RareTemplateDef {
        name,
        base_name: base.name.clone(),
        item_type: base.item_type.clone(),
        raw: raw_text,
    })
}

fn normalise_slots(slots: &mut Vec<AffixSlot>, limit: usize, pool: &BTreeMap<String, ModEntry>) {
    slots.truncate(limit);
    for slot in slots.iter_mut() {
        if slot.mod_id == "None" || pool.contains_key(&slot.mod_id) {
            continue;
        }
        if let Some((found_id, _)) = pool.iter().find(|(_, entry)| entry.affix == slot.mod_id) {
            slot.mod_id = found_id.clone();
        } else {
            "None".clone_into(&mut slot.mod_id);
        }
    }
    while slots.len() < limit {
        slots.push(AffixSlot {
            mod_id: "None".to_owned(),
            range: None,
        });
    }
}

fn craft_affixes(
    game: Game,
    base: &BaseItemDef,
    prefixes: &[AffixSlot],
    suffixes: &[AffixSlot],
    pool: &BTreeMap<String, ModEntry>,
    scalability: &ModScalability,
) -> CraftedResult {
    let mut name_prefix = String::new();
    let mut name_suffix = String::new();
    let mut req_level = base.req_level;
    let mut lines: Vec<CraftedLine> = Vec::new();
    let mut order_to_idx: HashMap<u64, usize> = HashMap::new();

    for slot in prefixes.iter().chain(suffixes.iter()) {
        let Some(entry) = pool.get(&slot.mod_id) else {
            continue;
        };
        let is_prefix = entry.kind.as_deref() == Some("Prefix");
        if is_prefix {
            name_prefix = format!("{} {name_prefix}", entry.affix);
        } else if entry.kind.as_deref() == Some("Suffix") {
            name_suffix = format!("{name_suffix} {}", entry.affix);
        }
        req_level = req_level.max(floor_u32(f64::from(entry.level) * 0.8));

        let range = slot.range.unwrap_or(0.5);
        for (i, raw_line) in entry.lines.iter().enumerate() {
            let rolled = apply_mod_range(raw_line, range, scalability);
            let order = entry.stat_order.get(i).copied().unwrap_or(f64::INFINITY);
            let order_key = order.to_bits();
            if let Some(&existing_idx) = order_to_idx.get(&order_key) {
                lines[existing_idx].line = combine_stat_lines(&lines[existing_idx].line, &rolled);
            } else {
                let source_index = lines.len();
                order_to_idx.insert(order_key, source_index);
                lines.push(CraftedLine {
                    line: rolled,
                    order,
                    is_prefix,
                    mod_tags: entry.mod_tags.clone(),
                    unscalable: game == Game::Poe2 && entry.unscalable,
                    source_index,
                });
            }
        }
    }

    lines.sort_by(|a, b| {
        a.order
            .total_cmp(&b.order)
            .then_with(|| a.source_index.cmp(&b.source_index))
    });
    CraftedResult {
        explicit_lines: lines,
        name_prefix,
        name_suffix,
        req_level,
    }
}

fn default_high_quality(game: Game, base: &BaseItemDef) -> Option<u32> {
    match game {
        Game::Poe1 => (base.armor.is_some()
            || base.weapon.is_some()
            || base.flask.is_some()
            || base.tincture.is_some())
        .then_some(20),
        Game::Poe2 => (base.quality.is_some() && base.item_type != "Charm").then_some(20),
    }
}
