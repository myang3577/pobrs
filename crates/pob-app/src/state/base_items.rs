//! Base item and unique item lists for the item creator.

use pob_data_gen::game_data::{
    BaseItemDef, GameDataBundle, RareTemplateDef, RuneDef, RuneSlotMods, UniqueItemDef,
};
use serde::{Deserialize, Serialize};

use super::AppState;
use super::items::variant_base_lines;
use pob_core::Game;

/// A base item that a user can pick to start a new item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BaseItemOption {
    /// Base name, for example `Steel Ring`.
    pub name: String,
    /// Name to show. It is unique: `Shrine Sceptre (Purity of Fire)` when several bases share
    /// the name.
    pub label: String,
    /// Upstream id of a base that shares its name with another base.
    pub base_type_id: Option<String>,
    /// Item class, for example `Ring` or `One Handed Sword`.
    pub item_type: String,
    /// Item sub type, for example `Armour`.
    pub sub_type: Option<String>,
    /// Required character level.
    pub req_level: u32,
    /// Primary equipment slot of the item class. Absent for items that have no equipment slot,
    /// such as jewels.
    pub default_slot: Option<String>,
    /// Item text lines of a new item, after the base name: `PoE` 2 sockets and jewel radius, and
    /// the implicit modifiers.
    pub lines: Vec<String>,
}

/// A unique item that a user can pick to equip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UniqueItemOption {
    /// The unique item.
    #[serde(flatten)]
    pub item: UniqueItemDef,
    /// The lines of the text that give the base of a variant, when the variants have different
    /// bases.
    pub base_lines: Vec<String>,
    /// Primary equipment slot of the item class. Absent for items that have no equipment slot.
    pub default_slot: Option<String>,
}

/// A template of a rare item that a user can pick to equip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RareItemOption {
    /// The template.
    #[serde(flatten)]
    pub item: RareTemplateDef,
    /// Primary equipment slot of the item class. Absent for items that have no equipment slot.
    pub default_slot: Option<String>,
}

/// Modifier lines that one `PoE` 2 rune or soul core grants in one item type slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RuneOption {
    /// Rune name, for example `Desert Rune`.
    pub name: String,
    /// Slot-specific modifier definitions.
    pub slots: Vec<RuneSlotOption>,
}

/// Returns the primary equipment slot of an item class in `PoE` 1 and `PoE` 2.
fn default_slot(item_type: &str) -> Option<&'static str> {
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
        "Shield" | "Quiver" | "Focus" => "Weapon 2",
        "Fishing Rod" | "Bow" | "Claw" | "Crossbow" | "Dagger" | "Flail" | "Sceptre" | "Spear"
        | "Staff" | "Talisman" | "Trap" | "Wand" | "One Handed Axe" | "One Handed Mace"
        | "One Handed Sword" | "Two Handed Axe" | "Two Handed Mace" | "Two Handed Sword"
        | "One Hand Axe" | "One Hand Mace" | "One Hand Sword" | "Two Hand Axe"
        | "Two Hand Mace" | "Two Hand Sword" => "Weapon 1",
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

/// Number of rune sockets of a new item. Only armour and martial or caster weapons have them.
fn rune_sockets(game: Game, base: &BaseItemDef) -> usize {
    let takes_runes = base.weapon.is_some()
        || base.armour.is_some()
        || base
            .tags
            .iter()
            .any(|tag| matches!(tag.as_str(), "wand" | "staff" | "sceptre"));
    let limit = base
        .socket_limit
        .filter(|_| game == Game::Poe2 && takes_runes);
    limit.map_or(0, |limit| limit as usize)
}

/// Item text lines of a new item of `base` (`CraftItem` in `ItemsTab.lua`).
fn new_item_lines(game: Game, base: &BaseItemDef) -> Vec<String> {
    let mut lines = Vec::new();
    let sockets = rune_sockets(game, base);
    if sockets > 0 {
        lines.push(format!("Sockets: {}", vec!["S"; sockets].join(" ")));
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
            base_type_id: def.base_id.clone().filter(|_| same_name.len() > 1),
            item_type: def.item_type.clone(),
            sub_type: def.sub_type.clone(),
            req_level: def.req_level,
            default_slot: default_slot(&def.item_type).map(str::to_owned),
            lines: new_item_lines(data.game, def),
        }
    }
}

impl UniqueItemOption {
    fn from_def(def: &UniqueItemDef, data: &GameDataBundle) -> Self {
        Self {
            item: def.clone(),
            base_lines: variant_base_lines(&def.raw, data),
            default_slot: default_slot(&def.item_type).map(str::to_owned),
        }
    }
}

impl RareItemOption {
    fn from_def(def: &RareTemplateDef) -> Self {
        Self {
            item: def.clone(),
            default_slot: default_slot(&def.item_type).map(str::to_owned),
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
            slots: def.slots.iter().map(RuneSlotOption::from_def).collect(),
        }
    }
}

impl AppState {
    /// Lists the visible base items of a game, sorted by item type, required level, and name.
    /// The list is empty when no data of the game is loaded.
    #[must_use]
    pub fn list_base_items(&self, game: Game) -> Vec<BaseItemOption> {
        let Some(bundle) = self.bundle(game) else {
            return Vec::new();
        };
        let mut options: Vec<BaseItemOption> = bundle
            .data
            .bases
            .iter()
            .filter(|def| !def.hidden)
            .map(|def| BaseItemOption::from_def(def, &bundle.data))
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
        let Some(bundle) = self.bundle(game) else {
            return Vec::new();
        };
        let mut options: Vec<UniqueItemOption> = bundle
            .data
            .uniques
            .iter()
            .map(|def| UniqueItemOption::from_def(def, &bundle.data))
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
        self.bundle(game).map_or_default(|bundle| {
            let rares = bundle.data.rares.iter();
            rares.map(RareItemOption::from_def).collect()
        })
    }

    /// Lists the `PoE` 2 runes and soul cores, sorted by name. Returns an empty list for `PoE` 1
    /// or when `PoE` 2 game data is not loaded.
    #[must_use]
    pub fn list_runes(&self, game: Game) -> Vec<RuneOption> {
        if game != Game::Poe2 {
            return Vec::new();
        }
        let Some(bundle) = self.bundle(game) else {
            return Vec::new();
        };
        let mut options: Vec<RuneOption> =
            bundle.data.runes.iter().map(RuneOption::from_def).collect();
        options.sort_by(|a, b| a.name.cmp(&b.name));
        options
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::GameBundle;
    use crate::tests::bundle;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A base JSON value. Names that start with `Hidden` are hidden bases.
    fn base(name: &str, item_type: &str, req_level: u32) -> serde_json::Value {
        let hidden = name.starts_with("Hidden");
        json!({
            "implicit_mod_types": [],
            "name": name, "item_type": item_type, "req_level": req_level, "hidden": hidden, "granted_skills_have_no_reservation": false,
            "tags": [], "req_str": 0, "req_dex": 0, "req_int": 0, "sub_type": "Test",
        })
    }

    #[test]
    fn lists_visible_bases_sorted_with_default_slots() -> TestResult {
        let mut game_bundle = bundle(Game::Poe1)?;
        game_bundle.data.bases = serde_json::from_value(json!([
            base("Vaal Regalia", "Body Armour", 68),
            base("Steel Ring", "Ring", 1),
            base("Hidden Ring", "Ring", 1),
            base("Plate Vest", "Body Armour", 1),
            base("Coral Ring", "Ring", 1),
            base("Sapphire", "Jewel", 1)
        ]))?;
        let mut state = AppState::default();
        state.load_bundle(game_bundle);
        assert_eq!(state.list_base_items(Game::Poe2), []);
        let options = state.list_base_items(Game::Poe1);
        let summary: Vec<_> = options
            .iter()
            .map(|o| (o.name.as_str(), o.default_slot.as_deref()))
            .collect();
        assert_eq!(
            summary,
            [
                ("Plate Vest", Some("Body Armour")),
                ("Vaal Regalia", Some("Body Armour")),
                ("Sapphire", None),
                ("Coral Ring", Some("Ring 1")),
                ("Steel Ring", Some("Ring 1")),
            ]
        );
        Ok(())
    }

    #[test]
    fn a_new_item_has_the_lines_of_its_base() -> TestResult {
        let mut amulet = base("Gold Amulet", "Amulet", 8);
        amulet["implicit"] = json!("(12-20)% increased Rarity\n+5 to Spirit");
        amulet["implicit_mod_types"] = json!([["drop"], []]);
        let mut mace = base("Wooden Club", "One Hand Mace", 1);
        mace["socket_limit"] = json!(2);
        mace["tags"] = json!(["wand"]);
        let mut jewel = base("Time-Lost Ruby", "Jewel", 1);
        jewel["sub_type"] = json!("Radius");
        let mut data = serde_json::to_value(&bundle(Game::Poe2)?.data)?;
        data["bases"] = json!([amulet, mace, jewel]);
        let data: GameDataBundle = serde_json::from_value(data)?;
        let lines = |name: &str| {
            data.base_by_name(name)
                .map_or_default(|def| new_item_lines(Game::Poe2, def))
        };
        assert_eq!(
            lines("Gold Amulet"),
            [
                concat!("Implicit", "s: 2"),
                "{tags:drop}(12-20)% increased Rarity",
                "+5 to Spirit"
            ]
        );
        assert_eq!(
            lines("Wooden Club"),
            ["Sockets: S S", concat!("Implicit", "s: 0")]
        );
        assert_eq!(lines("Time-Lost Ruby")[0], "Radius: Small");
        Ok(())
    }

    #[test]
    fn bases_that_share_a_name_get_distinct_labels() -> TestResult {
        let shared = |id: &str, name: &str, level: u32, implicit: Option<&str>| {
            let mut value = base(name, "Ring", level);
            value["base_id"] = json!(id);
            value["implicit"] = json!(implicit);
            value
        };
        let game_bundle = bundle(Game::Poe2)?;
        let mut data = serde_json::to_value(&game_bundle.data)?;
        data["bases"] = json!([
            shared(
                "a",
                "Sceptre",
                26,
                Some("Grants Skill: Level (1-20) Purity of Fire")
            ),
            shared(
                "b",
                "Sceptre",
                26,
                Some("Grants Skill: Level (1-20) Purity of Ice")
            ),
            shared("c", "Garb", 45, None),
            shared("d", "Garb", 51, None),
            shared("e", "Mail", 65, None),
            shared("f", "Mail", 65, None),
            shared("g", "Plain", 70, None),
        ]);
        let mut state = AppState::default();
        state.load_bundle(GameBundle {
            data: serde_json::from_value(data)?,
            ..game_bundle
        });
        let options = state.list_base_items(Game::Poe2);
        let summary: Vec<_> = options
            .iter()
            .map(|o| (o.label.as_str(), o.base_type_id.as_deref()))
            .collect();
        assert_eq!(
            summary,
            [
                ("Sceptre (Purity of Fire)", Some("a")),
                ("Sceptre (Purity of Ice)", Some("b")),
                ("Garb (Level 45)", Some("c")),
                ("Garb (Level 51)", Some("d")),
                ("Mail (#1)", Some("e")),
                ("Mail (#2)", Some("f")),
                ("Plain", None),
            ]
        );
        Ok(())
    }

    #[test]
    fn default_slot_covers_grafts_fishing_rods_and_trap_tools() {
        assert_eq!(default_slot("Graft"), Some("Graft 1"));
        assert_eq!(default_slot("Fishing Rod"), Some("Weapon 1"));
        assert_eq!(default_slot("Trap"), Some("Weapon 1"));
        assert_eq!(default_slot("Prospero's Coin"), Some("Prospero's Coin 1"));
        assert_eq!(default_slot("Ring"), Some("Ring 1"));
        assert_eq!(default_slot("Jewel"), None);
    }

    #[test]
    fn lists_uniques_sorted_with_default_slots() -> TestResult {
        let unique = |name: &str, base: &str, item_type: &str| {
            json!({
                "name": name, "base_name": base, "item_type": item_type,
                "raw": format!("Rarity: UNIQUE\n{name}\n{base}"),
                "league": null, "source": null, "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0,
            })
        };
        let mut game_bundle = bundle(Game::Poe1)?;
        assert_eq!(game_bundle.data.uniques, [] as [UniqueItemDef; 0]);
        let mut state = AppState::default();
        state.load_bundle(game_bundle.clone());
        assert_eq!(state.list_uniques(Game::Poe1), []);
        game_bundle.data.uniques = serde_json::from_value(json!([
            unique("Taste of Hate", "Sapphire Ring", "Ring"),
            unique("Headhunter", "Leather Belt", "Belt"),
            unique("Brutal Restraint", "Timeless Jewel", "Jewel"),
            unique("Andvarius", "Gold Ring", "Ring"),
        ]))?;
        state.load_bundle(game_bundle);
        assert_eq!(state.list_uniques(Game::Poe2), []);
        let options = state.list_uniques(Game::Poe1);
        let summary: Vec<String> = options
            .iter()
            .map(|o| format!("{}:{:?}", o.item.name, o.default_slot))
            .collect();
        assert_eq!(
            summary,
            [
                "Andvarius:Some(\"Ring 1\")",
                "Brutal Restraint:None",
                "Headhunter:Some(\"Belt\")",
                "Taste of Hate:Some(\"Ring 1\")",
            ]
        );
        assert_eq!(
            options[2].item.raw,
            "Rarity: UNIQUE\nHeadhunter\nLeather Belt"
        );
        Ok(())
    }

    #[test]
    fn lists_poe2_runes_sorted_and_returns_empty_for_poe1_or_unloaded() -> TestResult {
        let mut state = AppState::default();
        assert_eq!(state.list_runes(Game::Poe2), []);
        assert_eq!(state.list_runes(Game::Poe1), []);

        let mut poe1 = bundle(Game::Poe1)?;
        poe1.data.runes = serde_json::from_value(json!([
            {"name": "Desert Rune", "slots": [{"can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null, "slot": "armour", "kind": "Rune", "lines": ["+12% to Fire Resistance"], "bonded": []}]}
        ]))?;
        state.load_bundle(poe1);
        assert_eq!(state.list_runes(Game::Poe1), []);

        let mut poe2 = bundle(Game::Poe2)?;
        poe2.data.runes = serde_json::from_value(json!([
            {"name": "Iron Rune", "slots": [{"can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null, "slot": "weapon", "kind": "Rune", "lines": ["20% increased Physical Damage"], "bonded": []}]},
            {"name": "Desert Rune", "slots": [{"can_socket_in_unique_items": true, "can_socket_in_jewellery": true, "can_socket_in_chakra_slots": true, "req_level": 1, "limit": null, "limit_id": null, "slot": "armour", "kind": "Rune", "lines": ["+12% to Fire Resistance"], "bonded": ["+1% to Maximum Fire Resistance"]}]}
        ]))?;
        state.load_bundle(poe2);
        let runes = state.list_runes(Game::Poe2);
        assert_eq!(
            runes.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
            ["Desert Rune", "Iron Rune"]
        );
        assert_eq!(runes[0].slots[0].bonded, ["+1% to Maximum Fire Resistance"]);
        Ok(())
    }
}
