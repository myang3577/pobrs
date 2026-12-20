//! The flavour text of an item card (`ItemsTabClass:AddItemTooltip`, "Show flavour text").

use pob_core::item::card::CardLine;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use crate::item::{ItemRarity, ParsedItem};

/// The flavour text id of each Grand Spectrum variant, by the first text that a line of the card
/// contains. Upstream checks the texts of each line in this order.
const GRAND_SPECTRUM: &[(&[&str], &str)] = &[
    (&["Power"], "UniqueJewel170"),
    (&["Endurance"], "UniqueJewel168"),
    (&["Frenzy"], "UniqueJewel169"),
    (&["Elemental Damage"], "UniqueJewel168"),
    (&["Elemental Ailments"], "UniqueJewel166"),
    (&["Elemental Resistances", "Armour"], "UniqueJewel76"),
    (&["Maximum Life"], "UniqueJewel165"),
    (&["Critical Strike Multiplier"], "UniqueJewel167"),
    (&["Critical Strike Chance", "Mana"], "UniqueJewel75"),
];

/// The flavour text of `item` with the modifier lines `lines`: the text of its base, or of the
/// unique item. Upstream picks one of several entries of a name in hash order; this picks the
/// first one in upstream order.
pub(super) fn flavour_text(
    item: &ParsedItem,
    base: Option<&BaseItemDef>,
    lines: &[CardLine],
    data: &GameDataBundle,
) -> Vec<String> {
    if let Some(base) = base.filter(|base| !base.flavour_text.is_empty()) {
        return base.flavour_text.clone();
    }
    if !matches!(item.rarity, ItemRarity::Unique | ItemRarity::Relic) {
        return Vec::new();
    }
    let Some(title) = item.title.as_deref() else {
        return Vec::new();
    };
    let name = title
        .strip_prefix("Foulborn ")
        .map_or(title, str::trim_start);
    let mut entries = data.flavour_texts(name);
    let entry = if title.contains("Grand Spectrum") {
        grand_spectrum_id(lines).and_then(|id| entries.find(|entry| entry.id == id))
    } else {
        entries.next()
    };
    entry.map_or_default(|entry| entry.text.clone())
}

/// The flavour text id of the Grand Spectrum variant that `lines` give.
fn grand_spectrum_id(lines: &[CardLine]) -> Option<&'static str> {
    lines.iter().find_map(|line| {
        GRAND_SPECTRUM
            .iter()
            .find(|(texts, _)| texts.iter().any(|text| line.text.contains(text)))
            .map(|&(_, id)| id)
    })
}
