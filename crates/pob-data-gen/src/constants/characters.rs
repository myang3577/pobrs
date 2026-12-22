//! The character classes of the client `Characters` table.

use serde::{Deserialize, Serialize};

/// One row of the client `Characters` table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterClass {
    /// Class id (`IntegerId`), which is the class id of the passive tree.
    pub id: u32,
    /// Class name.
    pub name: String,
    /// Strength at level 1.
    pub base_strength: u32,
    /// Dexterity at level 1.
    pub base_dexterity: u32,
    /// Intelligence at level 1.
    pub base_intelligence: u32,
    /// Life before the life per level.
    pub base_max_life: u32,
    /// Mana before the mana per level.
    pub base_max_mana: u32,
    /// Lowest physical damage of an unarmed attack.
    pub min_damage: u32,
    /// Highest physical damage of an unarmed attack.
    pub max_damage: u32,
    /// Time of one unarmed attack in milliseconds.
    pub weapon_speed: u32,
}

impl CharacterClass {
    /// Unarmed attacks per second.
    #[must_use]
    pub fn unarmed_attack_rate(&self) -> f64 {
        1000.0 / f64::from(self.weapon_speed)
    }

    /// Strength, dexterity, and intelligence at level 1.
    #[must_use]
    pub const fn base_attributes(&self) -> [u32; 3] {
        [
            self.base_strength,
            self.base_dexterity,
            self.base_intelligence,
        ]
    }
}

/// The character classes of a game. Each class id is unique.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<CharacterClass>")]
pub struct CharacterClasses(Vec<CharacterClass>);

impl TryFrom<Vec<CharacterClass>> for CharacterClasses {
    type Error = String;

    fn try_from(classes: Vec<CharacterClass>) -> Result<Self, Self::Error> {
        if classes.is_empty() {
            return Err("the character classes are empty".to_owned());
        }
        for (index, class) in classes.iter().enumerate() {
            if classes[..index].iter().any(|other| other.id == class.id) {
                return Err(format!("character class id {} is not unique", class.id));
            }
            if class.weapon_speed == 0 {
                return Err(format!("character class {} has no weapon speed", class.id));
            }
        }
        Ok(Self(classes))
    }
}

impl CharacterClasses {
    /// The class with class id `id`.
    #[must_use]
    pub fn get(&self, id: u32) -> Option<&CharacterClass> {
        self.0.iter().find(|class| class.id == id)
    }

    /// The lowest attribute that a class starts with.
    #[must_use]
    pub fn lowest_base_attribute(&self) -> u32 {
        self.0
            .iter()
            .flat_map(CharacterClass::base_attributes)
            .min()
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(id: u32, attributes: [u32; 3]) -> CharacterClass {
        CharacterClass {
            id,
            name: format!("Class {id}"),
            base_strength: attributes[0],
            base_dexterity: attributes[1],
            base_intelligence: attributes[2],
            base_max_life: 38,
            base_max_mana: 34,
            min_damage: 2,
            max_damage: 6,
            weapon_speed: 833,
        }
    }

    #[test]
    fn classes_are_found_by_id() -> Result<(), String> {
        let classes =
            CharacterClasses::try_from(vec![class(3, [15, 15, 7]), class(0, [32, 14, 14])])?;
        assert_eq!(classes.get(0).map(|class| class.base_strength), Some(32));
        assert_eq!(classes.get(3).map(|class| class.base_strength), Some(15));
        assert_eq!(classes.get(1), None);
        assert_eq!(classes.lowest_base_attribute(), 7);
        Ok(())
    }

    #[test]
    fn the_unarmed_attack_rate_is_the_inverse_of_the_weapon_speed() {
        assert!((class(0, [20; 3]).unarmed_attack_rate() - 1000.0 / 833.0).abs() < f64::EPSILON);
    }

    #[test]
    fn rejects_empty_duplicate_and_zero_speed_classes() {
        assert!(CharacterClasses::try_from(Vec::new()).is_err());
        assert!(CharacterClasses::try_from(vec![class(1, [20; 3]), class(1, [20; 3])]).is_err());
        let mut still = class(0, [20; 3]);
        still.weapon_speed = 0;
        assert!(CharacterClasses::try_from(vec![still]).is_err());
    }
}
