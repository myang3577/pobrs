//! Base type detection and line-level item flags.

use super::bases::ItemBase;
use super::parse::Parser;
use super::types::{ItemInfluence, ItemModLine, ItemModTags, ItemRarity};

/// Mod tags that each catalyst scales (upstream `catalystTags`), by `AlternateQualityTypes.Id`.
const CATALYST_TAGS: [(&str, &[&str]); 12] = [
    ("JewelleryAttackQuality", &["attack"]),
    ("JewellerySpeedQuality_", &["speed"]),
    ("JewellerySufffixQuality", &["suffix"]),
    ("JewelleryResourceQuality", &["life", "mana", "resource"]),
    ("JewelleryCasterQuality", &["caster"]),
    (
        "JewelleryAttributeQuality",
        &["jewellery_attribute", "attribute"],
    ),
    (
        "JewelleryPhysicalChaosQuality",
        &["physical_damage", "chaos_damage"],
    ),
    (
        "JewelleryResistanceQuality",
        &["jewellery_resistance", "resistance"],
    ),
    ("JewelleryPrefixQuality", &["prefix"]),
    (
        "JewelleryDefensesQuality",
        &[
            "jewellery_defense",
            "defences",
            "armour",
            "evasion",
            "energyshield",
        ],
    ),
    (
        "JewelleryElementalQuality",
        &["jewellery_elemental", "elemental_damage"],
    ),
    ("JewelleryCriticalQuality", &["critical"]),
];

impl Parser<'_> {
    /// Returns the catalyst value multiplier for a mod line (`getCatalystScalar`).
    pub(super) fn catalyst_scalar(&self, tags: &ItemModTags) -> f64 {
        let Some(catalyst) = self.item.catalyst.as_deref() else {
            return 1.0;
        };
        let Some(&(_, catalyst_tags)) = CATALYST_TAGS.iter().find(|(id, _)| *id == catalyst) else {
            return 1.0;
        };
        if tags.unscalable || tags.tags.is_empty() {
            return 1.0;
        }
        let has = |name: &str| {
            tags.tags.iter().any(|t| t == name)
                || (name == "prefix" && tags.prefix)
                || (name == "suffix" && tags.suffix)
        };
        if catalyst_tags.iter().any(|name| has(name)) {
            let quality = self.item.catalyst_quality.unwrap_or(20);
            return f64::from(100 + quality) / 100.0;
        }
        1.0
    }

    /// Checks whether the line is a base type line. Base lines are not mods.
    pub(super) fn try_base_line(&mut self, text: &str, tags: &ItemModTags) -> bool {
        let rarity = self.item.rarity;
        let found = if self.base.is_none() && rarity.name_is_base() {
            self.magic_base_name()
        } else {
            None
        };
        let mut base_name = found
            .as_ref()
            .map_or_else(|| strip_quality_words(text), |(base, _, _)| base.clone());
        if base_name == "Two-Toned Boots" {
            "Two-Toned Boots (Armour/Energy Shield)".clone_into(&mut base_name);
        }
        if let Some(base) = self.options.get(&base_name).cloned() {
            if let Some((_, prefix, suffix)) = found {
                self.item.name_prefix = prefix;
                self.item.name_suffix = suffix;
            }
            self.apply_base(base, tags);
            return true;
        }
        self.heuristic_base(&base_name, rarity)
    }

    /// Matches a magic or normal item name to a base. Returns the base with its name prefix and
    /// suffix, and removes any parenthetical from the item name.
    fn magic_base_name(&mut self) -> Option<(String, String, String)> {
        let name = self.item.name.clone();
        let bases = &self.options;
        let found = if bases.get(&name).is_some() {
            Some((name.clone(), String::new(), String::new()))
        } else if let Some((base, start, end)) = bases.find_in_name(&name) {
            Some((
                base.name.clone(),
                name[..start].to_owned(),
                name[end..].to_owned(),
            ))
        } else {
            name.find("Two-Toned Boots").map(|start| {
                let end = start + "Two-Toned Boots".len();
                (
                    "Two-Toned Boots".to_owned(),
                    name[..start].to_owned(),
                    name[end..].to_owned(),
                )
            })
        };
        self.item.name = strip_parenthetical(&name);
        found
    }

    /// Without a base table, the first plain line after the name is the base.
    fn heuristic_base(&mut self, base_name: &str, rarity: ItemRarity) -> bool {
        if !self.options.is_empty() || self.heuristic_base_done {
            return false;
        }
        self.heuristic_base_done = true;
        self.item.base_name = Some(base_name.to_owned());
        if !rarity.name_is_base() {
            self.item.title = Some(self.item.name.clone());
        }
        true
    }

    fn apply_base(&mut self, base: ItemBase, tags: &ItemModTags) {
        let item = &mut self.item;
        if item.variant_selection.uses_variant_groups
            && !item.version_list.is_empty()
            && item.variant_selection.selected_version.is_none()
        {
            item.variant_selection.selected_version = u32::try_from(item.version_list.len()).ok();
        }
        let matches = if item.variant_selection.uses_variant_groups {
            item.mod_line_active(tags)
        } else {
            match (&tags.variant, item.selected_variant) {
                (Some(variants), Some(selected)) => variants.contains(&selected),
                _ => true,
            }
        };
        if !matches {
            return;
        }
        item.base_name = Some(base.name.clone());
        if !item.rarity.name_is_base() {
            item.title = Some(item.name.clone());
        }
        (item.str_req, item.dex_req, item.int_req) = (base.req_str, base.req_dex, base.req_int);
        if item.buff_mods.is_empty() {
            item.buff_mods = base
                .buff_lines
                .iter()
                .map(|line| ItemModLine {
                    raw: line.clone(),
                    text: line.clone(),
                    tags: ItemModTags::default(),
                    source: None,
                })
                .collect();
            self.pending_buff_lines.clone_from(&base.buff_lines);
        }
        self.base = Some(base);
    }

    /// Sets item flags from fixed line texts.
    pub(super) fn apply_text_flags(&mut self, tags: &ItemModTags, text: &str) {
        if tags.disabled {
            return;
        }
        let lower = text.to_lowercase();
        let item = &mut self.item;
        if lower == "implicit modifiers cannot be changed" {
            item.implicit_mods_locked = true;
        } else if lower.contains(" prefix modifier") && lower.contains(" allowed") {
            item.prefix_limit =
                Some(item.prefix_limit.unwrap_or(0) + limit_delta(&lower, "prefix"));
        } else if lower.contains(" suffix modifier") && lower.contains(" allowed") {
            item.suffix_limit =
                Some(item.suffix_limit.unwrap_or(0) + limit_delta(&lower, "suffix"));
        } else if lower.contains("can be anointed") {
            item.can_be_anointed = true;
        } else {
            apply_capability_flag(item, &lower);
        }
    }
}

/// Handles the remaining fixed texts (enchantment counts, crucible trees, influences).
fn apply_capability_flag(item: &mut super::types::ParsedItem, lower: &str) {
    match lower {
        "can have a second enchantment modifier"
        | "can have 1 additional enchantment modifiers" => {
            item.can_have_two_enchants = true;
        }
        "can have 2 additional enchantment modifiers" => {
            item.can_have_two_enchants = true;
            item.can_have_three_enchants = true;
        }
        "can have 3 additional enchantment modifiers" => {
            item.can_have_two_enchants = true;
            item.can_have_three_enchants = true;
            item.can_have_four_enchants = true;
        }
        "has elder, shaper and all conqueror influences" => {
            for influence in ItemInfluence::DEFAULT {
                if !item.influences.contains(&influence) {
                    item.influences.push(influence);
                }
            }
        }
        "has a crucible passive skill tree with only support passive skills" => {
            item.can_have_only_support_skills_crucible_tree = true;
        }
        "has a crucible passive skill tree" => item.can_have_shield_crucible_tree = true,
        "has a two handed sword crucible passive skill tree" => {
            item.can_have_two_handed_sword_crucible_tree = true;
        }
        _ if lower.contains("if the eater of worlds is dominant") => {
            item.can_have_eldritch_influence = true;
        }
        "cannot roll caster modifiers" => item.cannot_roll_tags.push("caster".to_owned()),
        "cannot roll attack modifiers" => item.cannot_roll_tags.push("attack".to_owned()),
        _ => {
            if let Some(damage) = lower
                .strip_prefix("cannot roll modifiers of non-")
                .and_then(|rest| rest.strip_suffix(" damage types"))
                .filter(|damage| DAMAGE_TYPES.contains(damage))
            {
                item.only_damage_types.push(damage.to_owned());
            }
        }
    }
}

/// The damage types of `Cannot roll Modifiers of Non-<type> Damage Types`.
const DAMAGE_TYPES: [&str; 5] = ["fire", "cold", "lightning", "chaos", "physical"];

/// `+N prefix modifiers allowed` minus `-N prefix modifiers allowed`.
fn limit_delta(lower: &str, kind: &str) -> i32 {
    let signed = |sign: char| {
        lower
            .match_indices(sign)
            .find_map(|(i, _)| {
                let rest = &lower[i + 1..];
                let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
                let tail = rest[digits..].strip_prefix(' ')?.strip_prefix(kind)?;
                tail.starts_with(" modifier")
                    .then(|| rest[..digits].parse::<i32>().ok())?
            })
            .unwrap_or(0)
    };
    signed('+') - signed('-')
}

/// Removes `Superior `, `Synthesised `, and `Vestigial ` prefixes, in that order.
fn strip_quality_words(text: &str) -> String {
    let text = text.strip_prefix("Superior ").unwrap_or(text);
    let text = text.strip_prefix("Synthesised ").unwrap_or(text);
    text.strip_prefix("Vestigial ").unwrap_or(text).to_owned()
}

/// Removes the first ` (` through the last `)` (`gsub(" %(.+%)", "")`).
pub(super) fn strip_parenthetical(name: &str) -> String {
    if let Some(open) = name.find(" (")
        && let Some(close) = name.rfind(')')
        && close > open + 2
    {
        return format!("{}{}", &name[..open], &name[close + 1..]);
    }
    name.to_owned()
}
