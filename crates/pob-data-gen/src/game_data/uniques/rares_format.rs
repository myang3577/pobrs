//! Text formatting, local defence/spirit/socket computation, and range evaluation for rare item
//! templates (`Item:BuildRaw` + `itemLib.applyRange`).

use pob_core::Game;

use super::range::{floor_u32, lua_round_u32};
use super::rares::{AffixSlot, CraftedLine, CraftedResult, INFLUENCE_LINES, ParsedRare, Rarity};
use super::text::{BaseIndex, strip_brace_tags};
use crate::game_data::{ArmorStats, BaseItemDef};

/// Formats a crafted rare or magic item into `PoB` item text (`Item:BuildRaw`).
pub(super) fn build_rare_raw(
    game: Game,
    base: &BaseItemDef,
    bases: &BaseIndex<'_>,
    parsed: &ParsedRare,
    crafted: &CraftedResult,
    quality: Option<u32>,
) -> String {
    let mut out: Vec<String> = Vec::new();
    append_rare_header(game, base, bases, parsed, crafted, quality, &mut out);
    append_rare_affixes_and_meta(game, base, parsed, crafted, quality, &mut out);
    out.push(format!("Implicits: {}", parsed.implicit_lines.len()));
    out.extend(parsed.implicit_lines.iter().cloned());
    for line in &crafted.explicit_lines {
        out.push(format_crafted_line(line));
    }
    out.extend(parsed.custom_explicit_lines.iter().cloned());
    out.join("\n")
}

fn append_rare_header(
    game: Game,
    base: &BaseItemDef,
    bases: &BaseIndex<'_>,
    parsed: &ParsedRare,
    crafted: &CraftedResult,
    quality: Option<u32>,
    out: &mut Vec<String>,
) {
    out.push(match parsed.rarity {
        Rarity::Rare => "Rarity: RARE".to_owned(),
        Rarity::Magic => "Rarity: MAGIC".to_owned(),
    });
    if let Some(title) = &parsed.title {
        out.push(title.clone());
        out.push(base.name.clone());
    } else {
        out.push(format!(
            "{}{}{}",
            crafted.name_prefix, base.name, crafted.name_suffix
        ));
    }
    if game == Game::Poe2 {
        append_poe2_base_headers(base, bases, parsed, &crafted.explicit_lines, out);
    }
    if let Some(armour) = &base.armor {
        append_armour_lines(
            game,
            armour,
            quality.unwrap_or(0),
            &crafted.explicit_lines,
            out,
        );
    }
    if game == Game::Poe1 {
        for (enabled, label) in parsed.influences.iter().zip(INFLUENCE_LINES) {
            if *enabled {
                out.push(label.to_owned());
            }
        }
    }
}

fn append_poe2_base_headers(
    base: &BaseItemDef,
    bases: &BaseIndex<'_>,
    parsed: &ParsedRare,
    explicit_lines: &[CraftedLine],
    out: &mut Vec<String>,
) {
    if let Some(base_id) = &base.base_id
        && bases.all_by_name(&base.name).len() > 1
    {
        out.push(format!("Base Type Id: {base_id}"));
    }
    if let Some(base_charm) = base.charm_limit {
        let charm_slots = base_charm + implicit_charm_slots(&parsed.implicit_lines);
        out.push(format!("Charm Slots: {charm_slots}"));
    }
    if let Some(base_spirit) = base.spirit {
        let spirit = calc_spirit(base_spirit, explicit_lines);
        out.push(format!("Spirit: {spirit}"));
    }
}

fn append_rare_affixes_and_meta(
    game: Game,
    base: &BaseItemDef,
    parsed: &ParsedRare,
    crafted: &CraftedResult,
    quality: Option<u32>,
    out: &mut Vec<String>,
) {
    out.push("Crafted: true".to_owned());
    for slot in &parsed.prefixes {
        out.push(format_affix_slot("Prefix", slot));
    }
    for slot in &parsed.suffixes {
        out.push(format_affix_slot("Suffix", slot));
    }
    if !parsed.variants.is_empty() {
        for variant in &parsed.variants {
            out.push(format!("Variant: {variant}"));
        }
        let selected = parsed
            .selected_variant
            .unwrap_or(parsed.variants.len())
            .min(parsed.variants.len());
        out.push(format!("Selected Variant: {selected}"));
    }
    if let Some(q) = quality {
        out.push(format!("Quality: {q}"));
    }
    if game == Game::Poe1
        && let Some(sockets) = build_poe1_sockets(base, &parsed.implicit_lines)
    {
        out.push(format!("Sockets: {sockets}"));
    }
    if game == Game::Poe2 || crafted.req_level > 0 {
        out.push(format!("LevelReq: {}", crafted.req_level));
    }
    if let Some(radius) = &parsed.radius {
        out.push(format!("Radius: {radius}"));
    }
}

/// Scans implicit lines for positive Heist affix-limit bonuses and Astrolabe's all-influences mod.
pub(super) fn scan_implicit_item_flags(implicits: &[String]) -> (usize, usize, bool) {
    let mut prefix_bonus = 0_usize;
    let mut suffix_bonus = 0_usize;
    let mut all_influences = false;
    for line in implicits {
        let stripped = strip_brace_tags(line);
        let text = stripped.trim();
        if text == "Has Elder, Shaper and all Conqueror Influences" {
            all_influences = true;
        } else if let Some(rest) = text.strip_prefix('+')
            && let Some((num_s, tail)) = rest.split_once(' ')
            && let Ok(n) = num_s.parse::<usize>()
        {
            if tail == "Prefix Modifier allowed" || tail == "Prefix Modifiers allowed" {
                prefix_bonus += n;
            } else if tail == "Suffix Modifier allowed" || tail == "Suffix Modifiers allowed" {
                suffix_bonus += n;
            }
        }
    }
    (prefix_bonus, suffix_bonus, all_influences)
}

fn implicit_charm_slots(implicits: &[String]) -> u32 {
    let mut bonus = 0_u32;
    for line in implicits {
        let stripped = strip_brace_tags(line);
        let text = stripped.trim();
        if let Some(after) = text.strip_prefix("Has ")
            && let Some(val_part) = after
                .strip_suffix(" Charm Slot")
                .or_else(|| after.strip_suffix(" Charm Slots"))
        {
            if let Some(inner) = val_part.strip_prefix('(').and_then(|s| s.strip_suffix(')'))
                && let Some((min_s, max_s)) = inner.split_once('-')
                && let (Ok(min), Ok(max)) = (min_s.parse::<f64>(), max_s.parse::<f64>())
            {
                bonus += floor_u32(f64::midpoint(min, max));
            } else if let Ok(n) = val_part.parse::<u32>() {
                bonus += n;
            }
        }
    }
    bonus
}

fn build_poe1_sockets(base: &BaseItemDef, implicits: &[String]) -> Option<String> {
    let mut count = base
        .socket_limit
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(0);
    let mut abyssal = 0_usize;
    for line in implicits {
        let stripped = strip_brace_tags(line);
        let text = stripped.trim();
        if let Some(after) = text.strip_prefix("Has ") {
            if let Some(n_s) = after
                .strip_suffix(" Abyssal Socket")
                .or_else(|| after.strip_suffix(" Abyssal Sockets"))
                && let Ok(n) = n_s.parse::<usize>()
            {
                abyssal += n;
            } else if let Some(n_s) = after
                .strip_suffix(" Socket")
                .or_else(|| after.strip_suffix(" Sockets"))
                && let Ok(n) = n_s.parse::<usize>()
            {
                count = count.max(n);
            }
        }
    }
    if count == 0 && abyssal == 0 {
        return None;
    }
    let color = default_socket_color(base);
    let mut groups: Vec<String> = Vec::new();
    if count > 0 {
        groups.push(
            std::iter::repeat_n(color, count)
                .collect::<Vec<_>>()
                .join("-"),
        );
    }
    for _ in 0..abyssal {
        groups.push("A".to_owned());
    }
    Some(groups.join(" "))
}

fn format_affix_slot(kind: &str, slot: &AffixSlot) -> String {
    match slot.range {
        Some(range) => format!(
            "{kind}: {{range:{}}}{}",
            format_range_num(range),
            slot.mod_id
        ),
        None => format!("{kind}: {}", slot.mod_id),
    }
}

fn format_range_num(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    let text = format!("{rounded:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn format_crafted_line(line: &CraftedLine) -> String {
    let mut prefix = String::new();
    if !line.mod_tags.is_empty() {
        prefix.push_str("{tags:");
        prefix.push_str(&line.mod_tags.join(","));
        prefix.push('}');
    }
    if line.unscalable {
        prefix.push_str("{unscalable}");
    }
    if line.is_prefix {
        prefix.push_str("{prefix}");
    } else {
        prefix.push_str("{suffix}");
    }
    format!("{prefix}{}", line.line)
}

fn default_socket_color(base: &BaseItemDef) -> &'static str {
    let max_req = base.req_str.max(base.req_dex).max(base.req_int);
    if max_req == base.req_dex {
        "G"
    } else if max_req == base.req_int {
        "B"
    } else {
        "R"
    }
}

#[derive(Default)]
struct LocalDefences {
    armour_flat: f64,
    evasion_flat: f64,
    es_flat: f64,
    ward_flat: f64,
    spirit_flat: f64,
    armour_inc: f64,
    evasion_inc: f64,
    es_inc: f64,
    ward_inc: f64,
    spirit_inc: f64,
}

fn parse_local_defences(lines: &[CraftedLine]) -> LocalDefences {
    let mut def = LocalDefences::default();
    for item in lines {
        let text = item.line.as_str();
        if let Some(val) = text
            .strip_prefix('+')
            .and_then(|s| s.strip_suffix(" to Armour"))
        {
            def.armour_flat += val.parse::<f64>().unwrap_or(0.0);
        } else if let Some(val) = text
            .strip_prefix('+')
            .and_then(|s| s.strip_suffix(" to Evasion Rating"))
        {
            def.evasion_flat += val.parse::<f64>().unwrap_or(0.0);
        } else if let Some(val) = text
            .strip_prefix('+')
            .and_then(|s| s.strip_suffix(" to maximum Energy Shield"))
        {
            def.es_flat += val.parse::<f64>().unwrap_or(0.0);
        } else if let Some(val) = text
            .strip_prefix('+')
            .and_then(|s| s.strip_suffix(" to Ward"))
        {
            def.ward_flat += val.parse::<f64>().unwrap_or(0.0);
        } else if let Some(val) = text
            .strip_prefix('+')
            .and_then(|s| s.strip_suffix(" to Spirit"))
        {
            def.spirit_flat += val.parse::<f64>().unwrap_or(0.0);
        } else if let Some((num_s, rest)) = text.split_once("% increased ")
            && let Ok(val) = num_s.parse::<f64>()
        {
            match rest {
                "Armour" => def.armour_inc += val,
                "Evasion Rating" => def.evasion_inc += val,
                "Energy Shield" => def.es_inc += val,
                "Ward" => def.ward_inc += val,
                "Armour and Evasion" => {
                    def.armour_inc += val;
                    def.evasion_inc += val;
                }
                "Armour and Energy Shield" => {
                    def.armour_inc += val;
                    def.es_inc += val;
                }
                "Evasion and Energy Shield" => {
                    def.evasion_inc += val;
                    def.es_inc += val;
                }
                "Spirit" => def.spirit_inc += val,
                _ => {}
            }
        }
    }
    def
}

fn calc_spirit(base_spirit: f64, lines: &[CraftedLine]) -> u32 {
    let def = parse_local_defences(lines);
    lua_round_u32((base_spirit + def.spirit_flat) * (1.0 + def.spirit_inc / 100.0))
}

fn append_armour_lines(
    game: Game,
    armour: &ArmorStats,
    quality: u32,
    lines: &[CraftedLine],
    out: &mut Vec<String>,
) {
    let def = parse_local_defences(lines);
    let q_mult = 1.0 + f64::from(quality) / 100.0;
    let stats = [
        (
            "Armour",
            "ArmourBasePercentile",
            armour.armor_max,
            def.armour_flat,
            def.armour_inc,
        ),
        (
            "Evasion",
            "EvasionBasePercentile",
            armour.evasion_max,
            def.evasion_flat,
            def.evasion_inc,
        ),
        (
            "Energy Shield",
            "EnergyShieldBasePercentile",
            armour.energy_shield_max,
            def.es_flat,
            def.es_inc,
        ),
        (
            if game == Game::Poe2 {
                "Runic Ward"
            } else {
                "Ward"
            },
            "WardBasePercentile",
            armour.ward_max,
            def.ward_flat,
            def.ward_inc,
        ),
    ];
    for (label, pct_label, base_val, flat, inc) in stats {
        let total = lua_round_u32((base_val + flat) * (1.0 + inc / 100.0) * q_mult);
        if total > 0 {
            out.push(format!("{label}: {total}"));
            if game == Game::Poe1 {
                out.push(format!("{pct_label}: 1"));
            }
        }
    }
}
