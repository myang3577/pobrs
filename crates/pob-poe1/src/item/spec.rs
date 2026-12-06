//! `Name: value` property lines of an item text.

use pob_core::item_variant::parse_group_selection;

use super::parse::{Parser, Stage};
use super::text::{spec_to_number, spec_to_u32};
use super::types::{ItemAffix, ItemSocketGroup, SocketColor};

/// Catalyst names in upstream order. The index plus one is the catalyst id.
pub(super) const CATALYST_LIST: [&str; 12] = [
    "Abrasive",
    "Accelerating",
    "Dextral",
    "Fertile",
    "Imbued",
    "Intrinsic",
    "Noxious",
    "Prismatic",
    "Sinistral",
    "Tempering",
    "Turbulent",
    "Unstable",
];

/// Catalyst descriptors in upstream order, used by `Quality (X Modifiers)`.
const CATALYST_DESCRIPTORS: [&str; 12] = [
    "Attack",
    "Speed",
    "Suffix",
    "Life and Mana",
    "Caster",
    "Attribute",
    "Physical and Chaos",
    "Resistance",
    "Prefix",
    "Defence",
    "Elemental",
    "Critical",
];

impl Parser<'_> {
    /// Handles a property line. Unknown properties may be explicit mods that contain a colon.
    pub(super) fn handle_spec(&mut self, name: &str, value: &str) {
        let name = if name == "Class:" {
            "Requires Class"
        } else {
            name
        };
        let handled = self.spec_identity(name, value)
            || self.spec_variant(name, value)
            || self.spec_defence(name, value)
            || self.spec_weapon(name, value)
            || self.spec_requirement(name, value)
            || self.spec_misc(name, value);
        let part_of_name = self.item.name.contains(name) && self.item.name.contains(value);
        if !handled && !part_of_name {
            // Anything else is an explicit with a colon in it, such as `Pure Talent: ...`.
            self.found_explicit = true;
            self.stage = Stage::Explicit;
        }
    }

    fn spec_identity(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        match name {
            "Unique ID" => item.unique_id = Some(value.to_owned()),
            "Item Level" => item.item_level = spec_to_u32(value),
            "Memory Strands" => item.memory_strands = spec_to_u32(value),
            "Requires Class" => item.class_restriction = Some(value.to_owned()),
            "Quality" => item.quality = spec_to_number(value).map(round_i32),
            "Sockets" => item.sockets = parse_sockets(value),
            "Talisman Tier" => item.talisman_tier = spec_to_u32(value),
            "League" => item.league = Some(value.to_owned()),
            "Source" => item.source = Some(value.to_owned()),
            "Note" => item.note = Some(value.to_owned()),
            "Crafted" => item.crafted = true,
            "Unreleased" => item.unreleased = value == "true",
            "Upgrade" => item.upgrade_paths.push(value.to_owned()),
            "Intangibility" => item.intangibility = spec_to_u32(value),
            _ => return self.spec_catalyst(name, value),
        }
        true
    }

    fn spec_catalyst(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        if let Some(descriptor) = name
            .strip_prefix("Quality (")
            .and_then(|rest| rest.strip_suffix(" Modifiers)"))
        {
            item.catalyst_quality = percent_digits(value);
            if let Some(i) = CATALYST_DESCRIPTORS.iter().position(|d| *d == descriptor) {
                item.catalyst = u32::try_from(i + 1).ok();
            }
            return true;
        }
        match name {
            "Catalyst" => {
                if let Some(i) = CATALYST_LIST.iter().position(|c| *c == value) {
                    item.catalyst = u32::try_from(i + 1).ok();
                }
            }
            "CatalystQuality" => item.catalyst_quality = spec_to_u32(value),
            _ => return false,
        }
        true
    }

    fn spec_variant(&mut self, name: &str, value: &str) -> bool {
        let item = &mut self.item;
        if let Some(slot) = alt_variant_slot(name, "Alt Variant") {
            item.has_alt_variant[slot] = true;
            item.selected_variant_alt[slot] = spec_to_u32(value);
            return true;
        }
        match name {
            "Version" => {
                item.version_list.push(value.to_owned());
                item.variant_selection.uses_variant_groups = true;
            }
            "Variant" => item.variant_list.push(variant_name(value)),
            "Has Alt Variant" => item.has_alt_variant[0] = true,
            "Has Alt Variant Two" => item.has_alt_variant[1] = true,
            "Has Alt Variant Three" => item.has_alt_variant[2] = true,
            "Has Alt Variant Four" => item.has_alt_variant[3] = true,
            "Has Alt Variant Five" => item.has_alt_variant[4] = true,
            "Selected Version" => {
                item.variant_selection.selected_version = spec_to_u32(value);
                item.variant_selection.uses_variant_groups = true;
            }
            "Selected Variant Group" => {
                if let Some((group, variant)) = parse_group_selection(value) {
                    item.variant_selection
                        .group_selections
                        .insert(group, variant);
                    item.variant_selection.uses_variant_groups = true;
                }
            }
            "Selected Variant" => item.selected_variant = spec_to_u32(value),
            "Selected Alt Variant" => item.selected_variant_alt[0] = spec_to_u32(value),
            "Selected Alt Variant Two" => item.selected_variant_alt[1] = spec_to_u32(value),
            "Selected Alt Variant Three" => item.selected_variant_alt[2] = spec_to_u32(value),
            "Selected Alt Variant Four" => item.selected_variant_alt[3] = spec_to_u32(value),
            "Selected Alt Variant Five" => item.selected_variant_alt[4] = spec_to_u32(value),
            "Allow Duplicate Variants" => item.allow_duplicate_variants = value == "true",
            // Old Watcher's Eye builds wrote a second line that must be skipped.
            "Has Variants" | "Selected Variants" => self.pos += 1,
            _ => {
                let Some(slot) = alt_variant_slot(name, "Selected Alt Variant") else {
                    return false;
                };
                item.selected_variant_alt[slot] = spec_to_u32(value);
            }
        }
        true
    }

    fn spec_defence(&mut self, name: &str, value: &str) -> bool {
        let number = spec_to_u32(value);
        match name {
            "Armour" => self.item.armour_base = number,
            "Evasion Rating" | "Evasion" => {
                if self.item.base_name.as_deref() == Some("Two-Toned Boots (Armour/Energy Shield)")
                {
                    self.set_two_toned("Two-Toned Boots (Armour/Evasion)");
                }
                self.item.evasion_base = number;
            }
            "Energy Shield" => {
                if self.item.base_name.as_deref() == Some("Two-Toned Boots (Armour/Evasion)") {
                    self.set_two_toned("Two-Toned Boots (Evasion/Energy Shield)");
                }
                self.item.energy_shield_base = number;
            }
            "Ward" => self.item.ward_base = number,
            "ArmourBasePercentile" => {
                self.item.armour_base_percentile = Some(spec_to_number(value).unwrap_or(0.0));
            }
            "EvasionBasePercentile" => {
                self.item.evasion_base_percentile = Some(spec_to_number(value).unwrap_or(0.0));
            }
            "EnergyShieldBasePercentile" => {
                self.item.energy_shield_base_percentile =
                    Some(spec_to_number(value).unwrap_or(0.0));
            }
            "WardBasePercentile" => {
                self.item.ward_base_percentile = Some(spec_to_number(value).unwrap_or(0.0));
            }
            _ => return false,
        }
        true
    }

    /// Upstream renames the Two-Toned Boots base when the second defence property appears.
    fn set_two_toned(&mut self, base_name: &str) {
        self.item.base_name = Some(base_name.to_owned());
        self.base = self
            .options
            .bases
            .get(base_name)
            .cloned()
            .or_else(|| self.base.take());
    }

    /// In-game weapon and shield properties. Upstream ignores them (`hidden_specs`).
    fn spec_weapon(&mut self, name: &str, value: &str) -> bool {
        match name {
            "Physical Damage" => {
                let (min, max) = value.split_once('-').unzip();
                self.item.weapon_phys_min = min.and_then(spec_to_u32);
                self.item.weapon_phys_max = max.and_then(spec_to_u32);
            }
            "Attacks per Second" => self.item.weapon_aps = spec_to_number(value),
            "Critical Strike Chance" => self.item.weapon_crit = spec_to_number(value),
            "Chance to Block" | "Block chance" => self.item.block_chance = spec_to_u32(value),
            "Critical Strike Range" | "Weapon Range" | "Elemental Damage" | "Chaos Damage" => {}
            _ => return false,
        }
        true
    }

    fn spec_requirement(&mut self, name: &str, value: &str) -> bool {
        match name {
            "Requires Level" | "LevelReq" => self.item.level_req = spec_to_u32(value),
            "Level" => self.imported_level_req = spec_to_u32(value),
            "Str" | "Strength" => self.item.str_req = spec_to_u32(value).unwrap_or(0),
            "Dex" | "Dexterity" => self.item.dex_req = spec_to_u32(value).unwrap_or(0),
            "Int" | "Intelligence" => self.item.int_req = spec_to_u32(value).unwrap_or(0),
            _ => return false,
        }
        true
    }

    fn spec_misc(&mut self, name: &str, value: &str) -> bool {
        match name {
            "Radius" if self.is_jewel() => {
                let label = value
                    .bytes()
                    .take_while(|b| b.is_ascii_alphabetic() || *b == b' ');
                self.item.jewel_radius_label = Some(label.map(char::from).collect());
            }
            "Limited to" if self.is_jewel() => self.item.limit = spec_to_u32(value),
            "Prefix" | "Suffix" => {
                let affix = parse_affix(value);
                if name == "Prefix" {
                    self.item.prefixes.push(affix);
                } else {
                    self.item.suffixes.push(affix);
                }
            }
            "Implicit\u{73}" => {
                self.implicit_lines = spec_to_u32(value).map_or(0, |n| n as usize);
                self.stage = Stage::Explicit;
            }
            "Scourge"
            | "Crucible"
            | "Implicit"
            | "Cluster Jewel Skill"
            | "Cluster Jewel Node Count" => {}
            _ => return false,
        }
        true
    }

    /// Jewel specs only apply to jewels. Without a base table the type is unknown.
    fn is_jewel(&self) -> bool {
        self.base
            .as_ref()
            .is_none_or(|base| base.item_type == "Jewel")
    }
}

fn round_i32(value: f64) -> i32 {
    // Quality is a small whole number in item text.
    #[expect(clippy::cast_possible_truncation, reason = "quality values are small")]
    let rounded = value.round() as i32;
    rounded
}

/// First digit run that is followed by `%` (`(%d+)%%`).
fn percent_digits(value: &str) -> Option<u32> {
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let run = bytes[i..].iter().take_while(|b| b.is_ascii_digit()).count();
        if run > 0 {
            if bytes.get(i + run) == Some(&b'%') {
                return value[i..i + run].parse().ok();
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

/// `Sockets: R-G R-B-W A`. Spaces split groups. Dashes link sockets.
fn parse_sockets(value: &str) -> Vec<ItemSocketGroup> {
    value
        .split(' ')
        .map(|group| ItemSocketGroup {
            sockets: group.chars().filter_map(SocketColor::from_char).collect(),
        })
        .filter(|group| !group.sockets.is_empty())
        .collect()
}

/// `{version}Name` keeps only the name (kept for old saves).
fn variant_name(value: &str) -> String {
    value
        .strip_prefix('{')
        .and_then(|rest| rest.split_once('}'))
        .filter(|(ver, name)| {
            !ver.is_empty()
                && !name.is_empty()
                && ver.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .map_or_else(|| value.to_owned(), |(_, name)| name.to_owned())
}

/// `Prefix: {fractured}{range:0.1}ModId`.
fn parse_affix(value: &str) -> ItemAffix {
    let (fractured, value) = match value.strip_prefix("{fractured}") {
        Some(rest) => (true, rest),
        None => (false, value),
    };
    let ranged = value
        .strip_prefix("{range:")
        .and_then(|rest| rest.split_once('}'));
    let (range_text, mod_id) = match ranged {
        Some((range, id)) => (Some(range), id),
        None => (None, value),
    };
    let range: Vec<f64> = match range_text {
        Some(text) => text
            .split(',')
            .filter_map(|v| v.trim().parse().ok())
            .collect(),
        None if mod_id != "None" => vec![super::tools::DEFAULT_ITEM_AFFIX_QUALITY],
        None => Vec::new(),
    };
    ItemAffix {
        mod_id: mod_id.to_owned(),
        range,
        fractured,
    }
}

pub(super) fn alt_variant_slot(name: &str, prefix: &str) -> Option<usize> {
    match name.strip_prefix(prefix)? {
        "" => Some(0),
        " 2" => Some(1),
        " 3" => Some(2),
        " 4" => Some(3),
        " 5" => Some(4),
        _ => None,
    }
}
