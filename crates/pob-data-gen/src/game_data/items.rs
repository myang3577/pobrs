//! Base item types of a game data bundle, and the weapon types of their item types.

use std::collections::{BTreeMap, HashMap};

use pob_core::Game;
use pob_core::mod_db::ModFlags;
use serde::{Deserialize, Serialize};

/// Weapon base statistics. Absent damage types are `0`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeaponStats {
    /// Minimum physical damage.
    pub phys_min: f64,
    /// Maximum physical damage.
    pub phys_max: f64,
    /// Minimum fire damage (`PoE 2`).
    pub fire_min: f64,
    /// Maximum fire damage (`PoE 2`).
    pub fire_max: f64,
    /// Minimum cold damage (`PoE 2`).
    pub cold_min: f64,
    /// Maximum cold damage (`PoE 2`).
    pub cold_max: f64,
    /// Minimum lightning damage (`PoE 2`).
    pub lightning_min: f64,
    /// Maximum lightning damage (`PoE 2`).
    pub lightning_max: f64,
    /// Minimum chaos damage (`PoE 2`).
    pub chaos_min: f64,
    /// Maximum chaos damage (`PoE 2`).
    pub chaos_max: f64,
    /// Base critical strike chance in percent.
    pub crit_chance_base: f64,
    /// Base attacks per second.
    pub attack_rate_base: f64,
    /// Weapon range.
    pub range: f64,
    /// Base reload time in seconds (`PoE 2` crossbows).
    pub reload_time_base: Option<f64>,
}

/// Armor base statistics.
///
/// `PoE 1` bases roll between a minimum and maximum. `PoE 2` bases have one fixed value, which the
/// exporter writes to both the minimum and the maximum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArmorStats {
    /// Minimum base armor.
    #[serde(rename = "armour_min")]
    pub armor_min: f64,
    /// Maximum base armor.
    #[serde(rename = "armour_max")]
    pub armor_max: f64,
    /// Minimum base evasion.
    pub evasion_min: f64,
    /// Maximum base evasion.
    pub evasion_max: f64,
    /// Minimum base energy shield.
    pub energy_shield_min: f64,
    /// Maximum base energy shield.
    pub energy_shield_max: f64,
    /// Minimum base ward.
    pub ward_min: f64,
    /// Maximum base ward.
    pub ward_max: f64,
    /// Base block chance in percent.
    pub block_chance: f64,
    /// Movement speed penalty in percent.
    pub movement_penalty: f64,
}

/// Flask and charm base statistics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlaskStats {
    /// Life recovered.
    pub life: f64,
    /// Mana recovered.
    pub mana: f64,
    /// Effect duration in seconds.
    pub duration: f64,
    /// Charges used per activation.
    pub charges_used: f64,
    /// Maximum charges.
    pub charges_max: f64,
    /// Buff lines the flask or charm grants.
    pub buff: Vec<String>,
}

/// Tincture base statistics (`PoE 1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TinctureStats {
    /// Mana burn rate.
    pub mana_burn: f64,
    /// Cooldown in seconds.
    pub cooldown: f64,
}

/// A base item type, for example `Rusted Sword`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BaseItemDef {
    /// Base name. Several `PoE 2` bases can share a name.
    pub name: String,
    /// Upstream metadata path. Unique in a bundle.
    pub base_id: Option<String>,
    /// Item class, for example `One Handed Sword`.
    pub item_type: String,
    /// Item sub type, for example `Armour`.
    pub sub_type: Option<String>,
    /// Maximum number of sockets.
    pub socket_limit: Option<u32>,
    /// Sorted item tags.
    pub tags: Vec<String>,
    /// `PoE` 1 influence tag map (for example `shaper -> ring_shaper`).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub influence_tags: BTreeMap<String, String>,
    /// Implicit modifier text. Lines are separated by `\n`.
    pub implicit: Option<String>,
    /// Mod tags of each implicit line, used by catalyst scaling. One list per implicit line.
    pub implicit_mod_types: Vec<Vec<String>>,
    /// Spirit the base grants (`PoE 2` scepters).
    #[serde(default)]
    pub spirit: Option<f64>,
    /// Charm slots the base grants (`PoE 2` belts).
    #[serde(default)]
    pub charm_limit: Option<u32>,
    /// Base quality in percent (`PoE 2`).
    #[serde(default)]
    pub quality: Option<f64>,
    /// Required character level.
    pub req_level: u32,
    /// Required strength.
    pub req_str: u32,
    /// Required dexterity.
    pub req_dex: u32,
    /// Required intelligence.
    pub req_int: u32,
    /// True when upstream hides the base from item selection.
    pub hidden: bool,
    /// True when the skills that items of the base grant reserve nothing
    /// (`grantedSkillsHaveNoReservation`, `PoE 2` amulets).
    pub granted_skills_have_no_reservation: bool,
    /// Weapon statistics.
    pub weapon: Option<WeaponStats>,
    /// Armor statistics.
    #[serde(rename = "armour")]
    pub armor: Option<ArmorStats>,
    /// Flask statistics.
    pub flask: Option<FlaskStats>,
    /// Charm statistics (`PoE 2`).
    pub charm: Option<FlaskStats>,
    /// Tincture statistics (`PoE 1`).
    pub tincture: Option<TinctureStats>,
    /// Flavour text of the base, such as a Talisman (`PoE 1`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flavour_text: Vec<String>,
}

impl BaseItemDef {
    /// Returns `true` when this base comes before `other` as the default of a shared name. Visible
    /// bases come first, then the lowest required level, then the lowest id.
    pub(super) fn is_default_over(&self, other: &Self) -> bool {
        let order = |base: &Self| (base.hidden, base.req_level.max(1));
        (order(self), &self.base_id) < (order(other), &other.base_id)
    }
}

/// Maps each base name to the positions of its bases, with the default base first. Returns an error
/// when two bases share the name and the id, or share only the name in `PoE 1`.
pub(super) fn index_bases(
    game: Game,
    bases: &[BaseItemDef],
) -> Result<HashMap<String, Vec<usize>>, String> {
    let mut index: HashMap<String, Vec<usize>> = HashMap::with_capacity(bases.len());
    for (position, base) in bases.iter().enumerate() {
        let same_name = index.entry(base.name.clone()).or_default();
        if same_name
            .iter()
            .any(|&other| game == Game::Poe1 || bases[other].base_id == base.base_id)
        {
            return Err(format!("duplicate base item {}", base.name));
        }
        let at = same_name.partition_point(|&other| bases[other].is_default_over(base));
        same_name.insert(at, position);
    }
    Ok(index)
}

/// Base names indexed by their first two bytes, including old names from `renamed_bases`. The
/// calculation of each build searches the names of its magic items.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct BaseNames(HashMap<[u8; 2], Vec<String>>);

impl BaseNames {
    pub(super) fn new<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        let mut starts: HashMap<[u8; 2], Vec<String>> = HashMap::new();
        for name in names {
            if let Some(start) = name.as_bytes().first_chunk() {
                starts.entry(*start).or_default().push(name.to_owned());
            }
        }
        for entries in starts.values_mut() {
            entries.sort();
        }
        Self(starts)
    }

    /// The longest base name that `text` contains.
    pub(super) fn longest_in<'a>(&'a self, text: &str) -> Option<&'a str> {
        let bytes = text.as_bytes();
        (0..bytes.len())
            .flat_map(|at| {
                let rest = &bytes[at..];
                let names = rest.first_chunk().and_then(|start| self.0.get(start));
                names
                    .into_iter()
                    .flatten()
                    .map(String::as_str)
                    .filter(move |name| rest.starts_with(name.as_bytes()))
            })
            .max_by_key(|name| name.len())
    }
}
/// Upstream stat order keyed by modifier text, before and after number normalization.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlannerModOrder {
    /// Text with its numbers and ranges.
    pub exact: BTreeMap<String, f64>,
    /// Text with numbers and ranges replaced by `#`.
    #[serde(rename = "normalised")]
    pub normalized: BTreeMap<String, f64>,
}

/// A weapon type of `data.weaponTypeInfo`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponTypeDef {
    /// Upstream `ModFlag` name of the type, for example `Sword`.
    pub flag: String,
    /// Whether the weapon takes one hand, from the `onehand` and `twohand` tags of its bases.
    pub one_hand: bool,
    /// Whether the weapon is a melee weapon.
    pub melee: bool,
    /// Type name of the item tooltip when it differs from the item type, for example
    /// `Quarterstaff`.
    pub label: Option<String>,
}

impl WeaponTypeDef {
    /// The `ModFlag` of the type. The bundle check makes sure that `flag` names one.
    #[must_use]
    pub fn mod_flag(&self, game: Game) -> ModFlags {
        ModFlags::from_upstream_name(game, &self.flag).unwrap_or(ModFlags::NONE)
    }
}

/// Checks that each weapon type names a `ModFlag` of `game`.
pub(super) fn check_weapon_types(
    game: Game,
    types: &BTreeMap<String, WeaponTypeDef>,
) -> Result<(), String> {
    for (item_type, def) in types {
        if ModFlags::from_upstream_name(game, &def.flag).is_none() {
            return Err(format!(
                "weapon type {item_type} has the unknown flag {}",
                def.flag
            ));
        }
    }
    Ok(())
}
