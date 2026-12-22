//! What the card of an item shows: the values that the calculation uses for the item.

use pob_format::localize_number;

use super::card_note::CardNote;
use super::consumable::{ConsumableData, EffectiveStats};
use super::requirements::{CardBuild, CardRequirements};
use super::usage::CardUsageLine;
use crate::Game;
use crate::tree_annotations::NodeGrantedSkill;

/// A computed property of an item, for example `Attacks per Second`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardProperty {
    /// Name of the property.
    pub label: String,
    /// Value with its unit.
    pub value: String,
    /// Whether the modifiers or the quality of the item change the value of its base.
    pub modified: bool,
}

impl CardProperty {
    /// A property whose value differs from `base` when the item changes it.
    #[must_use]
    pub fn number(label: &str, value: f64, base: f64, text: String) -> Self {
        Self {
            label: label.to_owned(),
            value: text,
            modified: (value - base).abs() > f64::EPSILON,
        }
    }
}

/// Block of the card that shows a modifier line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardSection {
    /// Enchantments and the modifiers of socketed items.
    Enchant,
    /// Implicit modifiers.
    Implicit,
    /// Explicit modifiers.
    Explicit,
}

/// Kind of a modifier line, which sets its color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardLineKind {
    /// Crafted modifier.
    Crafted,
    /// Enchantment.
    Enchant,
    /// Explicit modifier without another kind.
    Explicit,
    /// Fractured modifier.
    Fractured,
    /// Implicit modifier.
    Implicit,
    /// Modifier of a socketed item.
    Rune,
}

/// A modifier line of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardLine {
    /// Block that shows the line.
    pub section: CardSection,
    /// Kind of the modifier.
    pub kind: CardLineKind,
    /// Text with the rolled values.
    pub text: String,
    /// Text with the ranges of the values.
    pub range_text: String,
    /// Whether the calculation reads the whole line.
    pub supported: bool,
    /// Whether the user turned the line off.
    pub disabled: bool,
    /// Index of the line in the item text. `None` when the text does not hold the line, such as a
    /// rune line that the rune tables give.
    pub source: Option<usize>,
    /// What the card shows below the line. `None` for most lines.
    pub note: Option<CardNote>,
}

/// A passive node that an item adds to the tree, for example a notable of a cluster jewel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardNode {
    /// Name of the node.
    pub name: String,
    /// Stat lines of the node.
    pub stats: Vec<String>,
}

/// The computed content of an item card.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemCard {
    /// Upstream metadata path of the resolved base item (for example
    /// `Metadata/Items/Rings/Ring1`), used to look up base item art.
    pub base_id: Option<String>,
    /// The item type line above the properties, such as `Ezomyte Body Armour` (`PoE` 2) or
    /// `Rune Dagger` (`PoE` 1 weapons). `None` when the item has no such line.
    pub type_line: Option<String>,
    /// Header badge markers that the item text does not give, such as `Mutated` for a unique of
    /// Vaal origin (`PoE` 2).
    pub badge_markers: Vec<String>,
    /// Weapon and armor values. Empty for other items.
    pub properties: Vec<CardProperty>,
    /// What a flask, charm, or tincture does when it is used. Empty for other items.
    pub usage: Vec<CardUsageLine>,
    /// What a character needs to use the item.
    pub requirements: CardRequirements,
    /// The class of a `Requires Class` line.
    pub class_restriction: Option<String>,
    /// Name of the catalyst of the item in the game data of its game, from its `Catalyst:` line
    /// or its `Quality (<descriptor> Modifiers)` line. `None` when the item has no known catalyst.
    pub catalyst: Option<String>,
    /// Modifier lines of the selected variant, in display order.
    pub lines: Vec<CardLine>,
    /// Number of sockets that hold jewels.
    pub jewel_sockets: u32,
    /// The notables or the keystone of a cluster jewel (`PoE` 1).
    pub cluster_nodes: Vec<CardNode>,
    /// The skills that the item grants, and the supports of `ExtraSupport` lines.
    pub granted_skills: Vec<NodeGrantedSkill>,
    /// Lines of the flavour text of a unique item or of its base. Empty when it has none.
    pub flavour: Vec<String>,
    /// The values of a flask, charm, or tincture that its effective stats read.
    pub consumable: Option<ConsumableData>,
    /// What the build has that the requirements compare with. `None` without a calculation.
    pub build: Option<CardBuild>,
    /// What the build makes of a flask, charm, or tincture. `None` without a calculation and for
    /// other items.
    pub effective: Option<EffectiveStats>,
}

impl ItemCard {
    /// Puts what a calculated build gives into the card: `build`, and the effective stats that
    /// `effective` makes of the values of a flask, charm, or tincture. Stats without lines do not
    /// show.
    pub fn set_build(
        &mut self,
        build: &CardBuild,
        effective: impl FnOnce(&ConsumableData) -> Option<EffectiveStats>,
    ) {
        self.build = Some(build.clone());
        self.effective = self
            .consumable
            .as_ref()
            .and_then(effective)
            .filter(|stats| !stats.lines.is_empty());
    }
}

/// Longest weapon range that a card shows. Ranged weapons have a longer one.
const SHOWN_RANGE: f64 = 120.0;

/// Whether a line only says that a value is zero. The card leaves it out
/// (`itemLib.formatModLine`).
#[must_use]
pub fn is_zero_line(text: &str) -> bool {
    let is_zero = |word: &str| matches!(word, "0" | "+0" | "0%" | "+0%");
    let words: Vec<_> = text.split(' ').collect();
    let Some((_, before_last)) = words.split_last() else {
        return false;
    };
    let starts = before_last.first().is_some_and(|word| is_zero(word));
    let has_zero = before_last.iter().skip(1).any(|word| is_zero(word));
    let to_number = (1..=9).any(|digit| text.contains(&format!("0 to {digit}")));
    starts || (has_zero && !to_number) || text.contains(" 0-0 ") || text.contains(" 0 to 0 ")
}

/// Weapon values with the local modifiers of the item.
#[derive(Debug, Clone, Copy)]
pub struct WeaponCard {
    /// Lowest and highest physical damage.
    pub physical: (f64, f64),
    /// Lowest and highest fire, cold, and lightning damage.
    pub elemental: [(f64, f64); 3],
    /// Lowest and highest chaos damage.
    pub chaos: (f64, f64),
    /// Attacks per second.
    pub attack_rate: f64,
    /// Attacks per second of the base.
    pub base_attack_rate: f64,
    /// Critical chance, in percent.
    pub crit_chance: f64,
    /// Critical chance of the base, in percent.
    pub base_crit_chance: f64,
    /// Name of the critical chance in the game.
    pub crit_label: &'static str,
    /// Reload time and the reload time of the base, in seconds.
    pub reload_time: Option<(f64, f64)>,
    /// Range, in tenths of a meter.
    pub range: f64,
}

impl WeaponCard {
    /// The lines that upstream shows for a weapon (`ItemsTabClass:AddItemTooltip`).
    #[must_use]
    pub fn properties(&self, game: Game) -> Vec<CardProperty> {
        let dps = |(min, max): (f64, f64)| f64::midpoint(min, max) * self.attack_rate;
        let shown = |damage: (f64, f64)| damage.1 > 0.0;
        let range = |(min, max): (f64, f64)| {
            format!(
                "{}-{}",
                localize_number(&format!("{min:.0}")),
                localize_number(&format!("{max:.0}"))
            )
        };
        let changed = |label: &str, value: String| CardProperty {
            label: label.to_owned(),
            value,
            modified: true,
        };
        let mut out = Vec::new();
        let mut totals = Vec::new();
        if shown(self.physical) {
            let total = dps(self.physical);
            let text = format!(
                "{} ({} DPS)",
                range(self.physical),
                localize_number(&format!("{total:.1}"))
            );
            out.push(changed("Physical Damage", text));
            totals.push(total);
        }
        let elements: Vec<_> = ["Fire Damage", "Cold Damage", "Lightning Damage"]
            .into_iter()
            .zip(self.elemental)
            .filter(|&(_, damage)| shown(damage))
            .collect();
        if !elements.is_empty() {
            let total: f64 = elements.iter().map(|&(_, damage)| dps(damage)).sum();
            let label = match (game, elements.as_slice()) {
                (Game::Poe2, [(element, _)]) => element,
                _ => "Elemental Damage",
            };
            let ranges: Vec<_> = elements
                .into_iter()
                .map(|(_, damage)| range(damage))
                .collect();
            out.push(changed(label, ranges.join(", ")));
            out.push(changed(
                "Elemental DPS",
                localize_number(&format!("{total:.1}")),
            ));
            totals.push(total);
        }
        if shown(self.chaos) {
            let total = dps(self.chaos);
            let text = format!(
                "{} ({} DPS)",
                range(self.chaos),
                localize_number(&format!("{total:.1}"))
            );
            out.push(changed("Chaos Damage", text));
            totals.push(total);
        }
        if totals.len() > 1 {
            out.push(changed(
                "Total DPS",
                localize_number(&format!("{:.1}", totals.iter().sum::<f64>())),
            ));
        }
        out.push(CardProperty::number(
            self.crit_label,
            self.crit_chance,
            self.base_crit_chance,
            format!("{}%", localize_number(&format!("{:.2}", self.crit_chance))),
        ));
        out.push(CardProperty::number(
            "Attacks per Second",
            self.attack_rate,
            self.base_attack_rate,
            localize_number(&format!("{:.2}", self.attack_rate)),
        ));
        if let Some((time, base)) = self.reload_time {
            out.push(CardProperty::number(
                "Reload Time",
                time,
                base,
                localize_number(&format!("{time:.2}")),
            ));
        }
        if self.range < SHOWN_RANGE {
            let text = format!(
                "{} metres",
                localize_number(&format!("{:.1}", self.range / 10.0))
            );
            out.push(CardProperty::number(
                "Weapon Range",
                self.range,
                self.range,
                text,
            ));
        }
        out
    }
}

/// Values of an armor piece with the local modifiers of the item, each with its base value.
#[derive(Debug, Clone, Copy)]
pub struct ArmorCard {
    /// Chance to block, in percent.
    pub block: (f64, f64),
    /// Armor.
    pub armor: (f64, f64),
    /// Evasion rating.
    pub evasion: (f64, f64),
    /// Energy shield.
    pub energy_shield: (f64, f64),
    /// Ward.
    pub ward: (f64, f64),
    /// Name of ward in the game.
    pub ward_label: &'static str,
}

impl ArmorCard {
    /// The lines that upstream shows for armor (`ItemsTabClass:AddItemTooltip`).
    #[must_use]
    pub fn properties(&self) -> Vec<CardProperty> {
        [
            ("Chance to Block", self.block, "%"),
            ("Armour", self.armor, ""),
            ("Evasion Rating", self.evasion, ""),
            ("Energy Shield", self.energy_shield, ""),
            (self.ward_label, self.ward, ""),
        ]
        .into_iter()
        .filter(|(_, (value, _), _)| *value > 0.0)
        .map(|(label, (value, base), unit)| {
            CardProperty::number(
                label,
                value,
                base,
                format!("{}{unit}", localize_number(&format!("{value:.0}"))),
            )
        })
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_properties_add_the_damage_types() {
        let weapon = WeaponCard {
            physical: (10.0, 30.0),
            elemental: [(0.0, 0.0), (5.0, 15.0), (1.0, 39.0)],
            chaos: (0.0, 0.0),
            attack_rate: 1.5,
            base_attack_rate: 1.2,
            crit_chance: 5.0,
            base_crit_chance: 5.0,
            crit_label: "Critical Strike Chance",
            reload_time: None,
            range: 11.0,
        };
        let shown: Vec<_> = weapon
            .properties(Game::Poe2)
            .into_iter()
            .map(|p| {
                format!(
                    "{}: {}{}",
                    p.label,
                    p.value,
                    if p.modified { " *" } else { "" }
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                "Physical Damage: 10-30 (30.0 DPS) *",
                "Elemental Damage: 5-15, 1-39 *",
                "Elemental DPS: 45.0 *",
                "Total DPS: 75.0 *",
                "Critical Strike Chance: 5.00%",
                "Attacks per Second: 1.50 *",
                "Weapon Range: 1.1 metres",
            ]
        );
    }

    #[test]
    fn zero_lines_have_no_effect() {
        for text in [
            "0% increased Rarity of Items found",
            "+0 to maximum Life",
            "Adds 0 to 0 Fire Damage",
        ] {
            assert!(is_zero_line(text), "{text}");
        }
        for text in [
            "Adds 0 to 12 Fire Damage",
            "10% increased Damage",
            "Limited to 0",
            "",
        ] {
            assert!(!is_zero_line(text), "{text}");
        }
    }
}
