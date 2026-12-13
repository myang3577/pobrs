//! Item header identity and the text edits for rarity, title, and base.

use pob_core::Game;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};
use pob_poe2::item::{parse_item_with_data, parse_mod_line};

use super::properties::is_property;
use super::text::CraftText;
use super::{ItemCraftPatch, checked_text, invalid};
use crate::AppError;
use crate::state::jewels::is_jewel_text;

pub(super) struct Identity {
    rarity_line: Option<usize>,
    pub(super) name_line: Option<usize>,
    base_line: Option<usize>,
    pub(super) body: usize,
    pub(super) name: String,
    pub(super) base: String,
    pub(super) synthesised_prefix: bool,
    pub(super) unidentified: bool,
}

impl Identity {
    pub(super) fn read(text: &str, rarity: &str, resolved: Option<&str>) -> Self {
        let mut lines = text
            .lines()
            .map(str::trim)
            .enumerate()
            .filter(|(_, line)| !line.is_empty())
            .peekable();
        if lines
            .peek()
            .is_some_and(|(_, line)| line.starts_with("Item Class:"))
        {
            lines.next();
        }
        let rarity_line = lines
            .next_if(|(_, line)| line.starts_with("Rarity:"))
            .map(|(index, _)| index);
        lines.next_if(|(_, line)| *line == "--------");
        let name = lines.next();
        let unidentified = text.lines().any(|line| line.trim() == "Unidentified");
        let title = named(rarity) && !unidentified;
        let base = if title {
            lines.next_if(|(_, line)| {
                *line != "--------" && !is_property(line) && !line.starts_with(['{', '+', '-', '('])
            })
        } else {
            name
        };
        let body = base
            .or(name)
            .or(rarity_line.map(|index| (index, "")))
            .map_or(0, |(index, _)| index + 1);
        Self {
            rarity_line,
            name_line: name.map(|(index, _)| index),
            base_line: base.map(|(index, _)| index),
            body,
            synthesised_prefix: base.is_some_and(|(_, text)| text.starts_with("Synthesised ")),
            unidentified,
            name: name.map_or("", |(_, value)| value).to_owned(),
            base: resolved
                .or(base.map(|(_, value)| value))
                .unwrap_or_default()
                .to_owned(),
        }
    }
}

fn named(rarity: &str) -> bool {
    matches!(rarity, "RARE" | "UNIQUE" | "RELIC")
}

fn checked_base(base: &str) -> Result<&str, AppError> {
    let base = checked_text(base)?;
    if is_property(base) || base.starts_with('{') {
        return Err(invalid("expected an item base name"));
    }
    Ok(base)
}

fn checked_rarity(rarity: Option<&str>) -> Result<Option<String>, AppError> {
    let Some(text) = rarity else { return Ok(None) };
    let upper = text.trim().to_ascii_uppercase();
    if !matches!(upper.as_str(), "NORMAL" | "MAGIC" | "RARE" | "UNIQUE") {
        return Err(invalid("rarity must be NORMAL, MAGIC, RARE, or UNIQUE"));
    }
    Ok(Some(upper))
}

fn format_name_line(
    has_title: bool,
    was_named: bool,
    effective_rarity: &str,
    old_name: &str,
    old_base: &str,
    title: &str,
    base: &str,
) -> String {
    if has_title {
        title.to_owned()
    } else if !was_named
        && effective_rarity == "MAGIC"
        && !old_base.is_empty()
        && old_name.contains(old_base)
    {
        old_name.replacen(old_base, base, 1)
    } else {
        base.to_owned()
    }
}

impl CraftText {
    pub(super) fn edit_identity(&mut self, patch: &ItemCraftPatch) -> Result<(), AppError> {
        if patch.synthesised == Some(false) {
            self.clear_synthesised_prefix();
        }
        if patch.rarity.is_none() && patch.name.is_none() && patch.base_name.is_none() {
            return Ok(());
        }
        let rarity = checked_rarity(patch.rarity.as_deref())?;
        let effective_rarity = rarity.as_deref().unwrap_or(&self.properties.rarity);
        let was_named = named(&self.properties.rarity) && !self.identity.unidentified;
        let has_title = named(effective_rarity) && !self.identity.unidentified;
        if patch.name.is_some() && !has_title {
            return Err(invalid(
                "a custom title requires an identified rare or unique item",
            ));
        }
        let name_line = self
            .identity
            .name_line
            .ok_or_else(|| invalid("item has no name line"))?;
        let base = patch
            .base_name
            .as_deref()
            .map(checked_base)
            .transpose()?
            .unwrap_or(&self.properties.base_name);
        let title = patch
            .name
            .as_deref()
            .map(checked_text)
            .transpose()?
            .unwrap_or(&self.properties.name);
        let base_line = self.identity.base_line.filter(|&line| line != name_line);
        let new_name = format_name_line(
            has_title,
            was_named,
            effective_rarity,
            &self.properties.name,
            &self.properties.base_name,
            title,
            base,
        );
        let new_base = (has_title && !base.is_empty()).then(|| base.to_owned());
        self.replace_line(name_line, new_name);
        match (base_line, new_base) {
            (Some(index), Some(base)) if patch.base_name.is_some() => {
                self.replace_line(index, base);
            }
            (Some(index), None) => self.remove_identity(index),
            (None, Some(base)) if !was_named || patch.base_name.is_some() => {
                self.insert_identity(name_line + 1, base);
            }
            _ => {}
        }
        if let Some(rarity) = rarity {
            self.write_rarity(name_line, &rarity);
        }
        Ok(())
    }

    fn clear_synthesised_prefix(&mut self) {
        let Some(index) = self.identity.base_line else {
            return;
        };
        if let Some(base) = self.text_at(index).strip_prefix("Synthesised ") {
            self.replace_line(index, base.to_owned());
            if let Some(base) = self.properties.base_name.strip_prefix("Synthesised ") {
                self.properties.base_name = base.to_owned();
            }
            if self.identity.name_line == Some(index)
                && let Some(name) = self.properties.name.strip_prefix("Synthesised ")
            {
                self.properties.name = name.to_owned();
            }
        }
    }

    fn write_rarity(&mut self, name_line: usize, rarity: &str) {
        let text = format!("Rarity: {rarity}");
        if let Some(index) = self.identity.rarity_line {
            self.replace_line(index, text);
        } else {
            self.insert_identity(name_line, text);
        }
        if self.properties.rarity == "RELIC" {
            self.set_properties(|line| line.starts_with("Foil Unique"), []);
        }
    }
}

pub(in crate::state::items) fn resolve_base<'a>(
    base_name: &str,
    data: &'a GameDataBundle,
) -> Option<&'a BaseItemDef> {
    let trimmed = base_name.trim();
    let stripped = trimmed.strip_prefix("Synthesised ").unwrap_or(trimmed);
    let stripped = stripped.strip_prefix("Superior ").unwrap_or(stripped);
    let name = data
        .bases
        .iter()
        .map(|base| base.name.as_str())
        .find(|name| name.eq_ignore_ascii_case(stripped))
        .or_else(|| data.longest_base_name_in(stripped))?;
    data.base_by_name(name)
}

/// Returns the lines of item text that give the base of a variant (`baseLines` in `Item.lua`).
pub(in crate::state) fn variant_base_lines(text: &str, data: &GameDataBundle) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|text| {
            let line = parse_mod_line(text);
            (line.variants.is_some() || line.versions.is_some())
                && data.base_by_name(&line.line).is_some()
        })
        .map(str::to_owned)
        .collect()
}

/// Returns the base of an item. Several `PoE 2` bases can share a name, so the whole item text
/// selects the base.
pub(in crate::state::items) fn resolve_item_base<'a>(
    game: Game,
    raw_text: &str,
    base_name: &str,
    data: &'a GameDataBundle,
) -> Option<&'a BaseItemDef> {
    match game {
        Game::Poe1 => resolve_base(base_name, data),
        Game::Poe2 => pob_poe2::calc::find_base(data, &parse_item_with_data(raw_text, data))
            .or_else(|| resolve_base(base_name, data)),
    }
}

pub(in crate::state::items) fn item_class_from_text(text: &str) -> Option<&str> {
    text.lines()
        .take_while(|line| line.trim() != "--------")
        .find_map(|line| line.trim().strip_prefix("Item Class:"))
        .map(str::trim)
        .filter(|class| !class.is_empty())
}

pub(in crate::state::items) fn raw_base_name(text: &str) -> String {
    let rarity = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Rarity:"))
        .map_or("NORMAL", str::trim)
        .to_ascii_uppercase();
    let identity = Identity::read(text, &rarity, None);
    if identity.base.is_empty() {
        identity.name
    } else {
        identity.base
    }
}

fn item_type_from_class(game: Game, class: &str) -> Option<&'static str> {
    match class.trim().to_ascii_lowercase().as_str() {
        "amulets" | "amulet" => Some("Amulet"),
        "rings" | "ring" => Some("Ring"),
        "belts" | "belt" => Some("Belt"),
        "helmets" | "helmet" => Some("Helmet"),
        "body armours" | "body armour" => Some("Body Armour"),
        "gloves" => Some("Gloves"),
        "boots" => Some("Boots"),
        "shields" | "shield" | "bucklers" | "buckler" | "targes" | "targe" => Some("Shield"),
        "quivers" | "quiver" => Some("Quiver"),
        "foci" | "focus" => Some("Focus"),
        "bows" | "bow" => Some("Bow"),
        "crossbows" | "crossbow" => Some("Crossbow"),
        "staves" | "staff" | "warstaves" | "warstaff" | "quarterstaves" | "quarterstaff" => {
            Some("Staff")
        }
        "sceptres" | "sceptre" => Some("Sceptre"),
        "spears" | "spear" => Some("Spear"),
        "wands" | "wand" => Some("Wand"),
        "claws" | "claw" => Some("Claw"),
        "daggers" | "dagger" | "rune daggers" | "rune dagger" => Some("Dagger"),
        "flails" | "flail" => Some("Flail"),
        "fishing rods" | "fishing rod" => Some("Fishing Rod"),
        "one hand swords" | "one handed swords" | "thrusting one hand swords" => {
            Some("One Hand Sword")
        }
        "two hand swords" | "two handed swords" => Some("Two Hand Sword"),
        "one hand axes" | "one handed axes" => Some("One Hand Axe"),
        "two hand axes" | "two handed axes" => Some("Two Hand Axe"),
        "one hand maces" | "one handed maces" => Some("One Hand Mace"),
        "two hand maces" | "two handed maces" => Some("Two Hand Mace"),
        "life flasks" | "mana flasks" | "hybrid flasks" | "utility flasks" | "flasks" | "flask" => {
            Some("Flask")
        }
        "tinctures" | "tincture" => Some("Tincture"),
        "charms" | "charm" => Some("Charm"),
        "grafts" | "graft" => Some("Graft"),
        "talismans" | "talisman" => Some(if game == Game::Poe2 {
            "Talisman"
        } else {
            "Amulet"
        }),
        "traps" | "trap" => Some("Trap"),
        "transcendent limbs" | "transcendent limb" => Some("Transcendent Limb"),
        "prospero's coins" | "prospero's coin" => Some("Prospero's Coin"),
        _ => None,
    }
}

fn weapon_type_from_word(word: &str, two_hand_hint: bool) -> Option<&'static str> {
    match word {
        "quarterstaff" | "warstaff" | "staff" => Some("Staff"),
        "sceptre" => Some("Sceptre"),
        "crossbow" => Some("Crossbow"),
        "bow" => Some("Bow"),
        "spear" => Some("Spear"),
        "wand" => Some("Wand"),
        "claw" => Some("Claw"),
        "dagger" => Some("Dagger"),
        "flail" => Some("Flail"),
        "rod" => Some("Fishing Rod"),
        "shield" | "buckler" | "targe" => Some("Shield"),
        "trap" => Some("Trap"),
        "quiver" => Some("Quiver"),
        "focus" => Some("Focus"),
        "greatsword" => Some("Two Hand Sword"),
        "greataxe" | "poleaxe" => Some("Two Hand Axe"),
        "maul" | "greatmace" => Some("Two Hand Mace"),
        "sword" => Some(if two_hand_hint {
            "Two Hand Sword"
        } else {
            "One Hand Sword"
        }),
        "axe" => Some(if two_hand_hint {
            "Two Hand Axe"
        } else {
            "One Hand Axe"
        }),
        "mace" | "club" | "hammer" => Some(if two_hand_hint {
            "Two Hand Mace"
        } else {
            "One Hand Mace"
        }),
        _ => None,
    }
}

fn gear_type_from_word(game: Game, word: &str) -> Option<&'static str> {
    match word {
        "talisman" => Some(if game == Game::Poe2 {
            "Talisman"
        } else {
            "Amulet"
        }),
        "amulet" => Some("Amulet"),
        "ring" | "hoop" => Some("Ring"),
        "belt" | "sash" | "vise" | "obi" => Some("Belt"),
        "flask" => Some("Flask"),
        "tincture" => Some("Tincture"),
        "charm" => Some("Charm"),
        "graft" => Some("Graft"),
        "helmet" | "circlet" | "mask" | "crown" | "hat" | "helm" | "hood" | "casque" | "cap"
        | "tricorne" | "burgonet" | "bascinet" | "sallet" | "coif" | "pelt" | "cage" | "visage" => {
            Some("Helmet")
        }
        "gloves" | "gauntlets" | "mitts" | "wraps" | "bracers" | "cuffs" => Some("Gloves"),
        "boots" | "greaves" | "slippers" | "shoes" | "sandals" | "sabatons" => Some("Boots"),
        "plate" | "regalia" | "robe" | "cuirass" | "jacket" | "vest" | "coat" | "garb"
        | "doublet" | "brigandine" | "tunic" | "mail" | "armour" | "raiment" | "silks"
        | "vestment" | "mantle" | "hauberk" | "lamellar" | "jerkin" | "toga" | "shroud" => {
            Some("Body Armour")
        }
        _ => None,
    }
}

fn item_type_from_words(game: Game, base_name: &str) -> Option<&'static str> {
    let lower = base_name.to_ascii_lowercase();
    if lower.contains("prospero's coin") {
        return Some("Prospero's Coin");
    }
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphabetic())
        .filter(|word| !word.is_empty())
        .collect();
    let two_hand_hint = words.contains(&"two") || words.contains(&"great");
    words.iter().rev().find_map(|&word| {
        gear_type_from_word(game, word).or_else(|| weapon_type_from_word(word, two_hand_hint))
    })
}

pub(in crate::state::items) fn resolve_item_type(
    game: Game,
    base_name: &str,
    item_class: Option<&str>,
    raw_text: &str,
    data: Option<&GameDataBundle>,
) -> Option<String> {
    if let Some(base) = data.and_then(|data| resolve_base(base_name, data)) {
        return Some(base.item_type.clone());
    }
    if is_jewel_text(raw_text) {
        return Some("Jewel".to_owned());
    }
    if let Some(kind) = item_class.and_then(|class| item_type_from_class(game, class)) {
        return Some(kind.to_owned());
    }
    item_type_from_words(game, base_name).map(str::to_owned)
}
