//! Effect of the bonuses that an equipped item gives, such as `50% increased bonuses gained from
//! Equipped Rings`.

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType, ModValue};

use super::base_weapon_slot_name;
use crate::calc::buffs::scale_one;
use crate::calc::setup::Env;

/// Name of the `EffectOfBonusesFrom<name>` modifier of an item of `item_type` in `slot`.
pub(super) fn bonus_name(slot: &str, item_type: &str) -> Option<&'static str> {
    match (base_weapon_slot_name(slot), item_type) {
        ("Weapon 2", "Quiver") => Some("Quiver"),
        ("Amulet", _) => Some("Amulet"),
        ("Ring 1", _) => Some("Ring 1"),
        ("Ring 2", _) => Some("Ring 2"),
        ("Ring 3", _) => Some("Ring 3"),
        (_, "Wand") => Some("Wand"),
        (_, "Focus") => Some("Focus"),
        _ => None,
    }
}

/// Increased bonuses from the items with the name `name`, in percent.
pub(super) fn increased(env: &Env, name: &str) -> f64 {
    let stat = format!("EffectOfBonusesFrom{name}");
    env.db.sum(ModType::Inc, &[&stat], &EvalConfig::default())
}

/// Adds up the values of the modifiers that only differ by their value and source.
fn merged(mods: &[Mod]) -> Vec<Mod> {
    let mut list: Vec<Mod> = Vec::new();
    for modifier in mods {
        let same = list.iter_mut().find(|other| {
            matches!(modifier.mod_type, ModType::Base | ModType::Inc)
                && (&other.name, other.mod_type, &other.tags)
                    == (&modifier.name, modifier.mod_type, &modifier.tags)
                && (other.flags, other.keyword_flags) == (modifier.flags, modifier.keyword_flags)
        });
        match (same.map(|other| &mut other.value), &modifier.value) {
            (Some(ModValue::Number(total)), ModValue::Number(value)) => *total += value,
            _ => list.push(modifier.clone()),
        }
    }
    list
}

/// What `mods` need to become their values scaled by `scale`. The rounding applies to the scaled
/// value.
fn changed(env: &Env, mods: &[Mod], scale: f64) -> Vec<Mod> {
    mods.iter()
        .filter_map(|modifier| {
            let mut change = scale_one(env, modifier.clone(), scale);
            let (ModValue::Number(new), ModValue::Number(old)) =
                (&mut change.value, &modifier.value)
            else {
                return None;
            };
            *new -= old;
            Some(change)
        })
        .collect()
}

/// Adds the change of the bonuses of the equipped items to the modifiers that the items already
/// give (`CalcSetup.lua:1590-1594`, `1672-1677`, `1862-1881` and `CalcPerform.lua:1540-1586`).
pub(in crate::calc) fn apply(env: &mut Env) {
    for (name, mods) in std::mem::take(&mut env.gear.bonus_mods) {
        if name == "Wand" {
            // Only the bonuses of a wand can also be less.
            let stat = "EffectOfBonusesFromWand";
            let scale =
                (1.0 + increased(env, name) / 100.0) * env.db.more(&[stat], &EvalConfig::default());
            if (scale - 1.0).abs() > f64::EPSILON {
                let changes = changed(env, &merged(&mods), scale);
                env.db.add_list(&changes);
            }
            continue;
        }
        let effect = match name {
            "Focus" => env.gear.focus_bonus,
            _ => increased(env, name),
        } / 100.0;
        // Foci can also have reduced bonuses.
        let applies = match name {
            "Focus" => effect != 0.0,
            _ => effect > 0.0,
        };
        if !applies {
            continue;
        }
        match name {
            "Quiver" | "Amulet" => env.db.scale_add_list(&mods, effect),
            _ => env.db.scale_add_list(&merged(&mods), effect),
        }
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType};

    use super::{apply, bonus_name};
    use crate::calc::setup::Env;

    /// Life and mana of a character whose item `name` gives 15 and 18 life, and 11 mana per ring.
    fn pools(name: &'static str, effect: f64) -> Result<(f64, f64), serde_json::Error> {
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&pob_fixtures::poe2_constants()?, &parser);
        let mods = vec![
            Mod::number("Life", ModType::Base, 15.0),
            Mod::number("Life", ModType::Base, 18.0),
            Mod::number("Mana", ModType::Base, 11.0).with_tag(ModTag::multiplier("Rings")),
        ];
        env.db.state.set_multiplier("Rings", 2.0);
        env.db.add_list(&mods);
        let stat = format!("EffectOfBonusesFrom{name}");
        env.db.add_mod(Mod::number(&stat, ModType::Inc, effect));
        env.gear.focus_bonus = effect;
        env.gear.bonus_mods.insert(name, mods);
        apply(&mut env);
        let pool = |stat: &str| env.db.sum(ModType::Base, &[stat], &EvalConfig::default());
        Ok((pool("Life"), pool("Mana")))
    }

    #[test]
    fn ring_bonuses_scale_after_they_add_up() -> Result<(), serde_json::Error> {
        // 33 * 0.5 = 16.5, which rounds down to 16, and 11 * 0.5 = 5.5 rounds down to 5.
        assert_eq!(pools("Ring 2", 50.0)?, (49.0, 32.0));
        // Amulet bonuses round down one by one: 7 + 9.
        assert_eq!(pools("Amulet", 50.0)?, (49.0, 32.0));
        assert_eq!(pools("Ring 1", -50.0)?, (33.0, 22.0));
        Ok(())
    }

    #[test]
    fn wand_and_focus_bonuses_can_be_reduced() -> Result<(), serde_json::Error> {
        // The wand gives 33 * 0.6 = 19.8, which rounds down to 19. The focus loses 13.2.
        assert_eq!(pools("Wand", -40.0)?, (19.0, 12.0));
        assert_eq!(pools("Focus", -40.0)?, (20.0, 14.0));
        Ok(())
    }

    #[test]
    fn less_wand_bonuses_multiply_the_reduced_bonuses() -> Result<(), serde_json::Error> {
        // Arcane Archery with 20% less and 20% reduced: 100 * 0.8 * 0.5 * 0.8 = 32.
        let parser = crate::mod_parser::ModParser::empty();
        let mut env = Env::new(&pob_fixtures::poe2_constants()?, &parser);
        let mods = vec![Mod::number("EnergyShield", ModType::Base, 100.0)];
        env.db.add_list(&mods);
        for (mod_type, value) in [
            (ModType::More, -50.0),
            (ModType::More, -20.0),
            (ModType::Inc, -20.0),
        ] {
            env.db
                .add_mod(Mod::number("EffectOfBonusesFromWand", mod_type, value));
        }
        env.gear.bonus_mods.insert("Wand", mods);
        apply(&mut env);
        let shield = env
            .db
            .sum(ModType::Base, &["EnergyShield"], &EvalConfig::default());
        assert!((shield - 32.0).abs() < 1e-9, "{shield}");
        Ok(())
    }

    #[test]
    fn bonus_name_is_the_slot_or_the_item_type() {
        assert_eq!(bonus_name("Ring 2", "Ring"), Some("Ring 2"));
        assert_eq!(bonus_name("Weapon 2 Swap", "Quiver"), Some("Quiver"));
        assert_eq!(bonus_name("Weapon 1", "Wand"), Some("Wand"));
        assert_eq!(bonus_name("Weapon 2", "Shield"), None);
        assert_eq!(bonus_name("Helmet", "Helmet"), None);
    }
}
