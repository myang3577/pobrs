//! The `PoE 1` jewel radius rings of the timeless jewels. The ring `PNG` files stay frozen in
//! `data/assets/poe1/ui/tree/`, and the export verifies that every conqueror's two rings remain
//! present in `ui_icons`.

use std::collections::BTreeMap;

/// The conquerors whose ring art the tree view loads.
const CONQUERORS: &[&str] = &[
    "EternalEmpire",
    "Kalguuran",
    "Karui",
    "Maraketh",
    "Templar",
    "Vaal",
];

/// Verifies that every conqueror's two timeless jewel ring icons exist in `ui_icons`.
pub(crate) fn check_conqueror_rings(ui_icons: &BTreeMap<String, String>) -> Result<(), String> {
    for conqueror in CONQUERORS {
        for ring in 1..=2 {
            let stem = format!("PassiveSkillScreen{conqueror}JewelCircle{ring}");
            if !ui_icons.contains_key(&stem) {
                return Err(format!("missing PoE 1 conqueror ring {stem}.png"));
            }
        }
    }
    Ok(())
}
