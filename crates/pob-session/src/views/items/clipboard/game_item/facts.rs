//! The facts of an item that the game writes in lines of their own: its levels, its quality, its
//! sockets, and its state, such as `Corrupted`.

/// The first word of the state line of an item that is not identified. `PoE` 2 adds its tier.
const UNIDENTIFIED: &str = "Unidentified";

/// A state of an item. The game writes each one in a line without a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameItemState {
    /// The mods of the item are hidden.
    Unidentified,
    /// The item is corrupted. It is also set for an item that is corrupted twice.
    Corrupted,
    /// The item is corrupted twice (`PoE` 2).
    TwiceCorrupted,
    /// The item is a copy.
    Mirrored,
    /// The item is one of the two items of a split (`PoE` 1).
    Split,
    /// The item has synthesis implicits (`PoE` 1).
    Synthesised,
    /// A mod of the item cannot change.
    Fractured,
    /// The item is sanctified (`PoE` 2).
    Sanctified,
    /// The item cannot change.
    Unmodifiable,
    /// A unique item with a foil look.
    Foil,
    /// Shaper influence (`PoE` 1).
    Shaper,
    /// Elder influence (`PoE` 1).
    Elder,
    /// Crusader influence (`PoE` 1).
    Crusader,
    /// Hunter influence (`PoE` 1).
    Hunter,
    /// Redeemer influence (`PoE` 1).
    Redeemer,
    /// Warlord influence (`PoE` 1).
    Warlord,
    /// The item can have a Searing Exarch implicit (`PoE` 1).
    SearingExarch,
    /// The item can have an Eater of Worlds implicit (`PoE` 1).
    EaterOfWorlds,
}

impl GameItemState {
    /// The state of the line `line`.
    pub(super) fn of_line(line: &str) -> Option<Self> {
        Some(match line {
            "Corrupted" => Self::Corrupted,
            "Twice Corrupted" => Self::TwiceCorrupted,
            "Mirrored" => Self::Mirrored,
            "Split" => Self::Split,
            "Synthesised Item" => Self::Synthesised,
            "Fractured Item" => Self::Fractured,
            "Sanctified" => Self::Sanctified,
            "Unmodifiable" => Self::Unmodifiable,
            "Foil Unique" => Self::Foil,
            "Shaper Item" => Self::Shaper,
            "Elder Item" => Self::Elder,
            "Crusader Item" => Self::Crusader,
            "Hunter Item" => Self::Hunter,
            "Redeemer Item" => Self::Redeemer,
            "Warlord Item" => Self::Warlord,
            "Searing Exarch Item" => Self::SearingExarch,
            "Eater of Worlds Item" => Self::EaterOfWorlds,
            line if line == UNIDENTIFIED || line.starts_with("Unidentified (Tier ") => {
                Self::Unidentified
            }
            _ => return None,
        })
    }
}

/// The levels, the counts, and the states of an item.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameItemFacts {
    /// The item level.
    pub item_level: Option<u32>,
    /// The quality in percent. The quality of a catalyst is not in it.
    pub quality: Option<u32>,
    /// The level of a gem, or of the gem that an uncut gem makes.
    pub gem_level: Option<u32>,
    /// The tier of a map or a waystone.
    pub map_tier: Option<u32>,
    /// The tier in the state line of an item that is not identified (`PoE` 2). A higher tier has
    /// better mods.
    pub unidentified_tier: Option<u32>,
    /// The number of items in the stack.
    pub stack_size: Option<u32>,
    /// The number of sockets, also of a gem.
    pub sockets: usize,
    /// The number of sockets in the largest group of linked sockets.
    pub links: usize,
    /// The states in the order of the text.
    pub states: Vec<GameItemState>,
}

impl GameItemFacts {
    /// Reads the lines of an item. `name` is its base type, and `is_gem` tells that it is a gem.
    pub(super) fn read(text: &str, name: &str, is_gem: bool) -> Self {
        let mut facts = Self {
            map_tier: number_after(name, "(Tier "),
            gem_level: number_after(name, "(Level "),
            ..Self::default()
        };
        for line in text.lines().map(str::trim) {
            if let Some(state) = GameItemState::of_line(line) {
                if state == GameItemState::TwiceCorrupted {
                    facts.states.push(GameItemState::Corrupted);
                }
                if state == GameItemState::Unidentified {
                    facts.unidentified_tier = number_after(line, "(Tier ");
                }
                facts.states.push(state);
            } else if let Some((label, value)) = line.split_once(": ") {
                facts.read_property(label, value, is_gem);
            }
        }
        facts
    }

    fn read_property(&mut self, label: &str, value: &str, is_gem: bool) {
        match label {
            "Item Level" => self.item_level = leading_number(value),
            "Quality" => self.quality = leading_number(value),
            "Stack Size" => self.stack_size = leading_number(value),
            // The next line with this label is the level that the gem requires.
            "Level" if is_gem && self.gem_level.is_none() => {
                self.gem_level = leading_number(value);
            }
            "Sockets" => {
                let groups = value.split_whitespace();
                let sizes: Vec<usize> = groups.map(|group| group.split('-').count()).collect();
                self.sockets = sizes.iter().sum();
                self.links = sizes.into_iter().max().unwrap_or(0);
            }
            _ => {}
        }
    }

    /// Whether the item has `state`.
    #[must_use]
    pub fn has(&self, state: GameItemState) -> bool {
        self.states.contains(&state)
    }
}

/// The number at the start of a value such as `+20% (augmented)` or `2,448/40`.
fn leading_number(value: &str) -> Option<u32> {
    let digits: String = value
        .trim_start_matches('+')
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The number after `start` in a name such as `Waystone (Tier 14)`.
pub(super) fn number_after(name: &str, start: &str) -> Option<u32> {
    leading_number(name.split_once(start)?.1)
}

#[cfg(test)]
mod tests {
    use super::{GameItemFacts, GameItemState};

    #[test]
    fn reads_the_levels_and_the_counts() {
        let text = "Quality: +20% (augmented)\nRequirements:\nLevel: 68\n--------\n\
                    Sockets: R-R-G B-B R \n--------\nItem Level: 86";
        let facts = GameItemFacts::read(text, "Vaal Regalia", false);
        assert_eq!(facts.quality, Some(20));
        assert_eq!(facts.gem_level, None);
        assert_eq!((facts.sockets, facts.links), (6, 3));
        assert_eq!(facts.item_level, Some(86));
        let stack = GameItemFacts::read("Stack Size: 2,448/40", "Chaos Orb", false);
        assert_eq!(stack.stack_size, Some(2448));
        let map = GameItemFacts::read("Item Level: 84", "Map (Tier 16)", false);
        assert_eq!((map.map_tier, map.unidentified_tier), (Some(16), None));
        let hidden = GameItemFacts::read("Unidentified (Tier 4)", "Sapphire Ring", false);
        assert_eq!((hidden.map_tier, hidden.unidentified_tier), (None, Some(4)));
    }

    #[test]
    fn the_level_of_a_gem_is_not_the_level_that_it_requires() {
        let text = "Arcane, Support\nLevel: 4 (Max)\nQuality: +8% (augmented)\n--------\n\
                    Requirements:\nLevel: 72";
        let facts = GameItemFacts::read(text, "Enlighten Support", true);
        assert_eq!(facts.gem_level, Some(4));
        let uncut = GameItemFacts::read("", "Uncut Skill Gem (Level 19)", false);
        assert_eq!(uncut.gem_level, Some(19));
    }

    #[test]
    fn reads_the_states() {
        use GameItemState::{Corrupted, Shaper, TwiceCorrupted, Unidentified};
        for (line, states) in [
            ("Corrupted", vec![Corrupted]),
            ("Twice Corrupted", vec![Corrupted, TwiceCorrupted]),
            ("Shaper Item", vec![Shaper]),
            ("Unidentified", vec![Unidentified]),
            ("Unidentified (Tier 4)", vec![Unidentified]),
            ("Unidentified items are fun", vec![]),
        ] {
            assert_eq!(
                GameItemFacts::read(line, "", false).states,
                states,
                "{line}"
            );
        }
    }
}
