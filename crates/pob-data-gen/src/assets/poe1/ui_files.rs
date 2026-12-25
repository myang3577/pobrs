//! The images of upstream `PathOfBuilding/src/Assets/` that are UI images of the game. The export
//! reads them from the game files. Upstream's copies of the item and passive headers also hold
//! the padding around the image on its texture, so the game images are narrower.
//!
//! The export keeps upstream's copies of the other images: upstream made the slot icons and the
//! jewel radius rings, and the Viscera headers, the Memory Strands and Intangibility art, and the
//! monster category icons are not the same images as the game images of those names.

use crate::assets::game_files::{SHARED_HEADERS, UiFile, header_parts, headers};

const RARITIES: [&str; 6] = ["Foil", "Gem", "Magic", "Rare", "Unique", "White"];

/// The upstream file stem and the UI image of each influence and item state icon of the item
/// headers (upstream `Tooltip.lua` `headerInfluence`).
const HEADER_ICONS: &[(&str, &str)] = &[
    ("breachicon", "BreachItemSymbol"),
    ("crusadericon", "CrusaderItemSymbol"),
    ("eatericon", "TangledItemSymbol"),
    ("eldericon", "ElderItemSymbol"),
    ("exarchicon", "CleansingFireItemSymbol"),
    ("experimentedicon", "ExperimentedUniqueSymbol"),
    ("fracturedicon", "FracturedItemSymbol"),
    ("huntericon", "BasiliskItemSymbol"),
    ("redeemericon", "EyrieItemSymbol"),
    ("shapericon", "ShaperItemSymbol"),
    ("synthesisicon", "SynthesisedItemSymbol"),
    ("veiledicon", "VeiledItemSymbol"),
    ("vestigialicon", "VestigialUniqueItemsIcons"),
    ("warlordicon", "JudicatorItemSymbol"),
];

/// The rings of the options in the popup of a mastery. Upstream has no copy of them.
const MASTERY_POPUP_RINGS: &[&str] = &[
    "PassiveMastery/MasteryPassivePopupFrameAllocated",
    "PassiveMastery/MasteryPassivePopupFrameUnallocated",
    "PassiveMastery/MasteryPassivePopupFrameUnallocatedSelected",
    "PassiveMastery/MasteryPassivePopupFrameUnavailable",
];

/// The UI images of the game in upstream `src/Assets/`, and the rings of the mastery popup.
#[must_use]
pub fn poe1_ui_files() -> Vec<UiFile> {
    let separators = RARITIES.map(|rarity| UiFile::in_game(&format!("ItemsSeparator{rarity}")));
    let mastery = [
        (
            "masteryheaderallocated",
            "PassiveMastery/MasteryPassiveHeader",
        ),
        (
            "masteryheaderunallocated",
            "PassiveMastery/UnallocatedMasteryPassiveHeader",
        ),
    ];
    headers(SHARED_HEADERS)
        .chain(separators)
        .chain(
            mastery
                .iter()
                .flat_map(|(file_prefix, name)| header_parts(file_prefix, name)),
        )
        .chain(
            HEADER_ICONS
                .iter()
                .map(|(file_stem, name)| UiFile::renamed(file_stem, name)),
        )
        .chain(MASTERY_POPUP_RINGS.iter().map(|name| UiFile::in_game(name)))
        .collect()
}
