//! Base item and unique item lists for the item creator.

use pob_data_gen::game_data::{
    BaseItemDef, GameDataBundle, RareTemplateDef, RuneDef, RuneSlotMods, SHIELD_TYPES,
    UniqueItemDef, WeaponTypeDef,
};

use super::BuildState;
use super::items::variant_base_lines;
use pob_core::Game;

/// A base item that a user can pick to start a new item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseItemOption {
    /// Base name, for example `Steel Ring`.
    pub name: String,
    /// Name to show. It is unique: `Shrine Sceptre (Purity of Fire)` when several bases share
    /// the name.
    pub label: String,
    /// Implicit modifiers and flask or charm effects for the Craft Item filter.
    pub search_text: String,
    /// Upstream metadata path of the base, which keys the item art.
    pub base_id: Option<String>,
    /// Whether another base has the same name, so that item text must give the `base_id`.
    pub shares_name: bool,
    /// Item class, for example `Ring` or `One Handed Sword`.
    pub item_type: String,
    /// Item sub type, for example `Armour`.
    pub sub_type: Option<String>,
    /// Required character level.
    pub req_level: u32,
    /// Primary equipment slot of the item class. Absent for items that have no equipment slot,
    /// such as jewels.
    pub default_slot: Option<String>,
    /// Item text lines of a new item, after the base name: the quality, the `PoE` 2 sockets and
    /// jewel radius, and the implicit modifiers.
    pub lines: Vec<String>,
}

/// A unique item that a user can pick to equip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UniqueItemOption {
    /// The unique item.
    pub item: UniqueItemDef,
    /// Upstream metadata path of the item's base, when the game data has it.
    pub base_id: Option<String>,
    /// Subtype of the item's base, such as `Life` or `Mana` for flasks.
    pub sub_type: Option<String>,
    /// The lines of the text that give the base of a variant, when the variants have different
    /// bases.
    pub base_lines: Vec<String>,
    /// Primary equipment slot of the item class. Absent for items that have no equipment slot.
    pub default_slot: Option<String>,
    /// The weapon type of the item type (`data.weaponTypeInfo`). Absent for other item types.
    pub weapon_type: Option<WeaponTypeDef>,
}

/// A template of a rare item that a user can pick to equip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RareItemOption {
    /// The template.
    pub item: RareTemplateDef,
    /// Upstream metadata path of the item's base, when the game data has it.
    pub base_id: Option<String>,
    /// Subtype of the item's base, such as `Life` or `Mana` for flasks.
    pub sub_type: Option<String>,
    /// Primary equipment slot of the item class. Absent for items that have no equipment slot.
    pub default_slot: Option<String>,
    /// The weapon type of the item type (`data.weaponTypeInfo`). Absent for other item types.
    pub weapon_type: Option<WeaponTypeDef>,
}

/// Modifier lines that one `PoE` 2 rune or soul core grants in one item type slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuneSlotOption {
    /// Item type the lines apply to, for example `weapon`, `armour`, `caster`, or `boots`.
    pub slot: String,
    /// Augment type: `Rune` or `SoulCore`.
    pub kind: String,
    /// Modifier lines granted in this slot.
    pub lines: Vec<String>,
    /// Modifier lines granted when bonded modifiers are active.
    pub bonded: Vec<String>,
}

/// A `PoE` 2 rune or soul core that a user can socket into compatible gear.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuneOption {
    /// Rune name, for example `Desert Rune`.
    pub name: String,
    /// Base item metadata path, which keys the item art.
    pub base_id: String,
    /// Slot-specific modifier definitions.
    pub slots: Vec<RuneSlotOption>,
}

/// Returns the Wickerman slot of a `PoE` 1 Viscera base from its `viscera_*` tag.
fn viscera_slot(base: &BaseItemDef) -> Option<&'static str> {
    if base.tags.iter().any(|tag| tag == "viscera_head") {
        Some("Head")
    } else if base.tags.iter().any(|tag| tag == "viscera_body") {
        Some("Body")
    } else if base.tags.iter().any(|tag| tag == "viscera_arm") {
        Some("Arm")
    } else if base.tags.iter().any(|tag| tag == "viscera_leg") {
        Some("Leg")
    } else {
        None
    }
}

/// Returns the primary equipment slot of an item class, using `base` for Viscera and limbs and
/// the weapon types of `data`.
pub(crate) fn default_slot_for_base(
    item_type: &str,
    base: Option<&BaseItemDef>,
    data: Option<&GameDataBundle>,
) -> Option<&'static str> {
    if item_type == "Viscera" {
        return base.and_then(viscera_slot);
    }
    if item_type == "Transcendent Limb" {
        return match base.and_then(|base| base.sub_type.as_deref()) {
            Some("Transcendent Arm") => Some("Arm 1"),
            Some("Transcendent Leg") => Some("Leg 1"),
            _ => None,
        };
    }
    default_slot(item_type, takes_main_hand(item_type, base, data))
}

/// Whether the main hand takes an item of `item_type` and `base`: a weapon type of `data`, or a
/// base with the `onehand` or `twohand` tag. `PoE` 2 sceptres have a hand tag but no weapon type
/// (upstream `ItemsTab:IsItemValidForSlot`, `Item:GetPrimarySlot`).
pub(crate) fn takes_main_hand(
    item_type: &str,
    base: Option<&BaseItemDef>,
    data: Option<&GameDataBundle>,
) -> bool {
    data.is_some_and(|data| data.weapon_type(item_type).is_some())
        || base.is_some_and(|base| {
            base.tags
                .iter()
                .any(|tag| matches!(tag.as_str(), "onehand" | "twohand"))
        })
}

/// Returns the primary equipment slot of an item class in `PoE` 1 and `PoE` 2. `main_hand` tells
/// an item that the main hand takes.
fn default_slot(item_type: &str, main_hand: bool) -> Option<&'static str> {
    if main_hand {
        return Some("Weapon 1");
    }
    let slot = match item_type {
        "Body Armour" => "Body Armour",
        "Helmet" => "Helmet",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Belt" => "Belt",
        "Amulet" => "Amulet",
        "Ring" => "Ring 1",
        "Flask" | "Tincture" => "Flask 1",
        "Charm" => "Charm 1",
        "Prospero's Coin" => "Prospero's Coin 1",
        "Graft" => "Graft 1",
        "Quiver" | "Focus" => "Weapon 2",
        shield if SHIELD_TYPES.contains(&shield) => "Weapon 2",
        _ => return None,
    };
    Some(slot)
}

/// Returns text that tells `base` apart from the other `visible` bases with its name: an implicit
/// line, the required level, or the position in `same_name`.
fn distinction(
    base: &BaseItemDef,
    visible: &[&&BaseItemDef],
    same_name: &[&BaseItemDef],
) -> String {
    let others = || visible.iter().filter(|other| other.base_id != base.base_id);
    let implicit = |base: &BaseItemDef, index: usize| {
        let text = base.implicit.as_deref().unwrap_or_default();
        text.lines().nth(index).map(str::to_owned)
    };
    let own_line = base
        .implicit
        .iter()
        .flat_map(|text| text.lines())
        .enumerate()
        .find(|&(index, line)| {
            others().all(|other| implicit(other, index).as_deref() != Some(line))
        });
    if let Some((_, line)) = own_line {
        let skill = line
            .strip_prefix("Grants Skill: Level (")
            .and_then(|rest| rest.split_once(") "));
        return skill.map_or(line, |(_, name)| name).to_owned();
    }
    if others().all(|other| other.req_level != base.req_level) {
        return format!("Level {}", base.req_level.max(1));
    }
    let position = same_name
        .iter()
        .position(|other| other.base_id == base.base_id);
    format!("#{}", position.map_or(1, |index| index + 1))
}

/// Number of rune sockets of a new item. Only armor and martial or caster weapons have them.
fn rune_sockets(game: Game, base: &BaseItemDef) -> usize {
    let takes_runes = base.weapon.is_some()
        || base.armor.is_some()
        || base
            .tags
            .iter()
            .any(|tag| matches!(tag.as_str(), "wand" | "staff" | "sceptre"));
    let limit = base
        .socket_limit
        .filter(|_| game == Game::Poe2 && takes_runes);
    limit.map_or(0, |limit| limit as usize)
}

/// The quality of a new item of `base`: the quality that `CraftItem` gives it and that
/// `Item:NormaliseQuality` raises to 20. `None` for a base without quality.
fn new_item_quality(game: Game, base: &BaseItemDef) -> Option<u32> {
    match game {
        Game::Poe1 => {
            let no_quality = matches!(
                base.item_type.as_str(),
                "Amulet" | "Belt" | "Jewel" | "Quiver" | "Ring" | "Graft"
            );
            let normalized = base.armor.is_some()
                || base.weapon.is_some()
                || base.flask.is_some()
                || base.tincture.is_some();
            (!no_quality).then_some(if normalized { 20 } else { 0 })
        }
        // Quality currency does not apply to charms.
        Game::Poe2 => base
            .quality
            .map(|_| if base.item_type == "Charm" { 0 } else { 20 }),
    }
}

/// Item text lines of a new item of `base` (`CraftItem` in `ItemsTab.lua`).
pub(in crate::build_state) fn new_item_lines(game: Game, base: &BaseItemDef) -> Vec<String> {
    let mut lines = Vec::new();
    if let Some(quality) = new_item_quality(game, base) {
        lines.push(format!("Quality: {quality}"));
    }
    let sockets = rune_sockets(game, base);
    if sockets > 0 {
        lines.push(format!("Sockets: {}", vec!["S"; sockets].join(" ")));
    }
    if game == Game::Poe2
        && let Some(jewel_sockets) = base.jewel_socket_limit.filter(|&limit| limit > 0)
    {
        lines.push(format!(
            "Sockets: {}",
            vec!["J"; jewel_sockets as usize].join(" ")
        ));
    }
    if game == Game::Poe2 && base.sub_type.as_deref() == Some("Radius") {
        lines.push("Radius: Small".to_owned());
    }
    let implicits: Vec<&str> = base.implicit.iter().flat_map(|text| text.lines()).collect();
    lines.push(format!("{}: {}", concat!("Implicit", "s"), implicits.len()));
    for (index, line) in implicits.into_iter().enumerate() {
        let tags = base
            .implicit_mod_types
            .get(index)
            .filter(|tags| !tags.is_empty())
            .map(|tags| format!("{{tags:{}}}", tags.join(",")));
        lines.push(format!("{}{line}", tags.unwrap_or_default()));
    }
    lines
}

impl BaseItemOption {
    fn from_def(def: &BaseItemDef, data: &GameDataBundle) -> Self {
        let same_name: Vec<_> = data.bases_by_name(&def.name).collect();
        let visible: Vec<_> = same_name.iter().filter(|base| !base.hidden).collect();
        let label = if visible.len() > 1 {
            format!("{} ({})", def.name, distinction(def, &visible, &same_name))
        } else {
            def.name.clone()
        };
        Self {
            name: def.name.clone(),
            label,
            search_text: def
                .implicit
                .iter()
                .map(String::as_str)
                .chain(
                    def.flask
                        .as_ref()
                        .or(def.charm.as_ref())
                        .into_iter()
                        .flat_map(|effect| effect.buff.iter().map(String::as_str)),
                )
                .collect::<Vec<_>>()
                .join(" "),
            base_id: def.base_id.clone(),
            shares_name: same_name.len() > 1,
            item_type: def.item_type.clone(),
            sub_type: def.sub_type.clone(),
            req_level: def.req_level,
            default_slot: default_slot_for_base(&def.item_type, Some(def), Some(data))
                .map(str::to_owned),
            lines: new_item_lines(data.game, def),
        }
    }
}

/// The base id of the base `base_name`, and the default slot and the weapon type of `item_type`.
pub(in crate::build_state) fn base_facts(
    item_type: &str,
    base_name: &str,
    data: &GameDataBundle,
) -> (Option<String>, Option<String>, Option<WeaponTypeDef>) {
    let base = data.base_by_name(base_name);
    (
        base.and_then(|base| base.base_id.clone()),
        default_slot_for_base(item_type, base, Some(data)).map(str::to_owned),
        data.weapon_type(item_type).cloned(),
    )
}

fn base_sub_type(base_name: &str, data: &GameDataBundle) -> Option<String> {
    data.base_by_name(base_name)
        .and_then(|base| base.sub_type.clone())
}

impl UniqueItemOption {
    fn from_def(def: &UniqueItemDef, data: &GameDataBundle) -> Self {
        let base_lines = variant_base_lines(&def.raw, data);
        let (base_id, default_slot, weapon_type) = base_facts(&def.item_type, &def.base_name, data);
        let sub_type = base_sub_type(&def.base_name, data);
        Self {
            item: def.clone(),
            base_id,
            sub_type,
            base_lines,
            default_slot,
            weapon_type,
        }
    }
}

impl RareItemOption {
    fn from_def(def: &RareTemplateDef, data: &GameDataBundle) -> Self {
        let (base_id, default_slot, weapon_type) = base_facts(&def.item_type, &def.base_name, data);
        Self {
            item: def.clone(),
            base_id,
            sub_type: base_sub_type(&def.base_name, data),
            default_slot,
            weapon_type,
        }
    }
}

impl RuneSlotOption {
    fn from_def(def: &RuneSlotMods) -> Self {
        Self {
            slot: def.slot.clone(),
            kind: def.kind.clone(),
            lines: def.lines.clone(),
            bonded: def.bonded.clone(),
        }
    }
}

impl RuneOption {
    fn from_def(def: &RuneDef) -> Self {
        Self {
            name: def.name.clone(),
            base_id: def.base_id.clone(),
            slots: def.slots.iter().map(RuneSlotOption::from_def).collect(),
        }
    }
}

impl BuildState {
    /// Lists the visible base items of a game, sorted by item type, required level, and name.
    /// The list is empty when no data of the game is loaded.
    #[must_use]
    pub fn list_base_items(&self, game: Game) -> Vec<BaseItemOption> {
        let Some(game_data) = self.game_data(game) else {
            return Vec::new();
        };
        let mut options: Vec<BaseItemOption> = game_data
            .data
            .bases
            .iter()
            .filter(|def| !def.hidden)
            .map(|def| BaseItemOption::from_def(def, &game_data.data))
            .collect();
        options.sort_by(|a, b| {
            (&a.item_type, a.req_level, &a.label).cmp(&(&b.item_type, b.req_level, &b.label))
        });
        options
    }

    /// Lists the unique items of a game, sorted by name and base name. The list is empty when no
    /// data of the game is loaded or the data has no uniques.
    #[must_use]
    pub fn list_uniques(&self, game: Game) -> Vec<UniqueItemOption> {
        let Some(game_data) = self.game_data(game) else {
            return Vec::new();
        };
        let mut options: Vec<UniqueItemOption> = game_data
            .data
            .uniques
            .iter()
            .map(|def| UniqueItemOption::from_def(def, &game_data.data))
            .collect();
        options.sort_by(|a, b| {
            (&a.item.name, &a.item.base_name).cmp(&(&b.item.name, &b.item.base_name))
        });
        options
    }

    /// Lists the templates of rare items of a game. The list is empty when no data of the game is
    /// loaded.
    #[must_use]
    pub fn list_rares(&self, game: Game) -> Vec<RareItemOption> {
        self.game_data(game).map_or_default(|game_data| {
            game_data
                .data
                .rares
                .iter()
                .map(|def| RareItemOption::from_def(def, &game_data.data))
                .collect()
        })
    }

    /// Lists the `PoE` 1 Viscera items. Returns an empty list for `PoE` 2 or when `PoE` 1 game
    /// data is not loaded.
    #[must_use]
    pub fn list_viscera(&self, game: Game) -> Vec<RareItemOption> {
        if game != Game::Poe1 {
            return Vec::new();
        }
        self.game_data(game).map_or_default(|game_data| {
            game_data
                .data
                .viscera
                .iter()
                .map(|def| RareItemOption::from_def(def, &game_data.data))
                .collect()
        })
    }

    /// Lists the `PoE` 2 runes and soul cores, sorted by name. Returns an empty list for `PoE` 1
    /// or when `PoE` 2 game data is not loaded.
    #[must_use]
    pub fn list_runes(&self, game: Game) -> Vec<RuneOption> {
        if game != Game::Poe2 {
            return Vec::new();
        }
        let Some(game_data) = self.game_data(game) else {
            return Vec::new();
        };
        let mut options: Vec<RuneOption> = game_data
            .data
            .runes
            .iter()
            .map(RuneOption::from_def)
            .collect();
        options.sort_by(|a, b| a.name.cmp(&b.name));
        options
    }
}

#[cfg(test)]
mod tests;
