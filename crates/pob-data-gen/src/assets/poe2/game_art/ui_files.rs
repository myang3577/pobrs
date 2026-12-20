//! The images of upstream `PathOfBuilding-PoE2/src/Assets/` that are UI images of the game. The
//! export reads them from the game files. Upstream made the other images of the folder (the slot
//! icons, the jewel radius rings) or changed their size, so the export keeps its copies.

use crate::assets::game_files::{SHARED_HEADERS, UiFile, headers};

/// The `PoE 2` headers of the Oracle passives and the runic items.
const POE2_HEADERS: &[&str] = &[
    "OracleKeystonePassiveHeader",
    "OracleNormalPassiveHeader",
    "OracleNotablePassiveHeader",
    "RunicItemsHeaderFoil",
    "RunicItemsHeaderMagic",
    "RunicItemsHeaderRare",
    "RunicItemsHeaderUnique",
    "RunicItemsHeaderWhite",
];

/// The gem hover titles and the item state icons.
const POE2_IMAGES: &[&str] = &[
    "FracturedItemSymbol",
    "SmartHover/GemHoverTitle",
    "SmartHover/GemHoverTitleUnique",
    "VaalItemIcon",
    "VeiledItemSymbol",
];

/// The UI images of the game in upstream `src/Assets/`.
#[must_use]
pub fn poe2_ui_files() -> Vec<UiFile> {
    headers(SHARED_HEADERS)
        .chain(headers(POE2_HEADERS))
        .chain(POE2_IMAGES.iter().map(|name| UiFile::in_game(name)))
        .collect()
}
