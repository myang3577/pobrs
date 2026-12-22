//! The unarmed attack of the class of the build (`data.unarmedWeaponData`), from the client
//! `Characters` table.

use pob_data_gen::constants::{CharacterClass, Poe2Constants};

use super::super::mechanics::WEAPON_DAMAGE_COUNT;
use crate::calc::items::Weapon;
use crate::calc::setup::Env;

/// The unarmed attack of the class of the build. A build without a class has no unarmed damage
/// or attack rate.
pub(in crate::calc::offense) fn unarmed_weapon(env: &Env, constants: &Poe2Constants) -> Weapon {
    let class = env.class_id.and_then(|id| constants.characters.get(id));
    let crit = constants.character.unarmed_base_critical_strike_chance / 100.0;
    let mut damage = vec![(0.0, 0.0); WEAPON_DAMAGE_COUNT];
    damage[0] = class.map_or((0.0, 0.0), |class| {
        (f64::from(class.min_damage), f64::from(class.max_damage))
    });
    Weapon {
        kind: "None".to_owned(),
        type_info: None,
        damage,
        crit_chance: crit,
        attack_rate: class.map_or(0.0, CharacterClass::unarmed_attack_rate),
        local_speed_inc: 0.0,
        range: 6.0,
        reload_time: None,
        accuracy: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use pob_data_gen::constants::CharacterClasses;

    use super::*;

    fn unarmed(class_id: Option<u32>, constants: &Poe2Constants) -> Weapon {
        let mut env = Env::new(constants);
        env.class_id = class_id;
        unarmed_weapon(&env, constants)
    }

    /// Upstream copies a maximum of 6 for class id 0 (which it calls Scion) and has no Templar
    /// row; the client has 8 for the Marauder (id 0) and 6 for the Templar (id 5).
    #[test]
    fn the_marauder_and_the_templar_use_the_client_damage() -> Result<(), String> {
        let constants = pob_fixtures::poe2_constants().map_err(|err| err.to_string())?;
        for (class_id, max) in [(0, 8.0), (5, 6.0), (7, 5.0)] {
            let weapon = unarmed(Some(class_id), &constants);
            assert_eq!(weapon.damage[0], (2.0, max), "class {class_id}");
            assert!((weapon.attack_rate - 1000.0 / 606.0).abs() < 1e-12);
        }
        Ok(())
    }

    #[test]
    fn the_unarmed_attack_follows_the_exported_class_row() -> Result<(), String> {
        let mut constants = pob_fixtures::poe2_constants().map_err(|err| err.to_string())?;
        let mut marauder = constants.characters.get(0).cloned().ok_or("no Marauder")?;
        (
            marauder.min_damage,
            marauder.max_damage,
            marauder.weapon_speed,
        ) = (3, 12, 500);
        constants.characters = CharacterClasses::try_from(vec![marauder])?;
        let weapon = unarmed(Some(0), &constants);
        assert_eq!(weapon.damage[0], (3.0, 12.0));
        assert!((weapon.attack_rate - 2.0).abs() < 1e-12);
        // A build without a class, or with a class that has no row, cannot attack unarmed.
        for class_id in [None, Some(5)] {
            let weapon = unarmed(class_id, &constants);
            assert_eq!(weapon.damage[0], (0.0, 0.0));
            assert_eq!(weapon.attack_rate, 0.0);
        }
        Ok(())
    }
}
