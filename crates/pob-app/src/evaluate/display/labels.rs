//! Display labels from the exported sidebar and Calcs definitions.

/// Use American spelling for display labels. The exported labels also supply saved subsection IDs.
pub(super) fn display_label(label: &str) -> &str {
    match label {
        "Armour" => "Armor",
        "%Inc Armour from Tree" => "%Inc Armor from Tree",
        "Armour Break / hit" => "Armor Break / hit",
        "Totem Armour" => "Totem Armor",
        "Base from Armours" => "Base from Armors",
        "Armour Defense" => "Armor Defense",
        "Other Defences" => "Other Defenses",
        "Other Ailment Defences" => "Other Ailment Defenses",
        "Spectre Ally" => "Specter Ally",
        _ => label,
    }
}
