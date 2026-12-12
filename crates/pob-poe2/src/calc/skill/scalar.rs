//! `scalar` stat map values: charge effect multipliers (`CalcActiveSkill.lua:52-67`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use super::SkillSetup;

impl SkillSetup {
    /// Scales the values of mods with a `scalar` tag by `1 + Multiplier:<scalar> / 100`
    /// (`CalcActiveSkill.lua:54-67`). `db` is the player mod store.
    pub(in crate::calc) fn apply_scalars(&mut self, db: &ModDB<'_>) {
        let scale_of = |name: &str, own: &[Mod]| {
            let key = format!("Multiplier:{name}");
            let own_sum: f64 = own
                .iter()
                .filter(|m| m.name == key && m.mod_type == ModType::Base)
                .filter_map(|m| m.value.as_number())
                .sum();
            1.0 + (db.sum(ModType::Base, &[&key], &EvalConfig::default()) + own_sum) / 100.0
        };
        for (index, name) in std::mem::take(&mut self.scaled_mods) {
            let scale = scale_of(&name, &self.mods);
            scale_mod(&mut self.mods[index], scale);
        }
        let scales: Vec<Option<f64>> = self
            .global_mods
            .iter()
            .map(|g| g.scalar.as_deref().map(|n| scale_of(n, &self.mods)))
            .collect();
        for (global, scale) in self.global_mods.iter_mut().zip(scales) {
            if let Some(scale) = scale {
                scale_mod(&mut global.modifier, scale);
            }
        }
    }
}

impl SkillSetup {
    /// Replaces data of the skill with the `SkillData` modifiers of `db`: the ones that the player
    /// gives it, and the ones of the skill that depend on a condition or a multiplier
    /// (`CalcActiveSkill.lua:913-918`).
    pub(in crate::calc) fn apply_skill_data(&mut self, db: &dyn ModStore, cfg: &EvalConfig) {
        for value in db.list(&["SkillData"], cfg) {
            if let ModValue::ListEntry(entry) = value
                && let Some(ModValue::Text(key)) = entry.get("key")
                && let Some(number) = entry.get("value").and_then(skill_data_number)
            {
                let highest = entry.get("merge") == Some(&ModValue::Text("MAX".to_owned()));
                let current = self.data.get(key).filter(|_| highest);
                let number = current.map_or(number, |current| current.max(number));
                self.data.insert(key.clone(), number);
            }
        }
    }
}

/// Value of a `SkillData` entry. A switch is 1 or 0.
const fn skill_data_number(value: &ModValue) -> Option<f64> {
    match value {
        ModValue::Number(number) => Some(*number),
        ModValue::Bool(on) => Some(if *on { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn scale_mod(m: &mut Mod, scale: f64) {
    if let ModValue::Number(v) = &mut m.value {
        *v *= scale;
    }
}

#[cfg(test)]
mod tests {
    use pob_core::mod_db::ModDB;

    use super::*;

    fn multiplier_mod(value: f64) -> Mod {
        Mod::number("Multiplier:ConsumedPowerChargeEffect", ModType::Base, value)
    }

    #[test]
    fn scalar_scales_mod_value_by_consumed_charge_effect() {
        let mut db = ModDB::new();
        db.add_mod(multiplier_mod(50.0));
        let mut setup = SkillSetup::default();
        setup.mods.push(Mod::number("Damage", ModType::More, 20.0));
        setup.mods.push(Mod::number("Speed", ModType::More, 10.0));
        setup
            .scaled_mods
            .push((0, "ConsumedPowerChargeEffect".to_owned()));
        setup.apply_scalars(&db);
        assert_eq!(setup.mods[0].value, ModValue::Number(30.0));
        assert_eq!(setup.mods[1].value, ModValue::Number(10.0));
    }

    #[test]
    fn player_can_turn_a_switch_of_the_skill_off() {
        let entry = [
            ("key".to_owned(), ModValue::Text("buffNotPlayer".to_owned())),
            ("value".to_owned(), ModValue::Bool(false)),
        ];
        let value = ModValue::ListEntry(entry.into_iter().collect());
        let mut db = ModDB::new();
        db.add_mod(Mod::new("SkillData", ModType::List, value));
        let mut setup = SkillSetup::default();
        setup.data.insert("buffNotPlayer".to_owned(), 1.0);
        setup.apply_skill_data(&db, &EvalConfig::default());
        assert_eq!(setup.data.get("buffNotPlayer"), Some(&0.0));
    }

    #[test]
    fn skill_granted_effect_adds_to_the_player_scalar() {
        let mut setup = SkillSetup::default();
        setup.mods.push(multiplier_mod(100.0));
        setup.mods.push(Mod::number("Damage", ModType::More, 8.0));
        setup
            .scaled_mods
            .push((1, "ConsumedPowerChargeEffect".to_owned()));
        setup.apply_scalars(&ModDB::new());
        assert_eq!(setup.mods[1].value, ModValue::Number(16.0));
    }
}
