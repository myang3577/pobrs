//! Spec lines of item text, such as `Item Level: 82` or `Selected Variant: 2`.

use pob_core::item::variant::parse_group_selection;

use super::Parser;
use crate::item::spec::{
    parse_affix, parse_requirements, spec_damage_pairs, spec_number, spec_to_id, to_u32,
    to_u32_or_zero, to_usize,
};
use pob_data_gen::game_data::CatalystDef;

use crate::item::{Item, ItemState};

/// Spec name of the implicit line count. Written in two parts because the `typos` fixer rewrites
/// the whole word.
const IMPLICIT_COUNT_SPEC: &str = concat!("Implicit", "s");

/// Name suffixes of the five alternate variant specs.
const ALT_VARIANT_SUFFIXES: [&str; 5] = ["", " Two", " Three", " Four", " Five"];

/// Spec names that carry no data the parser keeps.
const IGNORED_SPECS: &[&str] = &[
    "Limited to",
    "Radius",
    "Source",
    "Note",
    "Upgrade",
    "Unreleased",
    "Implicit",
    "Chaos Damage",
    "Fire Damage",
    "Cold Damage",
    "Lightning Damage",
    "Critical Hit Range",
    "Weapon Range",
    "Reload Time",
];

impl Parser<'_, '_> {
    pub(super) fn apply_spec(&mut self, name: &str, value: &str) -> bool {
        self.apply_basic_spec(name, value)
            || self.apply_stat_spec(name, value)
            || self.apply_variant_spec(name, value)
            || self.apply_catalyst_spec(name, value)
            || IGNORED_SPECS.contains(&name)
    }

    fn apply_basic_spec(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        match name {
            "Item Level" => {
                item.item_level = spec_number(value).map(to_u32);
                self.item_level_seen = true;
            }
            "Quality" => item.quality = spec_number(value),
            "Sockets" => {
                // Each line adds sockets (`Item.lua:817`).
                item.sockets += u32::try_from(value.matches('S').count()).unwrap_or(0);
                item.jewel_sockets += u32::try_from(value.matches('J').count()).unwrap_or(0);
            }
            "Rune" => item.runes.push(value.to_owned()),
            "Spirit" => item.spirit = spec_number(value),
            "Charm Slots" => item.charm_slots = spec_number(value).map(to_u32),
            "LevelReq" | "Requires Level" => item.requirements.level = to_u32_or_zero(value),
            // Imported levels are not trusted, so they never replace a real requirement.
            "Level" if item.requirements.level == 0 => {
                item.requirements.level = to_u32_or_zero(value);
            }
            "Level" => {}
            "Requires" | "Requires Str" | "Requires Dex" | "Requires Int" => {
                parse_requirements(
                    &format!("{} {value}", name.trim_start_matches("Requires")),
                    &mut item.requirements,
                );
            }
            "Requires Class" | "Class" => item.class_restriction = Some(value.to_owned()),
            "League" => item.league = Some(value.to_owned()),
            "Unique ID" => item.unique_id = Some(value.to_owned()),
            "Crafted" => {
                item.states.insert(ItemState::Crafted);
            }
            IMPLICIT_COUNT_SPEC => {
                self.stage.on_implicit_count();
                self.implicit_count = Some(spec_number(value).map_or(0, to_usize));
            }
            "Prefix" => item.prefixes.push(parse_affix(value)),
            "Suffix" => item.suffixes.push(parse_affix(value)),
            _ => return false,
        }
        true
    }

    fn apply_catalyst_spec(&mut self, name: &str, value: &str) -> bool {
        let catalysts = self.data.map_or(&[][..], |data| data.catalysts.as_slice());
        let find = |matches: &dyn Fn(&CatalystDef) -> bool| {
            catalysts
                .iter()
                .find(|catalyst| matches(catalyst))
                .map(|catalyst| catalyst.id.clone())
        };
        let item = &mut self.item;
        if name.starts_with("Quality (") {
            if let Some(id) = find(&|c| c.quality_line == name) {
                item.catalyst = Some(id);
            }
            item.catalyst_quality = spec_number(value);
            return true;
        }
        match name {
            "Catalyst" => {
                if let Some(id) = find(&|c| c.name == value) {
                    item.catalyst = Some(id);
                }
            }
            "CatalystQuality" => item.catalyst_quality = spec_number(value),
            _ => return false,
        }
        true
    }

    fn apply_stat_spec(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        match name {
            "Armour" => item.defenses.armor = spec_number(value),
            "Evasion Rating" | "Evasion" => item.defenses.evasion = spec_number(value),
            "Energy Shield" => item.defenses.energy_shield = spec_number(value),
            "Ward" | "Runic Ward" => item.defenses.ward = spec_number(value),
            "Block Chance" | "Block chance" | "Chance to Block" => {
                item.block_chance = spec_number(value);
            }
            "Physical Damage" => item.weapon.physical = spec_damage_pairs(value).first().copied(),
            "Elemental Damage" => item.weapon.elemental = spec_damage_pairs(value),
            "Critical Hit Chance" => item.weapon.crit_chance = spec_number(value),
            "Attacks per Second" => item.weapon.attacks_per_second = spec_number(value),
            _ => return false,
        }
        true
    }

    fn apply_variant_spec(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        match name {
            "Variant" => {
                // Old items write `{id}name`. Keep the name.
                let name = value.rsplit_once('}').map_or(value, |(_, name)| name);
                item.variants.push(name.to_owned());
            }
            "Version" => item.versions.push(value.to_owned()),
            "Base Variant" => {
                item.base_variants.push(value.to_owned());
                item.selected_base.get_or_insert(1);
            }
            "Base Type Id" => match value.split_once('=') {
                Some((variant, id)) => {
                    if let Some(variant) = spec_to_id(variant) {
                        item.variant_base_ids.insert(variant, id.to_owned());
                    }
                }
                None => item.base_id = Some(value.to_owned()),
            },
            "Selected Variant" => item.selected_variant = spec_number(value).map(to_u32),
            "Allow Duplicate Variants" => item.allow_duplicate_variants = value == "true",
            "Selected Version" => item.variant_selection.selected_version = spec_to_id(value),
            "Selected Base Variant" => item.selected_base = spec_to_id(value),
            "Selected Variant Group" => {
                if let Some((group, variant)) = parse_group_selection(value) {
                    item.variant_selection
                        .group_selections
                        .insert(group, variant);
                }
            }
            _ => return Self::apply_alt_variant_spec(item, name, value),
        }
        true
    }

    /// `Has Alt Variant` and `Selected Alt Variant`, with the `Two` to `Five` forms.
    fn apply_alt_variant_spec(item: &mut Item, name: &str, value: &str) -> bool {
        let alt_index = |prefix: &str| {
            let suffix = name.strip_prefix(prefix)?;
            ALT_VARIANT_SUFFIXES
                .iter()
                .position(|s| *s == suffix)
                .or_else(|| {
                    suffix
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (2..=5).contains(n))
                        .map(|n| n - 1)
                })
        };
        if let Some(i) = alt_index("Has Alt Variant") {
            item.has_alt_variant[i] = true;
        } else if let Some(i) = alt_index("Alt Variant") {
            item.has_alt_variant[i] = true;
            if let Some(id) = spec_number(value).map(to_u32) {
                item.selected_variant_alt[i] = Some(id);
            }
        } else if let Some(i) = alt_index("Selected Alt Variant") {
            if let Some(id) = spec_number(value).map(to_u32) {
                item.selected_variant_alt[i] = Some(id);
            }
        } else {
            return false;
        }
        true
    }
}
