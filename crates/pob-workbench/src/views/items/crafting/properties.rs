//! The property controls of the display item: influences, quality, catalysts, runes, and the
//! list of crafted and custom modifiers.

use pob_app::{ItemCraftState, RuneOption, TaggedModLine};
use pob_core::Game;

/// The tooltip of both influence drop-downs (upstream `influenceTipText`).
pub const INFLUENCE_TIP: &str = "Selecting an influence here will also allow the modifier dropdowns to contain influenced mods.";

/// The most quality that the Quality: box takes.
pub const MAX_QUALITY: u32 = 30;

/// The catalysts of `game`, each with the modifiers that it scales, as upstream labels them.
#[must_use]
pub const fn catalysts(game: Game) -> &'static [(&'static str, &'static str)] {
    match game {
        Game::Poe1 => &[
            ("Abrasive", "Attack"),
            ("Accelerating", "Speed"),
            ("Dextral", "Suffix"),
            ("Fertile", "Life & Mana"),
            ("Imbued", "Caster"),
            ("Intrinsic", "Attribute"),
            ("Noxious", "Physical & Chaos Damage"),
            ("Prismatic", "Resistance"),
            ("Sinistral", "Prefix"),
            ("Tempering", "Defense"),
            ("Turbulent", "Elemental"),
            ("Unstable", "Critical"),
        ],
        Game::Poe2 => &[
            ("Flesh", "Life"),
            ("Neural", "Mana"),
            ("Carapace", "Defense"),
            ("Uul-Netol's", "Physical"),
            ("Xoph's", "Fire"),
            ("Tul's", "Cold"),
            ("Esh's", "Lightning"),
            ("Chayula's", "Chaos"),
            ("Reaver", "Attack"),
            ("Sibilant", "Caster"),
            ("Skittering", "Speed"),
            ("Adaptive", "Attribute"),
            ("Necrotic", "Minion"),
        ],
    }
}

/// The most catalyst quality of `game`.
#[must_use]
pub const fn max_catalyst_quality(game: Game) -> u32 {
    match game {
        Game::Poe1 => 20,
        Game::Poe2 => 50,
    }
}

/// The quality of a new catalyst: Breach Rings of `PoE` 2 hold more than other jewellery.
#[must_use]
pub fn full_catalyst_quality(game: Game, base_name: &str) -> u32 {
    if game == Game::Poe2 && base_name == "Breach Ring" {
        50
    } else {
        20
    }
}

/// The influences of the item, in the order of the drop-down entries.
#[must_use]
pub fn picked_influences(state: &ItemCraftState) -> Vec<String> {
    state
        .influence_options
        .iter()
        .filter(|name| state.influences.contains(name))
        .cloned()
        .collect()
}

/// The influences after influence drop-down `index` (0 or 1) shows `name`, or no influence for an
/// empty `name`. A repeat counts once.
#[must_use]
pub fn chosen_influences(picked: &[String], index: usize, name: &str) -> Vec<String> {
    let mut next: Vec<String> = Vec::new();
    for pick in 0..2 {
        let entry = if pick == index {
            name
        } else {
            picked.get(pick).map_or("", String::as_str)
        };
        if !entry.is_empty() && !next.iter().any(|seen| seen == entry) {
            next.push(entry.to_owned());
        }
    }
    next
}

/// A quality box text as a quality from 0 to `max`, or `None` when it is not a number.
#[must_use]
pub fn clamp_quality(text: &str, max: u32) -> Option<u32> {
    let value: f64 = text
        .trim()
        .parse()
        .ok()
        .filter(|value: &f64| value.is_finite())?;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is clamped to 0..=max first"
    )]
    let quality = value.trunc().clamp(0.0, f64::from(max)) as u32;
    Some(quality)
}

/// The entry of rune `name` in the Rune drop-down: its name and the first line of its first slot.
#[must_use]
pub fn rune_summary(catalog: &[RuneOption], name: &str) -> String {
    let line = catalog
        .iter()
        .find(|rune| rune.name == name)
        .and_then(|rune| rune.slots.first())
        .and_then(|slot| slot.lines.first())
        .filter(|line| !line.is_empty());
    match line {
        Some(line) => format!("{name} — {line}"),
        None => name.to_owned(),
    }
}

/// The entries of a Rune drop-down: "None", the current rune when it does not fit the item, and
/// the runes that fit. Each entry is a label and a rune name (`None` for no rune).
#[must_use]
pub fn rune_entries(
    current: Option<&str>,
    compatible: &[String],
    catalog: &[RuneOption],
) -> Vec<(String, Option<String>)> {
    let mut entries = vec![("None".to_owned(), None)];
    if let Some(current) = current.filter(|current| !compatible.iter().any(|name| name == current))
    {
        entries.push((
            format!("{current} (incompatible / imported)"),
            Some(current.to_owned()),
        ));
    }
    entries.extend(
        compatible
            .iter()
            .map(|name| (rune_summary(catalog, name), Some(name.clone()))),
    );
    entries
}

/// Upstream shows "Add modifier..." and the custom modifiers for magic and rare items.
#[must_use]
pub fn takes_modifiers(state: &ItemCraftState) -> bool {
    matches!(state.rarity.as_str(), "MAGIC" | "RARE")
}

/// Whether the custom modifier list shows: the item takes modifiers or has a Crucible modifier.
#[must_use]
pub fn lists_modifiers(state: &ItemCraftState) -> bool {
    takes_modifiers(state) || state.mods.iter().any(|line| line.tag == "crucible")
}

/// A row of the custom modifier list: the index of the modifier in `ItemCraftState::mods`, its
/// label, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierRow {
    /// The index of the modifier, which Remove removes.
    pub index: usize,
    /// `Crafted:`, `Crucible:`, or `Custom:`.
    pub label: &'static str,
    /// The text of the modifier.
    pub text: String,
}

/// The crafted, Crucible, and custom modifiers of `mods`, each with a Remove button (upstream
/// `ItemsTabClass:UpdateCustomControls`).
#[must_use]
pub fn modifier_rows(mods: &[TaggedModLine]) -> Vec<ModifierRow> {
    mods.iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let label = match line.tag.as_str() {
                "crafted" => "Crafted:",
                "crucible" => "Crucible:",
                "custom" => "Custom:",
                _ => return None,
            };
            Some(ModifierRow {
                index,
                label,
                text: line.text.clone(),
            })
        })
        .collect()
}
